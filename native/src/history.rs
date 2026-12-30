//! Opt-in, local text-only history. The last phrase remains in RAM until clear/exit,
//! even when disk history is disabled. Neither audio nor window titles are stored.
use std::{
    fs::{self, File, OpenOptions},
    io::{self, Read, Write},
    path::{Path, PathBuf},
    time::{SystemTime, UNIX_EPOCH},
};

const HEADER: &str = "SMART-HISTORY-1";
const MAX_ENTRIES: usize = 300;
const MAX_TEXT_BYTES: usize = 16 * 1024;
const MAX_APP_BYTES: usize = 256;
// Worst-case escaping doubles bytes; leave room for app names and timestamps.
const MAX_FILE_BYTES: u64 = (MAX_ENTRIES * (MAX_TEXT_BYTES * 2 + 1024) + 32) as u64;
const DAY: u64 = 86_400;

#[derive(Clone, Debug, PartialEq, Eq)]
pub(crate) struct HistoryEntry {
    pub timestamp: u64,
    pub text: String,
    pub app: Option<String>,
}

pub(crate) struct History {
    path: PathBuf,
    enabled: bool,
    retention_days: u32,
    entries: Vec<HistoryEntry>,
    recent: Option<String>,
}

impl History {
    pub fn open(path: PathBuf, enabled: bool, retention_days: u32) -> io::Result<Self> {
        let retention_days = retention_days.clamp(1, 90);
        let mut history = Self {
            path,
            enabled,
            retention_days,
            entries: Vec::new(),
            recent: None,
        };
        // Never load potentially sensitive persistent history unless explicitly enabled.
        // Existing records stay saved but hidden when disabled, until explicit Clear.
        if !enabled {
            return Ok(history);
        }
        remove_if_exists(&history.pending_path())?;
        history.entries = read_entries(&history.path)?;
        let original_len = history.entries.len();
        history.prune_at(now());
        if history.entries.len() != original_len {
            history.persist()?;
        }
        Ok(history)
    }

    pub fn enabled(&self) -> bool {
        self.enabled
    }

    pub fn retention_days(&self) -> u32 {
        self.retention_days
    }

    /// Applying "disabled" stops persistence and hides existing entries without
    /// erasing them. Clear is a separate explicit action.
    pub fn configure(&mut self, enabled: bool, retention_days: u32) -> io::Result<()> {
        self.retention_days = retention_days.clamp(1, 90);
        if !enabled {
            self.enabled = false;
            self.entries.clear();
            return Ok(());
        }
        if !self.enabled {
            remove_if_exists(&self.pending_path())?;
            self.entries = read_entries(&self.path)?;
        }
        self.enabled = true;
        self.prune_at(now());
        self.persist()
    }

    /// Record the phrase that the user actually dictated, never input audio.
    pub fn record(&mut self, text: &str, app: Option<&str>) -> io::Result<()> {
        self.record_at(text, app, now())
    }

    pub fn recent(&self) -> Option<&str> {
        self.recent.as_deref()
    }

    /// Newest first; matches normalized case-insensitive text or executable basename.
    pub fn search(&self, query: &str) -> Vec<&HistoryEntry> {
        if !self.enabled {
            return Vec::new();
        }
        let query = query.trim().to_lowercase();
        let cutoff = now().saturating_sub(self.retention_days as u64 * DAY);
        self.entries
            .iter()
            .rev()
            .filter(|entry| {
                entry.timestamp >= cutoff
                    && (query.is_empty()
                        || entry.text.to_lowercase().contains(&query)
                        || entry
                            .app
                            .as_deref()
                            .is_some_and(|app| app.to_lowercase().contains(&query)))
            })
            .collect()
    }

    /// Clear both history and the current recoverable phrase. No archive or recycle bin.
    /// This does not claim secure physical erasure from system backups or storage media.
    pub fn clear(&mut self) -> io::Result<()> {
        self.entries.clear();
        self.recent = None;
        self.erase_disk()
    }

    fn record_at(&mut self, text: &str, app: Option<&str>, timestamp: u64) -> io::Result<()> {
        let text = truncate_utf8(text, MAX_TEXT_BYTES);
        if text.trim().is_empty() {
            return Ok(());
        }
        self.recent = Some(text.to_owned());
        if !self.enabled {
            return Ok(());
        }
        self.entries.push(HistoryEntry {
            timestamp,
            text: text.to_owned(),
            app: app.and_then(app_basename),
        });
        self.prune_at(timestamp);
        self.persist()
    }

    fn prune_at(&mut self, timestamp: u64) {
        let cutoff = timestamp.saturating_sub(self.retention_days as u64 * DAY);
        self.entries.retain(|entry| entry.timestamp >= cutoff);
        self.entries.sort_by_key(|entry| entry.timestamp);
        if self.entries.len() > MAX_ENTRIES {
            let excess = self.entries.len() - MAX_ENTRIES;
            self.entries.drain(..excess);
        }
    }

    fn pending_path(&self) -> PathBuf {
        let mut filename = self.path.as_os_str().to_os_string();
        filename.push(".pending");
        PathBuf::from(filename)
    }

    fn erase_disk(&self) -> io::Result<()> {
        remove_if_exists(&self.pending_path())?;
        remove_if_exists(&self.path)
    }

    fn persist(&self) -> io::Result<()> {
        if !self.enabled || self.entries.is_empty() {
            return self.erase_disk();
        }
        if let Some(parent) = self.path.parent().filter(|p| !p.as_os_str().is_empty()) {
            fs::create_dir_all(parent)?;
        }
        let pending = self.pending_path();
        remove_if_exists(&pending)?;
        let result = (|| {
            let mut options = OpenOptions::new();
            options.write(true).create_new(true);
            #[cfg(unix)]
            {
                use std::os::unix::fs::OpenOptionsExt;
                options.mode(0o600);
            }
            let mut file = options.open(&pending)?;
            writeln!(file, "{HEADER}")?;
            for entry in &self.entries {
                writeln!(
                    file,
                    "{}\t{}\t{}",
                    entry.timestamp,
                    escape(entry.app.as_deref().unwrap_or_default()),
                    escape(&entry.text)
                )?;
            }
            file.sync_all()?;
            drop(file);
            // Same-directory atomic replacement. No plaintext temporary copies kept.
            fs::rename(&pending, &self.path)
        })();
        if result.is_err() {
            let _ = remove_if_exists(&pending);
        }
        result
    }
}

fn now() -> u64 {
    SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap_or_default()
        .as_secs()
}

/// Only an executable basename is retained. A path or window title is never written.
pub(crate) fn app_basename(path: &str) -> Option<String> {
    let name = path.rsplit(['/', '\\']).next()?.trim();
    if name.is_empty()
        || name.len() > MAX_APP_BYTES
        || name.contains(':')
        || name.chars().any(|c| c.is_control())
        || !name.to_ascii_lowercase().ends_with(".exe")
    {
        None
    } else {
        Some(name.to_lowercase())
    }
}

fn truncate_utf8(text: &str, max: usize) -> &str {
    let mut end = text.len().min(max);
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    &text[..end]
}

fn remove_if_exists(path: &Path) -> io::Result<()> {
    match fs::remove_file(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e),
    }
}

fn escape(s: &str) -> String {
    let mut out = String::new();
    for c in s.chars() {
        match c {
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            _ => out.push(c),
        }
    }
    out
}

fn unescape(s: &str) -> io::Result<String> {
    let mut out = String::new();
    let mut chars = s.chars();
    while let Some(c) = chars.next() {
        if c != '\\' {
            out.push(c);
            continue;
        }
        out.push(match chars.next() {
            Some('\\') => '\\',
            Some('n') => '\n',
            Some('r') => '\r',
            Some('t') => '\t',
            _ => return Err(invalid("Invalid history escape")),
        });
    }
    Ok(out)
}

fn invalid(message: &str) -> io::Error {
    io::Error::new(io::ErrorKind::InvalidData, message)
}

fn read_entries(path: &Path) -> io::Result<Vec<HistoryEntry>> {
    let file = match File::open(path) {
        Ok(file) => file,
        Err(e) if e.kind() == io::ErrorKind::NotFound => return Ok(Vec::new()),
        Err(e) => return Err(e),
    };
    let mut raw = String::new();
    file.take(MAX_FILE_BYTES + 1).read_to_string(&mut raw)?;
    if raw.len() as u64 > MAX_FILE_BYTES {
        return Err(invalid("History file exceeds the size limit"));
    }
    let mut lines = raw.lines();
    if lines.next() != Some(HEADER) {
        return Err(invalid("Unsupported history file"));
    }
    let mut entries = Vec::new();
    for line in lines {
        let mut parts = line.splitn(3, '\t');
        let timestamp = parts
            .next()
            .and_then(|v| v.parse::<u64>().ok())
            .ok_or_else(|| invalid("Invalid history timestamp"))?;
        let app = unescape(parts.next().ok_or_else(|| invalid("Missing app field"))?)?;
        let app = if app.is_empty() {
            None
        } else {
            // Reject invalid or path-like stored identifiers rather than exposing them.
            let basename = app_basename(&app).ok_or_else(|| invalid("Invalid app identifier"))?;
            if basename != app {
                return Err(invalid("History contains a non-basename app identifier"));
            }
            Some(basename)
        };
        let text = unescape(parts.next().ok_or_else(|| invalid("Missing phrase"))?)?;
        if text.len() > MAX_TEXT_BYTES || text.trim().is_empty() {
            return Err(invalid("Invalid history phrase length"));
        }
        entries.push(HistoryEntry {
            timestamp,
            text,
            app,
        });
        if entries.len() > MAX_ENTRIES {
            return Err(invalid("History file exceeds the entry limit"));
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::atomic::{AtomicU64, Ordering};

    struct Temp(PathBuf);
    impl Temp {
        fn new() -> Self {
            static NEXT: AtomicU64 = AtomicU64::new(0);
            let path = std::env::temp_dir().join(format!(
                "smart-history-{}-{}",
                std::process::id(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            fs::create_dir(&path).unwrap();
            Self(path)
        }
        fn file(&self) -> PathBuf {
            self.0.join("history.txt")
        }
    }
    impl Drop for Temp {
        fn drop(&mut self) {
            let _ = fs::remove_file(self.file());
            let _ = fs::remove_file(self.0.join("history.txt.pending"));
            let _ = fs::remove_dir(&self.0);
        }
    }

    #[test]
    fn disabled_never_persists_but_recent_is_recoverable() {
        let temp = Temp::new();
        let path = temp.file();
        let mut history = History::open(path.clone(), false, 30).unwrap();
        history.record("секрет", Some("app.exe")).unwrap();
        assert_eq!(history.recent(), Some("секрет"));
        assert!(history.search("").is_empty());
        assert!(!path.exists());
        history.configure(true, 7).unwrap();
        assert!(history.search("").is_empty());
        assert!(!path.exists());
        history.record("next", None).unwrap();
        assert_eq!(history.search("")[0].text, "next");
        history.configure(false, 7).unwrap();
        assert!(path.exists());
        assert!(history.search("").is_empty());
        history.record("RAM only", None).unwrap();
        history.configure(true, 7).unwrap();
        assert_eq!(history.search("").len(), 1);
        assert_eq!(history.search("")[0].text, "next");
        history.configure(false, 7).unwrap();
        assert_eq!(history.recent(), Some("RAM only"));
        history.clear().unwrap();
        assert!(!path.exists());
        assert_eq!(history.recent(), None);
    }

    #[test]
    fn roundtrip_search_and_basename_only() {
        let temp = Temp::new();
        let path = temp.file();
        let mut history = History::open(path.clone(), true, 30).unwrap();
        history
            .record(
                "hello\tworld\nПривет\\!",
                Some(r"C:\Users\Private\Game.EXE"),
            )
            .unwrap();
        history.record("Привет второй", Some("editor.exe")).unwrap();
        let raw = fs::read_to_string(&path).unwrap();
        assert!(!raw.contains("Private"));
        assert!(!history.pending_path().exists());
        drop(history);
        let history = History::open(path, true, 30).unwrap();
        assert_eq!(history.search("ПРИВЕТ").len(), 2);
        assert_eq!(
            history.search("game.exe")[0].text,
            "hello\tworld\nПривет\\!"
        );
        assert_eq!(
            history.search("game.exe")[0].app.as_deref(),
            Some("game.exe")
        );
        assert_eq!(history.search("")[0].text, "Привет второй");
        assert_eq!(history.recent(), None, "recent is intentionally RAM-only");
    }

    #[test]
    fn count_size_and_retention_are_bounded() {
        let temp = Temp::new();
        let now = now();
        let mut history = History::open(temp.file(), true, 1).unwrap();
        history.entries.push(HistoryEntry {
            timestamp: now.saturating_sub(2 * DAY),
            text: "expired".into(),
            app: None,
        });
        for i in 0..MAX_ENTRIES + 1 {
            history.entries.push(HistoryEntry {
                timestamp: now,
                text: format!("phrase {i}"),
                app: None,
            });
        }
        history.prune_at(now);
        assert_eq!(history.entries.len(), MAX_ENTRIES);
        assert!(!history
            .entries
            .iter()
            .any(|e| e.text == "expired" || e.text == "phrase 0"));
        history.record(&"Ж".repeat(MAX_TEXT_BYTES), None).unwrap();
        assert_eq!(history.recent().unwrap().len(), MAX_TEXT_BYTES);
        assert!(history.recent().unwrap().is_char_boundary(MAX_TEXT_BYTES));
    }

    #[test]
    fn invalid_or_title_like_apps_are_not_saved() {
        assert_eq!(app_basename("My browser tab"), None);
        assert_eq!(app_basename("window.exe\nPrivate"), None);
        assert_eq!(
            app_basename(r"C:\Program Files\Editor.EXE"),
            Some("editor.exe".into())
        );
        assert_eq!(app_basename("../editor.exe"), Some("editor.exe".into()));
    }
}

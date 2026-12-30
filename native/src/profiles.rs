//! Deterministic local dictionary with executable-basename profiles.
//!
//! Example configuration:
//! l m u => LMU
//! мозa => MOZA
//! [lemansultimate.exe]
//! аэробокс => aero box
//! [global]
//! джи ти три => GT3
//!
//! No network, process title, clipboard, or command execution is involved.
use std::collections::BTreeMap;

const MAX_SOURCE_BYTES: usize = 64 * 1024;
const MAX_RULES: usize = 256;
const MAX_TERM_BYTES: usize = 256;
const MAX_REPLACEMENT_BYTES: usize = 1024;
const MAX_OUTPUT_BYTES: usize = 1024 * 1024;

#[derive(Clone, Debug)]
struct Rule {
    term: String,
    replacement: String,
    term_chars: usize,
}

#[derive(Clone, Debug, Default)]
pub(crate) struct Profiles {
    global: Vec<Rule>,
    apps: BTreeMap<String, Vec<Rule>>,
}

impl Profiles {
    /// Reload the user's local editable file at recognition completion.
    /// Read at most the documented limit to prevent unbounded allocations.
    pub fn from_file(path: &std::path::Path) -> Result<Self, String> {
        use std::io::Read;
        let file = match std::fs::File::open(path) {
            Ok(file) => file,
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => {
                return Ok(Self::default())
            }
            Err(error) => return Err(format!("Cannot open dictionary: {error}")),
        };
        let mut bytes = Vec::new();
        file.take(MAX_SOURCE_BYTES as u64 + 1)
            .read_to_end(&mut bytes)
            .map_err(|error| format!("Cannot read dictionary: {error}"))?;
        if bytes.len() > MAX_SOURCE_BYTES {
            return Err("Dictionary exceeds 64 KiB".into());
        }
        let text = std::str::from_utf8(&bytes).map_err(|_| "Dictionary must be UTF-8")?;
        Self::parse(text.trim_start_matches('\u{feff}'))
    }

    /// Strict local text format: blank lines/comments, optional [global] and [app.exe]
    /// sections, then one phrase => replacement per line. Invalid rules produce an
    /// error with a line number; the caller can keep the previously valid profile.
    pub fn parse(source: &str) -> Result<Self, String> {
        if source.len() > MAX_SOURCE_BYTES {
            return Err("Dictionary exceeds 64 KiB".into());
        }
        let mut result = Self::default();
        let mut section: Option<String> = None;
        let mut count = 0usize;
        for (index, raw) in source.lines().enumerate() {
            let line = raw.trim();
            let number = index + 1;
            if line.is_empty() || line.starts_with('#') {
                continue;
            }
            if line.starts_with('[') {
                let name = line
                    .strip_prefix('[')
                    .and_then(|v| v.strip_suffix(']'))
                    .map(str::trim)
                    .ok_or_else(|| format!("Invalid profile section on line {number}"))?;
                if name.eq_ignore_ascii_case("global") {
                    section = None;
                } else {
                    section = Some(normalize_app(name).ok_or_else(|| {
                        format!("Expected an executable basename on line {number}")
                    })?);
                }
                continue;
            }
            let (term, replacement) = line
                .split_once("=>")
                .ok_or_else(|| format!("Expected phrase => replacement on line {number}"))?;
            let term = term.trim();
            let replacement = replacement.trim();
            if term.is_empty()
                || term.len() > MAX_TERM_BYTES
                || replacement.len() > MAX_REPLACEMENT_BYTES
                || term
                    .chars()
                    .chain(replacement.chars())
                    .any(char::is_control)
            {
                return Err(format!(
                    "Invalid or oversized dictionary rule on line {number}"
                ));
            }
            count += 1;
            if count > MAX_RULES {
                return Err("Dictionary exceeds 256 rules".into());
            }
            let rules = match section.as_deref() {
                Some(app) => result.apps.entry(app.to_owned()).or_default(),
                None => &mut result.global,
            };
            if rules.iter().any(|rule| eq_caseless(&rule.term, term)) {
                return Err(format!("Duplicate dictionary term on line {number}"));
            }
            rules.push(Rule {
                term: term.to_owned(),
                replacement: replacement.to_owned(),
                term_chars: term.chars().count(),
            });
        }
        Ok(result)
    }

    /// Apply only once, selecting the longest matching phrase at each position.
    /// Per-app rules override equally specific global rules. Nonmatching text,
    /// punctuation, and whitespace are preserved. Replacements never cascade.
    pub fn apply(&self, text: &str, executable: Option<&str>) -> String {
        let app = executable
            .and_then(|path| path.rsplit(['/', '\\']).next())
            .and_then(normalize_app);
        let local = app.as_ref().and_then(|name| self.apps.get(name));
        if self.global.is_empty() && local.is_none_or(Vec::is_empty) {
            return text.to_owned();
        }
        let mut rules: Vec<(&Rule, bool)> = self.global.iter().map(|r| (r, false)).collect();
        if let Some(local) = local {
            rules.extend(local.iter().map(|r| (r, true)));
        }
        // Stable ordering means identical length/scope ties use configuration order.
        rules.sort_by(|(a, app_a), (b, app_b)| {
            b.term_chars
                .cmp(&a.term_chars)
                .then_with(|| app_b.cmp(app_a))
        });
        let mut result = String::with_capacity(text.len());
        let mut offset = 0usize;
        while offset < text.len() {
            if let Some((rule, bytes)) = rules.iter().find_map(|(rule, _)| {
                matching_bytes(text, offset, &rule.term).map(|bytes| (*rule, bytes))
            }) {
                if result.len().saturating_add(rule.replacement.len()) > MAX_OUTPUT_BYTES {
                    // Fail closed to unchanged text; never silently truncate a phrase.
                    return text.to_owned();
                }
                result.push_str(&rule.replacement);
                offset += bytes;
            } else {
                let c = text[offset..].chars().next().expect("valid UTF-8 offset");
                result.push(c);
                offset += c.len_utf8();
            }
        }
        result
    }
}

fn normalize_app(name: &str) -> Option<String> {
    // The configuration must name just an executable, not an absolute path or title.
    if name.is_empty()
        || name.len() > 256
        || name.contains(['/', '\\', ':', '[', ']'])
        || name.chars().any(|c| c.is_control())
        || !name.to_ascii_lowercase().ends_with(".exe")
    {
        return None;
    }
    Some(name.to_lowercase())
}

fn eq_caseless(a: &str, b: &str) -> bool {
    let mut aa = a.chars();
    let mut bb = b.chars();
    loop {
        match (aa.next(), bb.next()) {
            (Some(a), Some(b)) if a.to_lowercase().eq(b.to_lowercase()) => {}
            (None, None) => return true,
            _ => return false,
        }
    }
}

fn word_char(c: char) -> bool {
    c.is_alphanumeric() || c == '_'
}

fn matching_bytes(text: &str, offset: usize, term: &str) -> Option<usize> {
    let first = term.chars().next()?;
    let previous = text[..offset].chars().next_back();
    if word_char(first) && previous.is_some_and(word_char) {
        return None;
    }
    let mut rest = text[offset..].chars();
    let mut matched_size = 0usize;
    let mut last = first;
    for wanted in term.chars() {
        let actual = rest.next()?;
        if !actual.to_lowercase().eq(wanted.to_lowercase()) {
            return None;
        }
        matched_size += actual.len_utf8();
        last = wanted;
    }
    if word_char(last) && rest.next().is_some_and(word_char) {
        return None;
    }
    Some(matched_size)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn local_file_can_be_reloaded_and_is_bounded() {
        let path = std::env::temp_dir().join(format!(
            "smart-profiles-test-{}-{}.txt",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap()
                .as_nanos()
        ));
        assert_eq!(
            Profiles::from_file(&path).unwrap().apply("gt three", None),
            "gt three"
        );
        std::fs::write(&path, "\u{feff}gt three => GT3").unwrap();
        assert_eq!(
            Profiles::from_file(&path).unwrap().apply("gt three", None),
            "GT3"
        );
        std::fs::write(&path, vec![b'x'; MAX_SOURCE_BYTES + 1]).unwrap();
        assert!(Profiles::from_file(&path).is_err());
        std::fs::remove_file(&path).unwrap();
    }

    #[test]
    fn longest_match_case_and_word_boundaries() {
        let dictionary =
            Profiles::parse("мо => MO\nмоза => MOZA\nмоза рейсинг => MOZA Racing\ndrive => Drive")
                .unwrap();
        assert_eq!(
            dictionary.apply("Моза РЕЙСИНГ / моза; промоза drive driver", None),
            "MOZA Racing / MOZA; промоза Drive driver"
        );
        assert_eq!(
            dictionary.apply("test_drive, drive_2", None),
            "test_drive, drive_2"
        );
    }

    #[test]
    fn per_app_override_and_global_fallback() {
        let dictionary = Profiles::parse(
            "l m u => LMU\n[editor.exe]\nl m u => editor phrase\n[global]\nGT three => GT3",
        )
        .unwrap();
        assert_eq!(
            dictionary.apply("l m u and gt three", Some(r"C:\Apps\EDITOR.EXE")),
            "editor phrase and GT3"
        );
        assert_eq!(
            dictionary.apply("l m u and gt three", Some("game.exe")),
            "LMU and GT3"
        );
    }

    #[test]
    fn non_cascading_and_empty_replacement() {
        let dictionary = Profiles::parse("alpha => beta\nbeta => gamma\nerase =>").unwrap();
        assert_eq!(dictionary.apply("alpha beta erase!", None), "beta gamma !");
    }

    #[test]
    fn rejects_invalid_and_duplicate_rules() {
        assert!(Profiles::parse("something").is_err());
        assert!(Profiles::parse("a => one\nA => two").is_err());
        assert!(Profiles::parse("[C:\\private\\app.exe]\na => b").is_err());
        assert!(Profiles::parse("[window title]\na => b").is_err());
        assert!(Profiles::parse("=> replacement").is_err());
        assert!(Profiles::parse(&"a".repeat(MAX_SOURCE_BYTES + 1)).is_err());
    }
}

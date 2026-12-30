use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub hotkey: usize,
    pub language: usize,
    pub microphone: u32,
    pub russian_ui: bool,
    pub show_on_start: bool,
    pub toggle: bool,
    pub always_pill: bool,
    pub voice_commands: bool,
    pub backend: usize,
    pub priority: usize,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: 0,
            language: 0,
            microphone: u32::MAX,
            russian_ui: false,
            show_on_start: true,
            toggle: false,
            always_pill: false,
            voice_commands: false,
            backend: 0,
            priority: 0,
        }
    }
}
impl Settings {
    pub fn path() -> PathBuf {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("SMART-Govorilka-Rust")
            .join("settings.ini")
    }
    pub fn parse(raw: &str) -> Self {
        let mut s = Self::default();
        for line in raw.lines() {
            if let Some((key, value)) = line.split_once('=') {
                match key.trim() {
                    "hotkey" => {
                        s.hotkey = value.parse::<usize>().ok().filter(|x| *x < 5).unwrap_or(0)
                    }
                    "language" => {
                        s.language = value.parse::<usize>().ok().filter(|x| *x < 5).unwrap_or(0)
                    }
                    "microphone" => s.microphone = value.parse().unwrap_or(u32::MAX),
                    "russian_ui" => s.russian_ui = value == "1",
                    "show_on_start" => s.show_on_start = value != "0",
                    "toggle" => s.toggle = value == "1",
                    "always_pill" => s.always_pill = value == "1",
                    "voice_commands" => s.voice_commands = value == "1",
                    "backend" => {
                        s.backend = value.parse::<usize>().ok().filter(|x| *x < 4).unwrap_or(0)
                    }
                    "priority" => {
                        s.priority = value.parse::<usize>().ok().filter(|x| *x < 3).unwrap_or(0)
                    }
                    _ => {}
                }
            }
        }
        s
    }
    pub fn read(path: &Path) -> Self {
        fs::read_to_string(path)
            .map(|v| Self::parse(&v))
            .unwrap_or_default()
    }
    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        if let Some(parent) = path.parent() {
            fs::create_dir_all(parent)?;
        }
        let temp = path.with_extension("tmp");
        fs::write(&temp, format!("hotkey={}\nlanguage={}\nmicrophone={}\nrussian_ui={}\nshow_on_start={}\ntoggle={}\nalways_pill={}\nvoice_commands={}\nbackend={}\npriority={}\n", self.hotkey, self.language, self.microphone, self.russian_ui as u8, self.show_on_start as u8, self.toggle as u8, self.always_pill as u8, self.voice_commands as u8, self.backend, self.priority))?;
        fs::rename(&temp, path)
    }
    pub fn recognition_lang(&self, layout: usize) -> &'static str {
        match self.language {
            1 => "en",
            2 => "ru",
            3 => "uk",
            4 => "auto",
            _ => match layout & 0x3ff {
                0x09 => "en",
                0x19 => "ru",
                0x22 => "uk",
                _ => ["en", "ru", "uk"][self.priority],
            },
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn invalid_options_fall_back() {
        let s = Settings::parse(
            "hotkey=100\nlanguage=no\nmicrophone=-1\nrussian_ui=1\nshow_on_start=0\n",
        );
        assert_eq!(s.hotkey, 0);
        assert_eq!(s.language, 0);
        assert_eq!(s.microphone, u32::MAX);
        assert!(s.russian_ui);
        assert!(!s.show_on_start);
    }
    #[test]
    fn language_selection() {
        let mut s = Settings::default();
        assert_eq!(s.recognition_lang(0x04190419), "ru");
        s.language = 1;
        assert_eq!(s.recognition_lang(0x04190419), "en");
        s.language = 4;
        assert_eq!(s.recognition_lang(0), "auto");
    }
}

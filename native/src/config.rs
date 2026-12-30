use std::{
    fs,
    path::{Path, PathBuf},
};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Settings {
    pub hotkey: usize,
    pub custom_key: u16,
    pub custom_mods: u8,
    pub language: usize,
    pub microphone: u32,
    pub russian_ui: bool,
    pub show_on_start: bool,
    pub toggle: bool,
    pub always_pill: bool,
    pub voice_commands: bool,
    pub backend: usize,
    pub priority: usize,
    pub auto_enter: bool,
    pub trailing_space: bool,
    pub restore_clipboard: bool,
    pub beeps: bool,
    pub autostart: bool,
    pub check_updates: bool,
    pub prompt: String,
    pub double_tap: bool,
    pub history_enabled: bool,
    pub history_days: u32,
    pub profile_enabled: bool,
}
impl Default for Settings {
    fn default() -> Self {
        Self {
            hotkey: 0,
            custom_key: 0x77,
            custom_mods: 0,
            language: 0,
            microphone: u32::MAX,
            russian_ui: false,
            show_on_start: true,
            toggle: false,
            always_pill: true,
            voice_commands: false,
            backend: 0,
            priority: 0,
            auto_enter: false,
            trailing_space: false,
            restore_clipboard: true,
            beeps: true,
            autostart: false,
            check_updates: false,
            prompt: String::new(),
            double_tap: false,
            history_enabled: false,
            history_days: 7,
            profile_enabled: false,
        }
    }
}
impl Settings {
    pub fn path() -> PathBuf {
        std::env::var_os("LOCALAPPDATA")
            .map(PathBuf::from)
            .unwrap_or_else(std::env::temp_dir)
            .join("SMART-Govorilka-Rust-1.5-Dev")
            .join("settings.ini")
    }
    pub fn parse(raw: &str) -> Self {
        let mut s = Self::default();
        for line in raw.lines() {
            if let Some((key, value)) = line.split_once('=') {
                match key.trim() {
                    "hotkey" => {
                        s.hotkey = value.parse::<usize>().ok().filter(|x| *x < 6).unwrap_or(0)
                    }
                    "custom_key" => {
                        s.custom_key = value
                            .parse::<u16>()
                            .ok()
                            .filter(|x| valid_custom_key(*x))
                            .unwrap_or(0x77)
                    }
                    "custom_mods" => {
                        s.custom_mods = value.parse::<u8>().ok().filter(|x| *x < 16).unwrap_or(0)
                    }
                    "language" => {
                        s.language = value.parse::<usize>().ok().filter(|x| *x < 5).unwrap_or(0)
                    }
                    "microphone" => s.microphone = value.parse().unwrap_or(u32::MAX),
                    "russian_ui" => s.russian_ui = value == "1",
                    "show_on_start" => s.show_on_start = value != "0",
                    "toggle" => s.toggle = value == "1",
                    "double_tap" => s.double_tap = value == "1",
                    "history_enabled" => s.history_enabled = value == "1",
                    "history_days" => {
                        s.history_days = value
                            .parse::<u32>()
                            .ok()
                            .filter(|n| (1..=90).contains(n))
                            .unwrap_or(7)
                    }
                    "profile_enabled" => s.profile_enabled = value == "1",
                    "always_pill" => s.always_pill = value == "1",
                    "voice_commands" => s.voice_commands = value == "1",
                    "backend" => {
                        s.backend = value.parse::<usize>().ok().filter(|x| *x < 4).unwrap_or(0)
                    }
                    "priority" => {
                        s.priority = value.parse::<usize>().ok().filter(|x| *x < 3).unwrap_or(0)
                    }
                    "auto_enter" => s.auto_enter = value == "1",
                    "trailing_space" => s.trailing_space = value == "1",
                    "restore_clipboard" => s.restore_clipboard = value != "0",
                    "beeps" => s.beeps = value != "0",
                    "autostart" => s.autostart = value == "1",
                    "check_updates" => s.check_updates = value == "1",
                    "prompt" => {
                        s.prompt = value
                            .chars()
                            .filter(|c| !c.is_control())
                            .take(1000)
                            .collect()
                    }
                    _ => {}
                }
            }
        }
        if s.double_tap {
            s.toggle = false;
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
        fs::write(&temp, format!("hotkey={}\ncustom_key={}\ncustom_mods={}\nlanguage={}\nmicrophone={}\nrussian_ui={}\nshow_on_start={}\ntoggle={}\nalways_pill={}\nvoice_commands={}\nbackend={}\npriority={}\nauto_enter={}\ntrailing_space={}\nrestore_clipboard={}\nbeeps={}\nautostart={}\ncheck_updates={}\nprompt={}\ndouble_tap={}\nhistory_enabled={}\nhistory_days={}\nprofile_enabled={}\n", self.hotkey, self.custom_key, self.custom_mods, self.language, self.microphone, self.russian_ui as u8, self.show_on_start as u8, self.toggle as u8, self.always_pill as u8, self.voice_commands as u8, self.backend, self.priority, self.auto_enter as u8, self.trailing_space as u8, self.restore_clipboard as u8, self.beeps as u8, self.autostart as u8, self.check_updates as u8, self.prompt.chars().filter(|c| !c.is_control()).take(1000).collect::<String>(),self.double_tap as u8,self.history_enabled as u8,self.history_days.clamp(1,90),self.profile_enabled as u8))?;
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
pub fn valid_custom_key(key: u16) -> bool {
    matches!(key,0x05|0x06|0x08|0x09|0x0C|0x0D|0x14|0x20..=0x2E|0x30..=0x39|0x41..=0x5A|0x5D|0x60..=0x87|0x90|0x91|0xAD..=0xB7|0xBA..=0xC0|0xDB..=0xDF|0xE2)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn private_v15_settings_default_to_no_history_and_no_profiles() {
        let d = Settings::default();
        assert!(!d.history_enabled && !d.profile_enabled && !d.double_tap);
        assert_eq!(d.history_days, 7);
        let s = Settings::parse(
            "toggle=1\ndouble_tap=1\nhistory_enabled=1\nhistory_days=999\nprofile_enabled=1\n",
        );
        assert!(s.double_tap && !s.toggle && s.history_enabled && s.profile_enabled);
        assert_eq!(s.history_days, 7);
    }
    #[test]
    fn old_ui_settings_keep_legacy_defaults_and_parse_new_options() {
        let defaults = Settings::parse("");
        assert!(defaults.always_pill && defaults.restore_clipboard && defaults.beeps);
        assert!(
            !defaults.auto_enter
                && !defaults.trailing_space
                && !defaults.autostart
                && !defaults.check_updates
        );
        let s = Settings::parse("auto_enter=1\ntrailing_space=1\nrestore_clipboard=0\nbeeps=0\nautostart=1\ncheck_updates=1\nprompt=LMU, MOZA, GT3=1\n");
        assert!(s.auto_enter && s.trailing_space && s.autostart && s.check_updates);
        assert!(!s.restore_clipboard && !s.beeps);
        assert_eq!(s.prompt, "LMU, MOZA, GT3=1");
    }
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
    #[test]
    fn custom_binding_validation() {
        let s = Settings::parse("hotkey=5\ncustom_key=75\ncustom_mods=3\n");
        assert_eq!((s.hotkey, s.custom_key, s.custom_mods), (5, 75, 3));
        let s = Settings::parse("hotkey=5\ncustom_key=65535\ncustom_mods=255\n");
        assert_eq!((s.custom_key, s.custom_mods), (0x77, 0));
    }
}

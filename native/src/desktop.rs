use crate::config::Settings;
use smart_govorilka::whisper::{WhisperDevice, WhisperEngine};
use smart_govorilka::Engine;
#[path = "desktop_ui.rs"]
mod gui;
use std::{
    mem::{size_of, zeroed},
    path::{Path, PathBuf},
    ptr::null,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::LibraryLoader::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
const TICK: usize = 1;
const TRAY_MSG: u32 = WM_APP + 1;
const HOTKEYS: [u16; 5] = [VK_RCONTROL, VK_RMENU, VK_F8, VK_F9, VK_F10];
fn current_modifiers() -> u8 {
    unsafe {
        (u8::from(GetAsyncKeyState(VK_CONTROL as i32) < 0))
            | (u8::from(GetAsyncKeyState(VK_MENU as i32) < 0) << 1)
            | (u8::from(GetAsyncKeyState(VK_SHIFT as i32) < 0) << 2)
            | (u8::from(
                GetAsyncKeyState(VK_LWIN as i32) < 0 || GetAsyncKeyState(VK_RWIN as i32) < 0,
            ) << 3)
    }
}
fn custom_down(settings: &Settings) -> bool {
    unsafe {
        if settings.hotkey < HOTKEYS.len() {
            GetAsyncKeyState(HOTKEYS[settings.hotkey] as i32) < 0
        } else {
            crate::config::valid_custom_key(settings.custom_key)
                && GetAsyncKeyState(settings.custom_key as i32) < 0
                && current_modifiers() == settings.custom_mods
        }
    }
}

fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
#[path = "microphone.rs"]
mod microphone;
use microphone::Recorder;
fn focused_child(target: HWND) -> HWND {
    unsafe {
        let mut info: GUITHREADINFO = zeroed();
        info.cbSize = size_of::<GUITHREADINFO>() as u32;
        if target != 0
            && GetGUIThreadInfo(
                GetWindowThreadProcessId(target, std::ptr::null_mut()),
                &mut info,
            ) != 0
        {
            info.hwndFocus
        } else {
            0
        }
    }
}
fn insert(target: HWND, focus: HWND, text: &str) -> Result<(), String> {
    unsafe {
        if target == 0
            || GetForegroundWindow() != target
            || (focus != 0 && focused_child(target) != focus)
        {
            return Err("Focus changed; text not inserted".into());
        }
        if [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .into_iter()
            .any(|k| GetAsyncKeyState(k as i32) < 0)
        {
            return Err("Modifier held; text not inserted".into());
        }
        let mut inputs = Vec::new();
        let clean: String = text
            .chars()
            .map(|c| if c.is_control() { ' ' } else { c })
            .collect();
        for unit in clean.encode_utf16() {
            for flag in [KEYEVENTF_UNICODE, KEYEVENTF_UNICODE | KEYEVENTF_KEYUP] {
                inputs.push(INPUT {
                    r#type: INPUT_KEYBOARD,
                    Anonymous: INPUT_0 {
                        ki: KEYBDINPUT {
                            wVk: 0,
                            wScan: unit,
                            dwFlags: flag,
                            time: 0,
                            dwExtraInfo: 0,
                        },
                    },
                });
            }
        }
        if inputs.is_empty() {
            return Ok(());
        }
        if SendInput(
            inputs.len() as u32,
            inputs.as_ptr(),
            size_of::<INPUT>() as i32,
        ) != inputs.len() as u32
        {
            return Err("Windows blocked text insertion (possibly elevated target)".into());
        }
        Ok(())
    }
}
struct State {
    engine: Engine,
    base: PathBuf,
    settings: Settings,
    settings_path: PathBuf,
    panel: Option<gui::Panel>,
    paused: bool,
    setup: Option<Receiver<Result<(), String>>>,
    tray: bool,
    icon: HICON,
    taskbar_message: u32,
    target_focus: HWND,
    last_phrase: String,
    waveform: [f32; 11],
    custom_pressed: bool,
    dragging: bool,
    drag_origin: POINT,
    drag_rect: RECT,
    last_down: bool,
    rec: Option<Recorder>,
    test_rec: Option<Recorder>,
    test_started: Instant,
    target_valid: bool,
    target: HWND,
    lang: &'static str,
    started: Instant,
    waiting: Option<Receiver<Result<(String, String), String>>>,
    message: String,
    hide_at: Option<Instant>,
}
impl State {
    fn status(&self, en: &str, ru: &str) -> String {
        if self.settings.russian_ui {
            ru.into()
        } else {
            en.into()
        }
    }
    fn show(&mut self, hwnd: HWND, s: String) {
        self.message = s;
        unsafe {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                0,
                0,
                0,
                0,
                SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE,
            );
            InvalidateRect(hwnd, null(), 0);
        }
    }
    fn whisper(&self) -> Option<WhisperEngine> {
        let device = match self.settings.backend {
            1 => WhisperDevice::Auto,
            2 => WhisperDevice::Vulkan,
            3 => WhisperDevice::Cpu,
            _ => return None,
        };
        WhisperEngine::from_base(&self.base, "large-v3-turbo", device).ok()
    }
    fn ready(&self) -> bool {
        self.whisper()
            .map(|w| w.missing_assets().is_empty())
            .unwrap_or_else(|| self.engine.missing_assets().is_empty())
    }
    fn idle(&mut self, hwnd: HWND) {
        self.message = self.status("Ready to dictate", "Готов к диктовке");
        self.waveform = [0.; 11];
        unsafe {
            if self.settings.always_pill && !self.paused && self.ready() {
                ShowWindow(hwnd, SW_SHOWNOACTIVATE);
                InvalidateRect(hwnd, null(), 0);
            } else {
                ShowWindow(hwnd, SW_HIDE);
            }
        }
    }
    fn start_recording(&mut self, hwnd: HWND) {
        if self.paused || self.waiting.is_some() || self.rec.is_some() || self.test_rec.is_some() {
            return;
        }
        if !self.ready() {
            self.show(
                hwnd,
                self.status(
                    "Model missing — open settings",
                    "Нет модели — открой настройки",
                ),
            );
            self.hide_at = Some(Instant::now() + Duration::from_secs(5));
            return;
        }
        unsafe {
            self.target = GetForegroundWindow();
        }
        if self.target == 0
            || self.target == hwnd
            || self.panel.as_ref().is_some_and(|p| p.hwnd == self.target)
        {
            return;
        }
        self.target_focus = focused_child(self.target);
        self.target_valid = true;
        unsafe {
            let thread = GetWindowThreadProcessId(self.target, std::ptr::null_mut());
            self.lang = self
                .settings
                .recognition_lang(GetKeyboardLayout(thread) as usize);
        }
        self.hide_at = None;
        match Recorder::start(self.settings.microphone) {
            Ok(rec) => {
                self.rec = Some(rec);
                self.started = Instant::now();
                self.waveform = [0.; 11];
                self.show(
                    hwnd,
                    format!("{}  0:00", self.status("Listening", "Запись")),
                );
            }
            Err(e) => {
                self.custom_pressed = false;
                self.show(hwnd, e);
                self.hide_at = Some(Instant::now() + Duration::from_secs(5));
            }
        }
    }
    fn cancel_recording(&mut self, hwnd: HWND) {
        self.rec.take();
        self.custom_pressed = false;
        self.idle(hwnd);
    }
    fn finish_recording(&mut self, hwnd: HWND) {
        let Some(rec) = self.rec.take() else {
            return;
        };
        self.custom_pressed = false;
        let samples = match rec.try_finish() {
            Ok(v) => v,
            Err(e) => {
                self.show(hwnd, e);
                self.hide_at = Some(Instant::now() + Duration::from_secs(5));
                return;
            }
        };
        if samples.len() < 3200 {
            self.idle(hwnd);
            return;
        }
        let (tx, rx) = mpsc::channel();
        let engine = self.engine.clone();
        let whisper = self.whisper();
        let lang = self.lang;
        self.waiting = Some(rx);
        self.show(hwnd, self.status("Recognizing…", "Распознавание…"));
        std::thread::spawn(move || {
            let result = if let Some(w) = whisper {
                w.transcribe(&samples, lang).map(|r| (r.language, r.text))
            } else {
                engine.transcribe(&samples, lang)
            };
            let _ = tx.send(result);
        });
    }
    fn click_pill(&mut self, hwnd: HWND) {
        if self.rec.is_some() {
            self.finish_recording(hwnd);
        } else if self.waiting.is_none() {
            self.start_recording(hwnd);
            self.custom_pressed = self.rec.is_some();
        }
    }
    fn test_microphone(&mut self, hwnd: HWND) {
        if self.test_rec.take().is_some() {
            if let Some(p) = self.panel.as_ref() {
                p.set_mic_level(0.0);
                p.set_status(
                    &self.status("Microphone test stopped", "Проверка микрофона завершена"),
                );
            }
            return;
        }
        if self.waiting.is_some() || self.setup.is_some() {
            return;
        }
        self.cancel_recording(hwnd);
        let device = self
            .panel
            .as_ref()
            .map(|p| p.read_settings(&self.settings).microphone)
            .unwrap_or(self.settings.microphone);
        match Recorder::start(device) {
            Ok(rec) => {
                self.test_rec = Some(rec);
                self.test_started = Instant::now();
                if let Some(p) = self.panel.as_ref() {
                    p.set_status(&self.status(
                        "Speak to test microphone (5 s, no saving)",
                        "Говори для проверки микрофона (5 секунд, без сохранения)",
                    ));
                }
            }
            Err(e) => {
                if let Some(p) = self.panel.as_ref() {
                    p.set_status(&e);
                }
            }
        }
    }
    fn install_models(&mut self, hwnd: HWND) {
        if self.setup.is_some() || self.rec.is_some() || self.waiting.is_some() {
            return;
        }
        let base = self.base.clone();
        let whisper = self.settings.backend != 0;
        let (tx, rx) = mpsc::channel();
        self.setup = Some(rx);
        if let Some(p) = self.panel.as_ref() {
            p.set_status(&if whisper {
                self.status(
                    "Downloading verified Whisper Turbo (~560 MB)…",
                    "Загрузка проверенного Whisper Turbo (~560 МБ)…",
                )
            } else {
                self.status(
                    "Downloading verified TinyASR files (~37 MB)…",
                    "Загрузка проверенных моделей TinyASR (~37 МБ)…",
                )
            });
            p.set_install_enabled(false);
        }
        std::thread::spawn(move || {
            use std::os::windows::process::CommandExt;
            let script = if whisper {
                "tools/prepare_whisper.ps1"
            } else {
                "tools/prepare_models.ps1"
            };
            let result = std::process::Command::new("powershell.exe")
                .args([
                    "-NoProfile",
                    "-NonInteractive",
                    "-ExecutionPolicy",
                    "RemoteSigned",
                    "-File",
                ])
                .arg(base.join(script))
                .arg(if whisper { "-AppDir" } else { "-Destination" })
                .arg(&base)
                .creation_flags(0x08000000)
                .output();
            let out = match result {
                Ok(o) if o.status.success() => Ok(()),
                Ok(o) => Err(format!(
                    "Model setup failed: {}",
                    String::from_utf8_lossy(&o.stderr)
                        .chars()
                        .take(240)
                        .collect::<String>()
                )),
                Err(e) => Err(e.to_string()),
            };
            let _ = tx.send(out);
        });
        self.idle(hwnd);
    }
    fn show_panel(&self) {
        if let Some(p) = self.panel.as_ref() {
            p.show();
        }
    }
    fn apply_settings(&mut self, hwnd: HWND) {
        if self.setup.is_some() || self.test_rec.is_some() {
            if let Some(p) = self.panel.as_ref() {
                p.set_status(&self.status(
                    "Wait for the model download to finish",
                    "Дождись завершения загрузки модели",
                ));
            }
            return;
        }
        if let Some(p) = self.panel.as_ref() {
            self.settings = p.read_settings(&self.settings);
            if let Err(e) = self.settings.save(&self.settings_path) {
                p.set_status(&format!("Settings not saved: {e}"));
            } else {
                p.set_status(&self.status("Settings saved", "Настройки сохранены"));
            }
            p.relabel(&self.settings);
            p.set_pause(self.paused, self.settings.russian_ui);
        }
        self.cancel_recording(hwnd);
        self.last_down = true; // do not start a recording due to pressing Apply or a held key
    }
    fn pause(&mut self, hwnd: HWND) {
        self.paused = !self.paused;
        self.cancel_recording(hwnd);
        if let Some(p) = self.panel.as_ref() {
            p.set_pause(self.paused, self.settings.russian_ui);
        }
    }
    fn command_or_insert(&mut self, text: &str) -> Result<(), String> {
        if text.trim().is_empty() {
            return Ok(());
        }
        if self.paused {
            return Err("Dictation paused".into());
        }
        if !self.target_valid {
            self.last_phrase = text.to_string();
            return Err(self.status(
                "Focus changed; phrase saved for recovery",
                "Фокус изменился; фраза сохранена для повтора",
            ));
        }
        if self.settings.voice_commands {
            if let Some(cmd) = gui::voice_command(text) {
                return gui::execute_command(cmd, self.target);
            }
        }
        self.last_phrase = text.to_string();
        insert(self.target, self.target_focus, text)
    }
    fn tick(&mut self, hwnd: HWND) {
        unsafe {
            let down = custom_down(&self.settings);
            let in_panel = self
                .panel
                .as_ref()
                .is_some_and(|p| p.hwnd == GetForegroundWindow());
            if self.target != 0 && GetForegroundWindow() != self.target {
                self.target_valid = false;
            }
            if self.test_rec.is_some() {
                let mut finished =
                    self.test_started.elapsed() >= Duration::from_secs(5) || !in_panel;
                if let Some(rec) = self.test_rec.as_mut() {
                    if rec.collect(true).is_err() {
                        finished = true;
                    }
                    if let Some(p) = self.panel.as_ref() {
                        p.set_mic_level(rec.peak);
                    }
                }
                if finished {
                    self.test_rec.take();
                    if let Some(p) = self.panel.as_ref() {
                        p.set_mic_level(0.0);
                        p.set_status(
                            &self
                                .status("Microphone test finished", "Проверка микрофона завершена"),
                        );
                    }
                }
                self.last_down = down;
                return;
            }
            let edge = down && !self.last_down;
            let shortcut =
                self.settings.hotkey < 2 && (0x30..=0x5a).any(|k| GetAsyncKeyState(k) < 0);
            if edge && !shortcut && !in_panel && !self.paused && self.waiting.is_none() {
                if self.settings.toggle && self.rec.is_some() {
                    self.finish_recording(hwnd);
                } else if self.rec.is_none() {
                    self.start_recording(hwnd);
                }
            }
            if self.rec.is_some()
                && (shortcut || self.paused || GetForegroundWindow() != self.target)
            {
                self.cancel_recording(hwnd);
            }
            let mut finished = false;
            if let Some(rec) = self.rec.as_mut() {
                if let Err(e) = rec.collect(true) {
                    self.rec.take();
                    self.show(hwnd, e);
                    self.hide_at = Some(Instant::now() + Duration::from_secs(5));
                    self.last_down = down;
                    return;
                }
                let secs = self.started.elapsed().as_secs();
                finished = secs >= 120 || (!down && !self.settings.toggle && !self.custom_pressed);
                self.waveform.rotate_left(1);
                self.waveform[10] = rec.peak;
                self.message = format!(
                    "{}  {}:{:02}",
                    if self.settings.russian_ui {
                        "Запись"
                    } else {
                        "Listening"
                    },
                    secs / 60,
                    secs % 60
                );
                InvalidateRect(hwnd, null(), 0);
            }
            if finished {
                self.finish_recording(hwnd);
            }
            if !down
                && ![VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
                    .into_iter()
                    .any(|k| GetAsyncKeyState(k as i32) < 0)
            {
                if let Some(r) = self.waiting.as_ref() {
                    match r.try_recv() {
                        Ok(result) => {
                            self.waiting = None;
                            match result.and_then(|(_, text)| self.command_or_insert(&text)) {
                                Ok(()) => {
                                    self.idle(hwnd);
                                }
                                Err(e) => {
                                    self.show(hwnd, e);
                                    self.hide_at = Some(Instant::now() + Duration::from_secs(5));
                                }
                            }
                        }
                        Err(mpsc::TryRecvError::Disconnected) => {
                            self.waiting = None;
                            self.show(hwnd, "Recognition stopped".into());
                            self.hide_at = Some(Instant::now() + Duration::from_secs(5));
                        }
                        Err(mpsc::TryRecvError::Empty) => {}
                    }
                }
            }
            if let Some(rx) = self.setup.as_ref() {
                match rx.try_recv() {
                    Ok(result) => {
                        self.setup = None;
                        let msg = match result {
                            Ok(()) if self.ready() => self.status(
                                "Models ready. Start speaking!",
                                "Модели готовы. Можно говорить!",
                            ),
                            Ok(()) => {
                                self.status("Some model files are missing", "Не все модели найдены")
                            }
                            Err(e) => e,
                        };
                        if let Some(p) = self.panel.as_ref() {
                            p.set_status(&msg);
                            p.set_install_enabled(true);
                        }
                        self.idle(hwnd);
                    }
                    Err(mpsc::TryRecvError::Disconnected) => {
                        self.setup = None;
                        if let Some(p) = self.panel.as_ref() {
                            p.set_status("Setup stopped");
                            p.set_install_enabled(true);
                        }
                    }
                    Err(mpsc::TryRecvError::Empty) => {}
                }
            }
            if self.hide_at.is_some_and(|t| Instant::now() > t) {
                self.idle(hwnd);
                self.hide_at = None;
            }
            self.last_down = down;
        }
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
    if !ptr.is_null() && msg == (*ptr).taskbar_message && (*ptr).tray {
        gui::tray_icon(hwnd, (*ptr).icon, true);
        return 0;
    }
    match msg {
        WM_TIMER if !ptr.is_null() => {
            (*ptr).tick(hwnd);
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            let mut rect: RECT = zeroed();
            GetClientRect(hwnd, &mut rect);
            let brush = CreateSolidBrush(0x231e21);
            FillRect(dc, &rect, brush);
            DeleteObject(brush);
            SetBkMode(dc, TRANSPARENT as i32);
            let state = ptr.as_ref();
            let font = CreateFontW(
                -17,
                0,
                0,
                0,
                FW_SEMIBOLD as i32,
                0,
                0,
                0,
                DEFAULT_CHARSET as u32,
                OUT_DEFAULT_PRECIS as u32,
                CLIP_DEFAULT_PRECIS as u32,
                CLEARTYPE_QUALITY as u32,
                DEFAULT_PITCH as u32,
                wide("Segoe UI").as_ptr(),
            );
            let old = SelectObject(dc, font);
            let accent = if state.is_some_and(|s| s.rec.is_some()) {
                0xc07bf5
            } else {
                0x9fe0a2
            };
            let bar = CreateSolidBrush(accent);
            for i in 0..11 {
                let v = state.map(|s| s.waveform[i]).unwrap_or(0.0);
                let height = (5.0 + v.sqrt() * 28.0) as i32;
                let x = 14 + i as i32 * 6;
                let r = RECT {
                    left: x,
                    top: (48 - height) / 2,
                    right: x + 3,
                    bottom: (48 + height) / 2,
                };
                FillRect(dc, &r, bar);
            }
            DeleteObject(bar);
            let title = state.map(|s| s.message.as_str()).unwrap_or("SMART");
            let mut label = RECT {
                left: 90,
                top: 0,
                right: rect.right - 56,
                bottom: rect.bottom,
            };
            SetTextColor(dc, 0xf6f2f4);
            let s = wide(title);
            DrawTextW(
                dc,
                s.as_ptr(),
                (s.len() - 1) as i32,
                &mut label,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            let mut lang = RECT {
                left: rect.right - 54,
                top: 0,
                right: rect.right - 10,
                bottom: rect.bottom,
            };
            let tag = wide(
                &state
                    .map(|s| s.lang.to_uppercase())
                    .unwrap_or_else(|| "EN".into()),
            );
            SetTextColor(dc, accent);
            DrawTextW(
                dc,
                tag.as_ptr(),
                (tag.len() - 1) as i32,
                &mut lang,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE,
            );
            SelectObject(dc, old);
            DeleteObject(font);
            EndPaint(hwnd, &ps);
            0
        }
        TRAY_MSG if !ptr.is_null() => {
            match lp as u32 {
                WM_LBUTTONUP => (*ptr).show_panel(),
                WM_RBUTTONUP => gui::tray_menu(hwnd, &mut *ptr),
                _ => {}
            };
            0
        }
        WM_LBUTTONDOWN if !ptr.is_null() => {
            let s = &mut *ptr;
            s.dragging = true;
            GetCursorPos(&mut s.drag_origin);
            GetWindowRect(hwnd, &mut s.drag_rect);
            SetCapture(hwnd);
            0
        }
        WM_MOUSEMOVE if !ptr.is_null() && (*ptr).dragging => {
            let s = &mut *ptr;
            let mut p: POINT = zeroed();
            GetCursorPos(&mut p);
            SetWindowPos(
                hwnd,
                HWND_TOPMOST,
                s.drag_rect.left + p.x - s.drag_origin.x,
                s.drag_rect.top + p.y - s.drag_origin.y,
                0,
                0,
                SWP_NOSIZE | SWP_NOACTIVATE,
            );
            0
        }
        WM_LBUTTONUP if !ptr.is_null() => {
            let s = &mut *ptr;
            if s.dragging {
                let mut p: POINT = zeroed();
                GetCursorPos(&mut p);
                s.dragging = false;
                ReleaseCapture();
                if (p.x - s.drag_origin.x).abs() + (p.y - s.drag_origin.y).abs() < 5 {
                    s.click_pill(hwnd);
                }
            }
            0
        }
        WM_CAPTURECHANGED if !ptr.is_null() => {
            (*ptr).dragging = false;
            0
        }
        WM_RBUTTONUP if !ptr.is_null() => {
            (*ptr).show_panel();
            0
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_DESTROY => {
            if !ptr.is_null() && (*ptr).tray {
                gui::tray_icon(hwnd, (*ptr).icon, false);
            }
            KillTimer(hwnd, TICK);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
pub fn run(engine: Engine, base: &Path, self_test: bool) -> Result<(), String> {
    unsafe {
        SetProcessDPIAware();
        let instance = GetModuleHandleW(null());
        if !self_test {
            let existing = FindWindowW(wide("SmartGovorilkaPanel91488").as_ptr(), null());
            if existing != 0 {
                ShowWindow(existing, SW_SHOWNORMAL);
                SetForegroundWindow(existing);
                return Ok(());
            }
        }
        let class = wide("SmartGovorilkaOverlay");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return Err("Cannot register overlay".into());
        }
        let mut work: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut work as *mut RECT).cast(), 0);
        let w = 300;
        let h = 48;
        let hwnd = CreateWindowExW(
            WS_EX_TOPMOST | WS_EX_TOOLWINDOW | WS_EX_NOACTIVATE,
            class.as_ptr(),
            wide("SMART").as_ptr(),
            WS_POPUP,
            (work.left + work.right - w) / 2,
            work.bottom - h - 40,
            w,
            h,
            0,
            0,
            instance,
            null(),
        );
        if hwnd == 0 {
            return Err("Cannot create overlay".into());
        }
        SetWindowRgn(hwnd, CreateRoundRectRgn(0, 0, w, h, 24, 24), 1);
        let settings_path = Settings::path();
        let mut settings = Settings::read(&settings_path);
        if !settings_path.exists() {
            settings.russian_ui =
                smart_govorilka::language_from_layout(GetKeyboardLayout(0) as usize) == "ru";
        }
        let icon_path: Vec<u16> =
            std::os::windows::ffi::OsStrExt::encode_wide(base.join("SMART.ico").as_os_str())
                .chain(Some(0))
                .collect();
        let mut icon =
            LoadImageW(0, icon_path.as_ptr(), IMAGE_ICON, 32, 32, LR_LOADFROMFILE) as HICON;
        if icon == 0 {
            icon = LoadIconW(0, IDI_APPLICATION);
        }
        let mut state = Box::new(State {
            engine,
            base: base.to_path_buf(),
            settings,
            settings_path,
            panel: None,
            paused: false,
            setup: None,
            tray: false,
            icon,
            taskbar_message: RegisterWindowMessageW(wide("TaskbarCreated").as_ptr()),
            target_focus: 0,
            last_phrase: String::new(),
            waveform: [0.; 11],
            custom_pressed: false,
            dragging: false,
            drag_origin: zeroed(),
            drag_rect: zeroed(),
            last_down: true,
            rec: None,
            test_rec: None,
            test_started: Instant::now(),
            target_valid: false,
            target: 0,
            lang: "en",
            started: Instant::now(),
            waiting: None,
            message: "SMART".into(),
            hide_at: None,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *state as *mut State) as isize);
        state.panel = Some(gui::Panel::create(instance, hwnd, &mut *state)?);
        if self_test {
            let panel = state.panel.as_ref().unwrap();
            if panel.read_settings(&state.settings) != state.settings {
                return Err("Settings roundtrip failed".into());
            }
            panel.close();
            DestroyWindow(hwnd);
            return Ok(());
        }
        state.tray = gui::tray_icon(hwnd, icon, true);
        if state.settings.show_on_start || !state.ready() || !state.tray {
            state.show_panel();
        }
        state.idle(hwnd);
        if SetTimer(hwnd, TICK, 20, None) == 0 {
            DestroyWindow(hwnd);
            return Err("Cannot start hotkey polling".into());
        }
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        if let Some(p) = state.panel.as_ref() {
            p.close();
        }
        Ok(())
    }
}

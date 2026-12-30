//! Native SMART settings, tray and strictly allowlisted spoken commands.
use super::{wide, Settings, State, TRAY_MSG};
use std::{
    mem::{size_of, zeroed},
    ptr::null,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Media::Audio::*,
    UI::{Input::KeyboardAndMouse::EnableWindow, Shell::*, WindowsAndMessaging::*},
};

const APPLY: usize = 1001;
const INSTALL: usize = 1002;
const PAUSE: usize = 1003;
const HIDE: usize = 1004;
const EXIT: usize = 1005;
const TRAY_SETTINGS: usize = 1006;
const TRAY_PILL: usize = 1007;
const BG: COLORREF = 0x211c20;
const SURFACE: COLORREF = 0x302a31;
const TEXT: COLORREF = 0xf6f1f5;
const MUTED: COLORREF = 0xd0bfc9;
const ACCENT: COLORREF = 0xcb91f5;

pub(super) struct Panel {
    pub hwnd: HWND,
    labels: Vec<HWND>,
    hotkey: HWND,
    language: HWND,
    priority: HWND,
    microphone: HWND,
    backend: HWND,
    ui: HWND,
    toggle: HWND,
    pill: HWND,
    start: HWND,
    commands: HWND,
    install: HWND,
    apply: HWND,
    pause: HWND,
    hide: HWND,
    exit: HWND,
    status: HWND,
    microphones: Vec<u32>,
    brush: HBRUSH,
    font: HFONT,
    title_font: HFONT,
    section_font: HFONT,
}

fn tr<'a>(ru: bool, en: &'a str, russian: &'a str) -> &'a str {
    if ru {
        russian
    } else {
        en
    }
}
unsafe fn set(h: HWND, text: &str) {
    SetWindowTextW(h, wide(text).as_ptr());
}
unsafe fn combo_select(h: HWND, n: usize) {
    SendMessageW(h, CB_SETCURSEL, n, 0);
}
unsafe fn combo_get(h: HWND, fallback: usize) -> usize {
    let n = SendMessageW(h, CB_GETCURSEL, 0, 0);
    if n < 0 {
        fallback
    } else {
        n as usize
    }
}
unsafe fn combo_items(h: HWND, values: &[&str]) {
    SendMessageW(h, CB_RESETCONTENT, 0, 0);
    for v in values {
        SendMessageW(h, CB_ADDSTRING, 0, wide(v).as_ptr() as LPARAM);
    }
}
unsafe fn check(h: HWND, yes: bool) {
    SendMessageW(h, BM_SETCHECK, usize::from(yes), 0);
}
unsafe fn checked(h: HWND) -> bool {
    SendMessageW(h, BM_GETCHECK, 0, 0) == 1
}

impl Panel {
    pub(super) unsafe fn create(
        instance: HINSTANCE,
        overlay: HWND,
        state: &mut State,
    ) -> Result<Self, String> {
        let class = wide("SmartGovorilkaPanel91488");
        let wc = WNDCLASSW {
            lpfnWndProc: Some(panel_proc),
            hInstance: instance,
            hIcon: state.icon,
            hCursor: LoadCursorW(0, IDC_ARROW),
            lpszClassName: class.as_ptr(),
            ..zeroed()
        };
        if RegisterClassW(&wc) == 0 {
            return Err("Cannot register SMART settings window".into());
        }
        let brush = CreateSolidBrush(BG);
        let font = make_font(17, 400);
        let title_font = make_font(29, 600);
        let section_font = make_font(18, 600);
        let hwnd = CreateWindowExW(
            WS_EX_APPWINDOW,
            class.as_ptr(),
            wide("SMART · 1.4.8.9 Rust").as_ptr(),
            WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            662,
            674,
            0,
            0,
            instance,
            null(),
        );
        if hwnd == 0 {
            DeleteObject(brush);
            DeleteObject(font);
            DeleteObject(title_font);
            DeleteObject(section_font);
            return Err("Cannot create SMART settings window".into());
        }
        // The pointer belongs to the boxed state held by desktop::run for the lifetime of both windows.
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as *mut State as isize);
        SetPropW(hwnd, wide("SMARTOverlay").as_ptr(), overlay);
        let mut p = Self {
            hwnd,
            labels: Vec::new(),
            hotkey: 0,
            language: 0,
            priority: 0,
            microphone: 0,
            backend: 0,
            ui: 0,
            toggle: 0,
            pill: 0,
            start: 0,
            commands: 0,
            install: 0,
            apply: 0,
            pause: 0,
            hide: 0,
            exit: 0,
            status: 0,
            microphones: vec![u32::MAX],
            brush,
            font,
            title_font,
            section_font,
        };
        // Native controls: screen-reader names, keyboard navigation and a compact dark surface.
        let label_positions = [
            (28, 16, 580, 40),
            (28, 57, 602, 22),
            (28, 91, 600, 26),
            (28, 125, 600, 23),
            (28, 185, 600, 23),
            (28, 245, 290, 23),
            (343, 245, 290, 23),
            (28, 306, 290, 23),
            (343, 306, 290, 23),
            (28, 370, 610, 26),
            (28, 458, 610, 34),
            (28, 539, 610, 22),
        ];
        for (i, (x, y, w, h)) in label_positions.into_iter().enumerate() {
            let f = if i == 0 {
                title_font
            } else if i == 2 || i == 9 {
                section_font
            } else {
                font
            };
            p.labels
                .push(child(hwnd, instance, "STATIC", "", 0, x, y, w, h, 0, f));
        }
        p.backend = combo(hwnd, instance, font, 28, 149, 600);
        p.microphone = combo(hwnd, instance, font, 28, 209, 600);
        p.language = combo(hwnd, instance, font, 28, 269, 290);
        p.priority = combo(hwnd, instance, font, 343, 269, 285);
        p.hotkey = combo(hwnd, instance, font, 28, 330, 290);
        p.ui = combo(hwnd, instance, font, 343, 330, 285);
        p.toggle = checkbox(hwnd, instance, font, 28, 399, 295);
        p.pill = checkbox(hwnd, instance, font, 343, 399, 286);
        p.start = checkbox(hwnd, instance, font, 28, 429, 295);
        p.commands = checkbox(hwnd, instance, font, 343, 429, 286);
        p.install = button(hwnd, instance, font, INSTALL, 28, 493, 206, 31);
        p.status = child(hwnd, instance, "STATIC", "", 0, 247, 493, 381, 40, 0, font);
        p.apply = button(hwnd, instance, section_font, APPLY, 28, 568, 146, 38);
        p.pause = button(hwnd, instance, font, PAUSE, 186, 568, 143, 38);
        p.hide = button(hwnd, instance, font, HIDE, 341, 568, 140, 38);
        p.exit = button(hwnd, instance, font, EXIT, 493, 568, 135, 38);
        if [
            p.backend,
            p.microphone,
            p.language,
            p.priority,
            p.hotkey,
            p.ui,
            p.toggle,
            p.pill,
            p.start,
            p.commands,
            p.install,
            p.status,
            p.apply,
            p.pause,
            p.hide,
            p.exit,
        ]
        .contains(&0)
        {
            p.close();
            return Err("Cannot create all SMART settings controls".into());
        }
        let mut names = Vec::new();
        names.push(
            tr(
                state.settings.russian_ui,
                "System default",
                "Системный по умолчанию",
            )
            .to_string(),
        );
        for i in 0..waveInGetNumDevs() {
            let mut caps: WAVEINCAPSW = zeroed();
            if waveInGetDevCapsW(i as usize, &mut caps, size_of::<WAVEINCAPSW>() as u32) == 0 {
                let name = caps.szPname;
                let end = name.iter().position(|v| *v == 0).unwrap_or(name.len());
                names.push(String::from_utf16_lossy(&name[..end]));
                p.microphones.push(i);
            }
        }
        // Preserve stale but explicitly saved device selection, so round trips are exact.
        // User can choose another input device in the same list if it was disconnected.
        if !p.microphones.contains(&state.settings.microphone) {
            p.microphones.push(state.settings.microphone);
            names.push(format!(
                "{} ({})",
                tr(
                    state.settings.russian_ui,
                    "Unavailable device",
                    "Устройство недоступно"
                ),
                state.settings.microphone
            ));
        }
        combo_items(
            p.microphone,
            &names.iter().map(String::as_str).collect::<Vec<_>>(),
        );
        p.relabel(&state.settings);
        combo_select(
            p.microphone,
            p.microphones
                .iter()
                .position(|v| *v == state.settings.microphone)
                .unwrap_or(0),
        );
        p.set_pause(state.paused, state.settings.russian_ui);
        let ready = state.ready();
        p.set_status(if ready {
            tr(
                state.settings.russian_ui,
                "Ready · model files found",
                "Готово · модели установлены",
            )
        } else {
            tr(
                state.settings.russian_ui,
                "Model files missing. Install the selected model.",
                "Модели отсутствуют. Установите выбранную модель.",
            )
        });
        Ok(p)
    }
    pub(super) fn read_settings(&self, old: &Settings) -> Settings {
        unsafe {
            let mut s = old.clone();
            s.hotkey = combo_get(self.hotkey, old.hotkey).min(4);
            s.language = combo_get(self.language, old.language).min(4);
            s.priority = combo_get(self.priority, old.priority).min(2);
            s.backend = combo_get(self.backend, old.backend).min(3);
            s.microphone = *self
                .microphones
                .get(combo_get(self.microphone, 0))
                .unwrap_or(&old.microphone);
            s.russian_ui = combo_get(self.ui, usize::from(old.russian_ui)) == 1;
            s.toggle = checked(self.toggle);
            s.always_pill = checked(self.pill);
            s.show_on_start = checked(self.start);
            s.voice_commands = checked(self.commands);
            s
        }
    }
    pub(super) fn relabel(&self, s: &Settings) {
        let ru = s.russian_ui;
        let english = [
            "SMART  /  ymnaya govorilka",
            "1.4.8.9 RUST  •  Local speech recognition  •  No cloud",
            "01   RECOGNITION",
            "Speech engine",
            "Microphone",
            "Speech language",
            "Priority language (layout fallback)",
            "Activation key",
            "Interface language",
            "02   DICTATION & CONTROL",
            "Voice commands: say “command open calculator” or “command minimize window”.",
            "03   SAVE SETTINGS TO APPLY CHANGES",
        ];
        let russian = [
            "SMART  /  умная говорилка",
            "1.4.8.9 RUST  •  Локальное распознавание  •  Без облака",
            "01   РАСПОЗНАВАНИЕ",
            "Движок распознавания",
            "Микрофон",
            "Язык речи",
            "Приоритетный язык (если раскладка неизвестна)",
            "Клавиша активации",
            "Язык интерфейса",
            "02   ДИКТОВКА И УПРАВЛЕНИЕ",
            "Команды: «команда открой калькулятор» или «команда сверни окно».",
            "03   СОХРАНИТЕ НАСТРОЙКИ ДЛЯ ПРИМЕНЕНИЯ",
        ];
        unsafe {
            for (i, h) in self.labels.iter().enumerate() {
                set(*h, if ru { russian[i] } else { english[i] });
            }
            combo_items(
                self.backend,
                &[
                    "Telegram TinyASR  /  CPU",
                    "Whisper Turbo  /  Auto GPU / CPU",
                    "Whisper Turbo  /  Vulkan GPU",
                    "Whisper Turbo  /  CPU",
                ],
            );
            combo_select(self.backend, s.backend.min(3));
            combo_items(
                self.language,
                &[
                    tr(ru, "Keyboard layout", "Раскладка клавиатуры"),
                    "English",
                    "Русский",
                    "Українська",
                    tr(
                        ru,
                        "Automatic (model detection)",
                        "Автоматически (по модели)",
                    ),
                ],
            );
            combo_select(self.language, s.language.min(4));
            combo_items(self.priority, &["English", "Русский", "Українська"]);
            combo_select(self.priority, s.priority.min(2));
            combo_items(self.hotkey, &["Right Ctrl", "Right Alt", "F8", "F9", "F10"]);
            combo_select(self.hotkey, s.hotkey.min(4));
            combo_items(self.ui, &["English", "Русский"]);
            combo_select(self.ui, usize::from(s.russian_ui));
            for (h, en, rr, v) in [
                (
                    self.toggle,
                    "Toggle recording (press twice)",
                    "Запись по двум нажатиям",
                    s.toggle,
                ),
                (
                    self.pill,
                    "Keep floating pill visible",
                    "Всегда показывать индикатор",
                    s.always_pill,
                ),
                (
                    self.start,
                    "Open settings on launch",
                    "Настройки при запуске",
                    s.show_on_start,
                ),
                (
                    self.commands,
                    "Enable voice commands (opt-in)",
                    "Разрешить голосовые команды",
                    s.voice_commands,
                ),
            ] {
                set(h, tr(ru, en, rr));
                check(h, v);
            }
            set(self.apply, tr(ru, "Apply settings", "Применить"));
            set(
                self.install,
                tr(ru, "Install selected model", "Установить модель"),
            );
            set(self.hide, tr(ru, "Hide to tray", "Скрыть в трей"));
            set(self.exit, tr(ru, "Exit SMART", "Выход"));
            InvalidateRect(self.hwnd, null(), 1);
        }
    }
    pub(super) fn set_status(&self, s: &str) {
        unsafe { set(self.status, s) }
    }
    pub(super) fn set_install_enabled(&self, v: bool) {
        unsafe {
            EnableWindow(self.install, i32::from(v));
        }
    }
    pub(super) fn set_pause(&self, paused: bool, ru: bool) {
        unsafe {
            set(
                self.pause,
                if paused {
                    tr(ru, "Resume dictation", "Возобновить")
                } else {
                    tr(ru, "Pause dictation", "Пауза")
                },
            );
        }
    }
    pub(super) fn show(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_RESTORE);
            SetForegroundWindow(self.hwnd);
        }
    }
    pub(super) fn close(&self) {
        unsafe {
            if IsWindow(self.hwnd) != 0 {
                SetWindowLongPtrW(self.hwnd, GWLP_USERDATA, 0);
                DestroyWindow(self.hwnd);
            }
        }
    }
}
impl Drop for Panel {
    fn drop(&mut self) {
        unsafe {
            DeleteObject(self.font);
            DeleteObject(self.title_font);
            DeleteObject(self.section_font);
            DeleteObject(self.brush);
        }
    }
}

unsafe fn make_font(height: i32, weight: i32) -> HFONT {
    CreateFontW(
        -height,
        0,
        0,
        0,
        weight,
        0,
        0,
        0,
        DEFAULT_CHARSET as u32,
        OUT_DEFAULT_PRECIS as u32,
        CLIP_DEFAULT_PRECIS as u32,
        CLEARTYPE_QUALITY as u32,
        DEFAULT_PITCH as u32,
        wide("Segoe UI").as_ptr(),
    )
}
#[allow(clippy::too_many_arguments)]
unsafe fn child(
    parent: HWND,
    instance: HINSTANCE,
    class: &str,
    title: &str,
    style: u32,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    id: usize,
    font: HFONT,
) -> HWND {
    let hwnd = CreateWindowExW(
        0,
        wide(class).as_ptr(),
        wide(title).as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        x,
        y,
        w,
        h,
        parent,
        id as HMENU,
        instance,
        null(),
    );
    if hwnd != 0 {
        SendMessageW(hwnd, WM_SETFONT, font as usize, 1);
    }
    hwnd
}
unsafe fn combo(parent: HWND, instance: HINSTANCE, font: HFONT, x: i32, y: i32, w: i32) -> HWND {
    child(
        parent,
        instance,
        "COMBOBOX",
        "",
        WS_TABSTOP | WS_VSCROLL | CBS_DROPDOWNLIST as u32,
        x,
        y,
        w,
        230,
        0,
        font,
    )
}
unsafe fn checkbox(parent: HWND, instance: HINSTANCE, font: HFONT, x: i32, y: i32, w: i32) -> HWND {
    child(
        parent,
        instance,
        "BUTTON",
        "",
        WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        x,
        y,
        w,
        27,
        0,
        font,
    )
}
unsafe fn button(
    parent: HWND,
    instance: HINSTANCE,
    font: HFONT,
    id: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
) -> HWND {
    child(
        parent,
        instance,
        "BUTTON",
        "",
        WS_TABSTOP
            | if id == APPLY {
                BS_DEFPUSHBUTTON as u32
            } else {
                BS_PUSHBUTTON as u32
            },
        x,
        y,
        w,
        h,
        id,
        font,
    )
}

unsafe extern "system" fn panel_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
    let overlay = GetPropW(hwnd, wide("SMARTOverlay").as_ptr());
    match msg {
        WM_ERASEBKGND => {
            let mut r: RECT = zeroed();
            GetClientRect(hwnd, &mut r);
            let bg = CreateSolidBrush(BG);
            FillRect(wp as HDC, &r, bg);
            DeleteObject(bg);
            1
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            let b = CreateSolidBrush(ACCENT);
            FillRect(
                dc,
                &RECT {
                    left: 0,
                    top: 0,
                    right: 650,
                    bottom: 3,
                },
                b,
            );
            DeleteObject(b);
            let b = CreateSolidBrush(SURFACE);
            for y in [86, 365, 535] {
                FillRect(
                    dc,
                    &RECT {
                        left: 28,
                        top: y,
                        right: 628,
                        bottom: y + 1,
                    },
                    b,
                );
            }
            DeleteObject(b);
            EndPaint(hwnd, &ps);
            0
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN if !ptr.is_null() => {
            if let Some(p) = (*ptr).panel.as_ref() {
                let h = lp as HWND;
                SetBkColor(wp as HDC, BG);
                SetBkMode(wp as HDC, TRANSPARENT as i32);
                let c = if h == p.labels[0] || h == p.labels[2] || h == p.labels[9] {
                    ACCENT
                } else if h == p.labels[1] || h == p.labels[10] || h == p.labels[11] {
                    MUTED
                } else {
                    TEXT
                };
                SetTextColor(wp as HDC, c);
                return p.brush as LRESULT;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_COMMAND if !ptr.is_null() => {
            let id = wp & 0xffff;
            match id {
                APPLY => (*ptr).apply_settings(overlay),
                INSTALL => {
                    (*ptr).apply_settings(overlay);
                    (*ptr).install_models(overlay);
                }
                PAUSE => (*ptr).pause(overlay),
                HIDE => {
                    if (*ptr).tray {
                        ShowWindow(hwnd, SW_HIDE);
                    } else {
                        MessageBoxW(
                            hwnd,
                            wide("Tray is unavailable. Use Exit to stop SMART.").as_ptr(),
                            wide("SMART").as_ptr(),
                            MB_OK | MB_ICONINFORMATION,
                        );
                    }
                }
                EXIT => {
                    PostMessageW(overlay, WM_CLOSE, 0, 0);
                }
                _ => return DefWindowProcW(hwnd, msg, wp, lp),
            };
            0
        }
        WM_CLOSE if !ptr.is_null() => {
            if (*ptr).tray {
                ShowWindow(hwnd, SW_HIDE);
            } else {
                PostMessageW(overlay, WM_CLOSE, 0, 0);
            }
            0
        }
        WM_DESTROY => {
            RemovePropW(hwnd, wide("SMARTOverlay").as_ptr());
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}

pub(super) fn tray_icon(hwnd: HWND, icon: HICON, add: bool) -> bool {
    unsafe {
        let mut d: NOTIFYICONDATAW = zeroed();
        d.cbSize = size_of::<NOTIFYICONDATAW>() as u32;
        d.hWnd = hwnd;
        d.uID = 1;
        d.uFlags = NIF_MESSAGE | NIF_ICON | NIF_TIP;
        d.uCallbackMessage = TRAY_MSG;
        d.hIcon = icon;
        for (a, b) in d.szTip.iter_mut().zip(wide("SMART · local voice typing")) {
            *a = b;
        }
        Shell_NotifyIconW(if add { NIM_ADD } else { NIM_DELETE }, &d) != 0
    }
}
pub(super) fn tray_menu(hwnd: HWND, state: &mut State) {
    unsafe {
        let h = CreatePopupMenu();
        if h == 0 {
            return;
        }
        let ru = state.settings.russian_ui;
        for (id, en, rr) in [
            (TRAY_SETTINGS, "SMART settings", "Настройки SMART"),
            (
                PAUSE,
                if state.paused {
                    "Resume dictation"
                } else {
                    "Pause dictation"
                },
                if state.paused {
                    "Возобновить диктовку"
                } else {
                    "Приостановить диктовку"
                },
            ),
            (
                TRAY_PILL,
                if state.settings.always_pill {
                    "Hide indicator"
                } else {
                    "Show indicator"
                },
                if state.settings.always_pill {
                    "Скрыть индикатор"
                } else {
                    "Показывать индикатор"
                },
            ),
            (EXIT, "Exit SMART", "Закрыть SMART"),
        ] {
            AppendMenuW(h, MF_STRING, id, wide(tr(ru, en, rr)).as_ptr());
        }
        let mut p: POINT = zeroed();
        GetCursorPos(&mut p);
        SetForegroundWindow(hwnd);
        let id = TrackPopupMenu(
            h,
            TPM_RETURNCMD | TPM_NONOTIFY | TPM_RIGHTBUTTON,
            p.x,
            p.y,
            0,
            hwnd,
            null(),
        ) as usize;
        DestroyMenu(h);
        PostMessageW(hwnd, WM_NULL, 0, 0);
        match id {
            TRAY_SETTINGS => state.show_panel(),
            PAUSE => state.pause(hwnd),
            TRAY_PILL => {
                state.settings.always_pill = !state.settings.always_pill;
                let _ = state.settings.save(&state.settings_path);
                if let Some(p) = state.panel.as_ref() {
                    p.relabel(&state.settings);
                }
                state.idle(hwnd);
            }
            EXIT => {
                PostMessageW(hwnd, WM_CLOSE, 0, 0);
            }
            _ => {}
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum VoiceCommand {
    Calculator,
    Notepad,
    Settings,
    Minimize,
    Maximize,
    Restore,
}
pub(super) fn voice_command(text: &str) -> Option<VoiceCommand> {
    let normalized = text
        .trim()
        .trim_end_matches(|c: char| matches!(c, '.' | ',' | '!' | '?' | ';' | ':' | '…'))
        .to_lowercase();
    let mut words = normalized.split_whitespace();
    let prefix = words.next()?.trim_end_matches(':');
    if prefix != "command" && prefix != "команда" {
        return None;
    }
    let phrase = words.collect::<Vec<_>>().join(" ");
    use VoiceCommand::*;
    match phrase.as_str() {
        "open calculator" | "launch calculator" | "открой калькулятор" | "запусти калькулятор" => {
            Some(Calculator)
        }
        "open notepad" | "launch notepad" | "открой блокнот" | "запусти блокнот" => {
            Some(Notepad)
        }
        "open settings" | "открой настройки" | "открой параметры" => {
            Some(Settings)
        }
        "minimize window" | "сверни окно" => Some(Minimize),
        "maximize window" | "разверни окно" => Some(Maximize),
        "restore window" | "восстанови окно" => Some(Restore),
        _ => None,
    }
}
pub(super) fn execute_command(cmd: VoiceCommand, target: HWND) -> Result<(), String> {
    use VoiceCommand::*;
    unsafe {
        if target == 0 || IsWindow(target) == 0 || GetForegroundWindow() != target {
            return Err("Focus changed; voice command not executed".into());
        }
        let show = match cmd {
            Minimize => Some(SW_MINIMIZE),
            Maximize => Some(SW_MAXIMIZE),
            Restore => Some(SW_RESTORE),
            _ => None,
        };
        if let Some(kind) = show {
            ShowWindow(target, kind);
            return Ok(());
        }
        let app = match cmd {
            Settings => "ms-settings:".to_string(),
            Calculator | Notepad => {
                let root = std::env::var_os("SystemRoot").ok_or("Windows directory unavailable")?;
                std::path::PathBuf::from(root)
                    .join("System32")
                    .join(if cmd == Calculator {
                        "calc.exe"
                    } else {
                        "notepad.exe"
                    })
                    .to_string_lossy()
                    .into_owned()
            }
            _ => unreachable!(),
        };
        let result = ShellExecuteW(
            0,
            wide("open").as_ptr(),
            wide(&app).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        );
        if result <= 32 {
            Err(format!("Cannot open application ({result})"))
        } else {
            Ok(())
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn explicit_and_bounded_commands() {
        assert_eq!(
            voice_command("Команда открой калькулятор!"),
            Some(VoiceCommand::Calculator)
        );
        assert_eq!(
            voice_command("Command: MINIMIZE window."),
            Some(VoiceCommand::Minimize)
        );
        assert_eq!(voice_command("open calculator"), None);
        assert_eq!(voice_command("command run powershell"), None);
        assert_eq!(voice_command("команда открой блокнот и удали файл"), None);
    }
}

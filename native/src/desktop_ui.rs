//! Native Phoenix settings matching the original SMART dark cards, plus scoped capture UI.
use super::{wide, Settings, State, TRAY_MSG};
use std::{
    cell::{Cell, RefCell},
    mem::{size_of, transmute, zeroed},
    ptr::null,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Media::Audio::*,
    UI::{Input::KeyboardAndMouse::*, Shell::*, WindowsAndMessaging::*},
};

const APPLY: usize = 1001;
const INSTALL: usize = 1002;
const PAUSE: usize = 1003;
const HIDE: usize = 1004;
const EXIT: usize = 1005;
const TRAY_SETTINGS: usize = 1006;
const TRAY_PILL: usize = 1007;
const CAPTURE: usize = 1008;
const REFRESH_MIC: usize = 1009;
const TEST_MIC: usize = 1010;
const UPDATES: usize = 1011;
const MODEL: usize = 1012;
const MORE: usize = 1013;
const UNINSTALL: usize = 1014;
const MENU_UI_LANGUAGE: usize = 1101;
const MENU_OPEN_SETTINGS: usize = 1102;
const MENU_VOICE_COMMAND: usize = 1103;
const MENU_PRIORITY: usize = 1110;
const PRESET_FIRST: usize = 1020;
const CAPTURE_TIMER: usize = 7701;
const BG: COLORREF = 0x161414;
const CARD: COLORREF = 0x232020;
const OUTLINE: COLORREF = 0x383434;
const INPUT: COLORREF = 0x1b1919;
const BTN: COLORREF = 0x2e2a2a;
const BTN_FOCUS: COLORREF = 0x4e4949;
const BTN_PRIMARY: COLORREF = 0x5d5656;
const BTN_ACTIVE: COLORREF = 0x1b1b99;
const TEXT: COLORREF = 0xf9f5f1;
const MUTED: COLORREF = 0xe1d5cb;
const SUBTLE: COLORREF = 0x9d9696;
const SECTION: COLORREF = 0xc9c4c4;
const LEVEL: COLORREF = 0x81b910;
const DRAW_BUTTON: u32 = 4;
const DRAW_COMBO: u32 = 3;
const DRAW_STATIC: u32 = 5;
const DRAW_SELECTED: u32 = 0x0001;
const DRAW_DISABLED: u32 = 0x0004;
const DRAW_FOCUS: u32 = 0x0010;
// Standard winuser structs, used to keep the native settings dependency-light.
#[repr(C)]
struct DrawItem {
    ctl_type: u32,
    ctl_id: u32,
    item_id: u32,
    item_action: u32,
    item_state: u32,
    hwnd_item: HWND,
    hdc: HDC,
    rc_item: RECT,
    item_data: usize,
}
#[repr(C)]
struct MeasureItem {
    ctl_type: u32,
    ctl_id: u32,
    item_id: u32,
    item_width: u32,
    item_height: u32,
    item_data: usize,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Chord {
    key: u16,
    mods: u8,
}
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum CaptureState {
    Idle,
    WaitRelease,
    Armed,
    AwaitRelease(Chord),
}
const DEFAULT_CHORD: Chord = Chord {
    key: VK_F8,
    mods: 0,
};
#[derive(Clone, Copy)]
enum LabelRole {
    Title,
    Version,
    Section,
    Card,
    CardSubtle,
}
struct Label {
    hwnd: HWND,
    en: &'static str,
    ru: &'static str,
    role: LabelRole,
}

pub(super) struct Panel {
    pub hwnd: HWND,
    labels: Vec<Label>,
    capture: HWND,
    capture_hint: HWND,
    presets: [HWND; 6],
    hotkey_selection: Cell<usize>,
    binding: Cell<Chord>,
    capture_state: Cell<CaptureState>,
    language: HWND,
    priority: HWND,
    microphone: HWND,
    model: HWND,
    device: HWND,
    ui: HWND,
    toggle: HWND,
    pill: HWND,
    start: HWND,
    commands: HWND,
    auto_enter: HWND,
    trailing_space: HWND,
    clipboard: HWND,
    beeps: HWND,
    autostart: HWND,
    check_updates: HWND,
    prompt: HWND,
    prompt_disabled: HWND,
    idle_unload: HWND,
    more: HWND,
    install: HWND,
    mic_refresh: HWND,
    mic_test: HWND,
    mic_level: HWND,
    mic_value: Cell<f32>,
    apply: HWND,
    pause: HWND,
    hide: HWND,
    exit: HWND,
    updates: HWND,
    status: HWND,
    microphones: RefCell<Vec<u32>>,
    russian: Cell<bool>,
    scale: f32,
    bg_brush: HBRUSH,
    card_brush: HBRUSH,
    input_brush: HBRUSH,
    font: HFONT,
    title_font: HFONT,
    section_font: HFONT,
    small_font: HFONT,
}
fn tr<'a>(ru: bool, en: &'a str, russian: &'a str) -> &'a str {
    if ru {
        russian
    } else {
        en
    }
}
unsafe fn set(h: HWND, text: &str) {
    if h != 0 {
        SetWindowTextW(h, wide(text).as_ptr());
    }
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
fn sc(n: i32, f: f32) -> i32 {
    (n as f32 * f).round() as i32
}
fn rect(x: i32, y: i32, w: i32, h: i32, s: f32) -> RECT {
    RECT {
        left: sc(x, s),
        top: sc(y, s),
        right: sc(x + w, s),
        bottom: sc(y + h, s),
    }
}
unsafe fn rounded(dc: HDC, r: RECT, color: COLORREF, border: COLORREF, corner: i32) {
    let brush = CreateSolidBrush(color);
    let pen = CreatePen(PS_SOLID, 1, border);
    let b0 = SelectObject(dc, brush);
    let p0 = SelectObject(dc, pen);
    RoundRect(dc, r.left, r.top, r.right, r.bottom, corner, corner);
    SelectObject(dc, b0);
    SelectObject(dc, p0);
    DeleteObject(brush);
    DeleteObject(pen);
}
unsafe fn text_in(dc: HDC, s: &str, mut r: RECT, font: HFONT, color: COLORREF, flags: u32) {
    let old = SelectObject(dc, font);
    SetBkMode(dc, TRANSPARENT as i32);
    SetTextColor(dc, color);
    let w = wide(s);
    DrawTextW(dc, w.as_ptr(), (w.len() - 1) as i32, &mut r, flags);
    SelectObject(dc, old);
}
// Capturing a chord is an explicit foreground-only action. We never hook the system keyboard.
fn supported_key(key: u16) -> bool {
    crate::config::valid_custom_key(key)
}
fn key_name(key: u16, ru: bool) -> String {
    match key {
        0x05 => "Mouse 4".into(),
        0x06 => "Mouse 5".into(),
        0x08 => "Backspace".into(),
        0x09 => "Tab".into(),
        0x0d => "Enter".into(),
        0x14 => "Caps Lock".into(),
        0x20 => tr(ru, "Space", "Пробел").into(),
        0x21 => "Page Up".into(),
        0x22 => "Page Down".into(),
        0x23 => "End".into(),
        0x24 => "Home".into(),
        0x25 => "Left".into(),
        0x26 => "Up".into(),
        0x27 => "Right".into(),
        0x28 => "Down".into(),
        0x2c => "Print Screen".into(),
        0x2d => "Insert".into(),
        0x2e => "Delete".into(),
        0x30..=0x39 | 0x41..=0x5a => (key as u8 as char).to_string(),
        0x60..=0x69 => format!("Num {}", key - 0x60),
        0x6a => "Num *".into(),
        0x6b => "Num +".into(),
        0x6d => "Num -".into(),
        0x6e => "Num .".into(),
        0x6f => "Num /".into(),
        0x70..=0x87 => format!("F{}", key - 0x70 + 1),
        _ => unsafe {
            let scan = MapVirtualKeyW(key as u32, MAPVK_VK_TO_VSC_EX);
            let lparam = ((scan & 255) << 16) | if scan & 0xff00 != 0 { 1 << 24 } else { 0 };
            let mut out = [0u16; 80];
            let n = GetKeyNameTextW(lparam as i32, out.as_mut_ptr(), out.len() as i32);
            if n > 0 {
                String::from_utf16_lossy(&out[..n as usize])
            } else {
                format!("VK 0x{key:02X}")
            }
        },
    }
}
fn chord_name(chord: Chord, ru: bool) -> String {
    let mut labels = Vec::new();
    for (bit, name) in [(1, "Ctrl"), (2, "Alt"), (4, "Shift"), (8, "Win")] {
        if chord.mods & bit != 0 {
            labels.push(name.to_string());
        }
    }
    labels.push(key_name(chord.key, ru));
    labels.join("+")
}
fn preset_name(n: usize, c: Chord, ru: bool) -> String {
    match n {
        0 => tr(ru, "Right Ctrl", "Правый Ctrl").into(),
        1 => tr(ru, "Right Alt", "Правый Alt").into(),
        2 => "F8".into(),
        3 => "F9".into(),
        4 => "F10".into(),
        _ => chord_name(c, ru),
    }
}
unsafe fn current_mods(physical: bool) -> u8 {
    let down = |k: u16| {
        if physical {
            GetAsyncKeyState(k as i32) < 0
        } else {
            GetKeyState(k as i32) < 0
        }
    };
    u8::from(down(VK_CONTROL))
        | (u8::from(down(VK_MENU)) << 1)
        | (u8::from(down(VK_SHIFT)) << 2)
        | (u8::from(down(VK_LWIN) || down(VK_RWIN)) << 3)
}
unsafe fn all_released() -> bool {
    // Only the high bit (currently held) is inspected; nothing is stored.
    !(1..=0xfe).any(|vk| GetAsyncKeyState(vk) < 0)
}
fn capture_transition(state: CaptureState, released: bool) -> CaptureState {
    match (state, released) {
        (CaptureState::WaitRelease, true) => CaptureState::Armed,
        (CaptureState::AwaitRelease(_), true) => CaptureState::Idle,
        _ => state,
    }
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
        let mut area: RECT = zeroed();
        SystemParametersInfoW(SPI_GETWORKAREA, 0, (&mut area as *mut RECT).cast(), 0);
        let avail_h = (area.bottom - area.top).max(500) as f32;
        let scale = ((avail_h - 58.0) / 946.0)
            .min((area.right - area.left) as f32 / 570.0)
            .clamp(0.48, 1.0);
        let bg_brush = CreateSolidBrush(BG);
        let card_brush = CreateSolidBrush(CARD);
        let input_brush = CreateSolidBrush(INPUT);
        let font = make_font(sc(12, scale), 400);
        let title_font = make_font(sc(20, scale), 700);
        let section_font = make_font(sc(12, scale), 700);
        let small_font = make_font(sc(11, scale), 400);
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let exstyle = WS_EX_APPWINDOW;
        let mut outer = rect(0, 0, 549, 946, scale);
        AdjustWindowRectEx(&mut outer, style, 0, exstyle);
        let w = outer.right - outer.left;
        let h = outer.bottom - outer.top;
        let hwnd = CreateWindowExW(
            exstyle,
            class.as_ptr(),
            wide("SMART ymnaya govorilka — Настройки").as_ptr(),
            style,
            (area.left + area.right - w) / 2,
            (area.top + area.bottom - h) / 2,
            w,
            h,
            0,
            0,
            instance,
            null(),
        );
        if hwnd == 0 {
            for o in [
                bg_brush,
                card_brush,
                input_brush,
                font,
                title_font,
                section_font,
                small_font,
            ] {
                DeleteObject(o);
            }
            return Err("Cannot create SMART settings window".into());
        }
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, state as *mut State as isize);
        SetPropW(hwnd, wide("SMARTOverlay").as_ptr(), overlay);
        let mut p = Self {
            hwnd,
            labels: Vec::new(),
            capture: 0,
            capture_hint: 0,
            presets: [0; 6],
            hotkey_selection: Cell::new(0),
            binding: Cell::new(DEFAULT_CHORD),
            capture_state: Cell::new(CaptureState::Idle),
            language: 0,
            priority: 0,
            microphone: 0,
            model: 0,
            device: 0,
            ui: 0,
            toggle: 0,
            pill: 0,
            start: 0,
            commands: 0,
            auto_enter: 0,
            trailing_space: 0,
            clipboard: 0,
            beeps: 0,
            autostart: 0,
            check_updates: 0,
            prompt: 0,
            prompt_disabled: 0,
            idle_unload: 0,
            more: 0,
            install: 0,
            mic_refresh: 0,
            mic_test: 0,
            mic_level: 0,
            mic_value: Cell::new(0.),
            apply: 0,
            pause: 0,
            hide: 0,
            exit: 0,
            updates: 0,
            status: 0,
            microphones: RefCell::new(vec![u32::MAX]),
            russian: Cell::new(state.settings.russian_ui),
            scale,
            bg_brush,
            card_brush,
            input_brush,
            font,
            title_font,
            section_font,
            small_font,
        };
        use LabelRole::*;
        // Original screenshot client-area layout (549 by 946 physical pixels at scale=1).
        // Preserve the four Qt cards, exact margins, row spacing, and rounded control geometry.
        for (en, ru, role, x, y, w, h) in [
            (
                "SMART ymnaya govorilka",
                "SMART ymnaya govorilka",
                Title,
                18,
                14,
                350,
                28,
            ),
            (
                "v1.4.9.0  •  Rust",
                "v1.4.9.0  •  Rust",
                Version,
                355,
                23,
                176,
                17,
            ),
            (
                "ACTIVATION & HOTKEY",
                "УПРАВЛЕНИЕ И ГОРЯЧАЯ КЛАВИША",
                Section,
                21,
                58,
                510,
                19,
            ),
            ("Hotkey:", "Горячая клавиша:", Card, 33, 104, 115, 21),
            ("Quick presets:", "Быстрый выбор:", Card, 33, 142, 115, 21),
            ("Hotkey mode:", "Режим клавиши:", Card, 33, 176, 115, 21),
            (
                "Floating pill:",
                "Плавающая кнопка:",
                Card,
                33,
                219,
                120,
                21,
            ),
            ("MICROPHONE", "МИКРОФОН", Section, 21, 274, 510, 19),
            ("Input device:", "Устройство ввода:", Card, 33, 320, 110, 21),
            ("Sound level:", "Уровень звука:", Card, 33, 363, 109, 21),
            (
                "SPEECH RECOGNITION (ASR)",
                "РАСПОЗНАВАНИЕ РЕЧИ (ASR)",
                Section,
                21,
                415,
                510,
                19,
            ),
            ("Speech model:", "Модель речи:", Card, 33, 461, 118, 21),
            (
                "Compute device:",
                "Устройство расчёта:",
                Card,
                33,
                504,
                123,
                21,
            ),
            ("Speech language:", "Язык речи:", Card, 33, 547, 118, 21),
            (
                "Prompt dictionary:",
                "Словарь-подсказка:",
                Card,
                33,
                590,
                123,
                21,
            ),
            ("Release VRAM:", "Освобождать VRAM:", Card, 33, 633, 123, 21),
            (
                "TEXT & SYSTEM",
                "ВСТАВКА ТЕКСТА И СИСТЕМА",
                Section,
                21,
                689,
                510,
                19,
            ),
        ] {
            p.label(instance, en, ru, role, x, y, w, h);
        }
        p.capture = button(hwnd, instance, font, CAPTURE, 152, 97, 190, 30, scale);
        p.capture_hint = child(
            hwnd, instance, "STATIC", "", 0, 350, 103, 166, 25, 0, small_font, scale,
        );
        // Original four visible presets; other existing F8/F10 choices remain independently configurable.
        let positions = [
            (152, 80),
            (239, 77),
            (0, 31),
            (322, 31),
            (0, 31),
            (359, 114),
        ];
        for (i, (x, w)) in positions.into_iter().enumerate() {
            p.presets[i] = button(
                hwnd,
                instance,
                small_font,
                PRESET_FIRST + i,
                x,
                136,
                w,
                23,
                scale,
            );
            if i == 2 || i == 4 {
                ShowWindow(p.presets[i], SW_HIDE);
            }
        }
        p.toggle = combo(hwnd, instance, font, 0, 152, 168, 364, scale);
        p.pill = combo(hwnd, instance, font, 0, 152, 211, 364, scale);
        p.microphone = combo(hwnd, instance, font, 0, 143, 313, 329, scale);
        p.mic_refresh = button(hwnd, instance, font, REFRESH_MIC, 482, 315, 34, 30, scale);
        p.mic_level = child(
            hwnd, instance, "STATIC", "", 0x0000000d, 143, 362, 264, 18, 0, font, scale,
        );
        p.mic_test = button(hwnd, instance, font, TEST_MIC, 416, 356, 100, 30, scale);
        p.model = combo(hwnd, instance, font, MODEL, 156, 454, 360, scale);
        p.device = combo(hwnd, instance, font, 0, 156, 497, 360, scale);
        p.language = combo(hwnd, instance, font, 0, 156, 540, 360, scale);
        // Whisper supports a bounded context prompt. TinyASR doesn't; it displays the
        // explanatory disabled face while retaining the user's dictionary behind it.
        p.prompt_disabled = child(
            hwnd, instance, "STATIC", "", 0x0000000d, 156, 583, 360, 34, 0, font, scale,
        );
        p.prompt = child(
            hwnd,
            instance,
            "EDIT",
            "",
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
            166,
            592,
            340,
            19,
            0,
            font,
            scale,
        );
        SendMessageW(p.prompt, 0x00c5, 1000, 0); // EM_LIMITTEXT
        EnableWindow(p.prompt_disabled, 0);
        ShowWindow(p.prompt, SW_HIDE);
        p.idle_unload = combo(hwnd, instance, font, 0, 156, 626, 360, scale);
        EnableWindow(p.prompt, 0);
        EnableWindow(p.idle_unload, 0);
        p.auto_enter = checkbox(hwnd, instance, font, 33, 723, 483, scale);
        p.trailing_space = checkbox(hwnd, instance, font, 33, 749, 483, scale);
        p.clipboard = checkbox(hwnd, instance, font, 33, 775, 483, scale);
        p.beeps = checkbox(hwnd, instance, font, 33, 801, 483, scale);
        p.autostart = checkbox(hwnd, instance, font, 33, 827, 483, scale);
        p.check_updates = checkbox(hwnd, instance, font, 33, 853, 483, scale);
        EnableWindow(p.clipboard, 0); // Unicode insertion never replaces the clipboard.
        EnableWindow(p.autostart, 0); // Kept visibly unavailable until implemented.
        EnableWindow(p.check_updates, 0);
        // Advanced options introduced by the Rust edition use a compact More menu.
        p.priority = combo(hwnd, instance, font, 0, 0, 0, 1, scale);
        p.ui = combo(hwnd, instance, font, 0, 0, 0, 1, scale);
        p.start = checkbox(hwnd, instance, font, 0, 0, 1, scale);
        p.commands = checkbox(hwnd, instance, font, 0, 0, 1, scale);
        p.install = button(hwnd, instance, font, INSTALL, 0, 0, 1, 1, scale);
        p.pause = button(hwnd, instance, font, PAUSE, 0, 0, 1, 1, scale);
        for h in [p.priority, p.ui, p.start, p.commands, p.install, p.pause] {
            ShowWindow(h, SW_HIDE);
        }
        p.status = child(
            hwnd, instance, "STATIC", "", 0, 18, 43, 512, 15, 0, small_font, scale,
        );
        p.exit = button(hwnd, instance, font, UNINSTALL, 18, 898, 153, 30, scale);
        p.updates = button(hwnd, instance, font, UPDATES, 181, 898, 96, 30, scale);
        p.more = button(hwnd, instance, small_font, MORE, 287, 898, 56, 30, scale);
        p.hide = button(hwnd, instance, font, HIDE, 353, 898, 68, 30, scale);
        p.apply = button(hwnd, instance, font, APPLY, 431, 896, 100, 34, scale);
        if p.labels.iter().any(|l| l.hwnd == 0)
            || [
                p.capture,
                p.capture_hint,
                p.toggle,
                p.pill,
                p.microphone,
                p.mic_refresh,
                p.mic_level,
                p.mic_test,
                p.model,
                p.device,
                p.language,
                p.priority,
                p.install,
                p.status,
                p.start,
                p.commands,
                p.auto_enter,
                p.trailing_space,
                p.clipboard,
                p.beeps,
                p.autostart,
                p.check_updates,
                p.prompt,
                p.prompt_disabled,
                p.idle_unload,
                p.more,
                p.ui,
                p.exit,
                p.pause,
                p.updates,
                p.hide,
                p.apply,
            ]
            .contains(&0)
            || p.presets.contains(&0)
        {
            p.close();
            return Err("Cannot create all SMART settings controls".into());
        }
        // Subclass only our own button. It receives keyboard messages only while explicitly focused.
        let old = GetWindowLongPtrW(p.capture, GWLP_WNDPROC);
        if old == 0 || SetPropW(p.capture, wide("SMARTCaptureWndProc").as_ptr(), old) == 0 {
            p.close();
            return Err("Cannot initialize hotkey capture".into());
        }
        if SetWindowLongPtrW(
            p.capture,
            GWLP_WNDPROC,
            capture_proc as *const () as usize as isize,
        ) == 0
        {
            p.close();
            return Err("Cannot initialize hotkey capture handler".into());
        }
        p.refresh_microphones(state.settings.microphone, state.settings.russian_ui);
        p.relabel(&state.settings);
        p.set_pause(state.paused, state.settings.russian_ui);
        p.status_ready(state.ready());
        Ok(p)
    }
    unsafe fn label(
        &mut self,
        instance: HINSTANCE,
        en: &'static str,
        ru: &'static str,
        role: LabelRole,
        x: i32,
        y: i32,
        w: i32,
        h: i32,
    ) {
        let font = match role {
            LabelRole::Title => self.title_font,
            LabelRole::Section => self.section_font,
            LabelRole::Version | LabelRole::CardSubtle => self.small_font,
            _ => self.font,
        };
        let hwnd = child(
            self.hwnd, instance, "STATIC", "", 0, x, y, w, h, 0, font, self.scale,
        );
        self.labels.push(Label { hwnd, en, ru, role });
    }
    fn status_ready(&self, ready: bool) {
        let ru = self.russian.get();
        self.set_status(if ready {
            tr(ru, "", "")
        } else {
            tr(
                ru,
                "Install the selected model to start.",
                "Установите выбранную модель, чтобы начать.",
            )
        });
    }
    fn refresh_microphones(&self, selected: u32, ru: bool) {
        let mut names = vec![tr(
            ru,
            "System default microphone",
            "Системный микрофон по умолчанию",
        )
        .to_string()];
        let mut ids = vec![u32::MAX];
        unsafe {
            for i in 0..waveInGetNumDevs() {
                let mut caps: WAVEINCAPSW = zeroed();
                if waveInGetDevCapsW(i as usize, &mut caps, size_of::<WAVEINCAPSW>() as u32) == 0 {
                    let n = caps.szPname;
                    let end = n.iter().position(|v| *v == 0).unwrap_or(n.len());
                    names.push(String::from_utf16_lossy(&n[..end]));
                    ids.push(i);
                }
            }
            if !ids.contains(&selected) {
                ids.push(selected);
                names.push(format!(
                    "{} ({})",
                    tr(ru, "Unavailable device", "Устройство недоступно"),
                    selected
                ));
            }
            combo_items(
                self.microphone,
                &names.iter().map(String::as_str).collect::<Vec<_>>(),
            );
            combo_select(
                self.microphone,
                ids.iter().position(|v| *v == selected).unwrap_or(0),
            );
        }
        *self.microphones.borrow_mut() = ids;
    }
    fn selected_microphone(&self, fallback: u32) -> u32 {
        unsafe {
            *self
                .microphones
                .borrow()
                .get(combo_get(self.microphone, 0))
                .unwrap_or(&fallback)
        }
    }
    pub(super) fn read_settings(&self, old: &Settings) -> Settings {
        unsafe {
            let mut s = old.clone();
            s.hotkey = self.hotkey_selection.get().min(5);
            let chord = self.binding.get();
            s.custom_key = chord.key;
            s.custom_mods = chord.mods;
            s.language = combo_get(self.language, old.language).min(4);
            s.priority = combo_get(self.priority, old.priority).min(2);
            s.backend = if combo_get(self.model, usize::from(old.backend != 0)) == 0 {
                0
            } else {
                1 + combo_get(self.device, 0).min(2)
            };
            s.microphone = self.selected_microphone(old.microphone);
            s.russian_ui = combo_get(self.ui, usize::from(old.russian_ui)) == 1;
            s.toggle = combo_get(self.toggle, usize::from(old.toggle)) == 1;
            s.always_pill = combo_get(self.pill, usize::from(old.always_pill)) == 1;
            s.show_on_start = checked(self.start);
            s.voice_commands = checked(self.commands);
            s.auto_enter = checked(self.auto_enter);
            s.trailing_space = checked(self.trailing_space);
            s.beeps = checked(self.beeps);
            s.prompt = window_text(self.prompt)
                .chars()
                .filter(|c| !c.is_control())
                .take(1000)
                .collect();
            // Autostart/update check are preserved but unavailable in this build.
            // Preserve unsupported options without implying they alter this backend.
            s
        }
    }
    pub(super) fn relabel(&self, s: &Settings) {
        self.cancel_capture();
        let ru = s.russian_ui;
        self.russian.set(ru);
        self.hotkey_selection.set(s.hotkey.min(5));
        self.binding.set(Chord {
            key: s.custom_key,
            mods: s.custom_mods & 15,
        });
        unsafe {
            for l in &self.labels {
                if matches!(l.role, LabelRole::Version) {
                    set(
                        l.hwnd,
                        &format!(
                            "v1.4.9.0  •  {}",
                            match s.backend {
                                0 => "TinyASR · CPU",
                                2 => "Whisper · Vulkan GPU",
                                3 => "Whisper · CPU",
                                _ => "Whisper · Auto",
                            }
                        ),
                    );
                } else {
                    set(l.hwnd, tr(ru, l.en, l.ru));
                }
            }
            for (i, h) in self.presets.iter().enumerate() {
                let name = if i == 5 {
                    tr(ru, "Ctrl+Shift+Space", "Ctrl+Shift+Пробел").to_string()
                } else {
                    preset_name(i, self.binding.get(), ru)
                };
                set(*h, &name);
            }
            combo_items(
                self.toggle,
                &[
                    tr(
                        ru,
                        "Hold — record while holding the hotkey",
                        "Удержание — пока держишь клавишу, идёт запись",
                    ),
                    tr(
                        ru,
                        "Toggle — press once to start, again to stop",
                        "Переключение — первое нажатие, второе (стоп)",
                    ),
                ],
            );
            combo_select(self.toggle, usize::from(s.toggle));
            combo_items(
                self.pill,
                &[
                    tr(ru, "Only while recording", "Только во время записи"),
                    tr(ru, "Always show on screen", "Всегда показывать на экране"),
                ],
            );
            combo_select(self.pill, usize::from(s.always_pill));
            combo_items(
                self.model,
                &[
                    tr(
                        ru,
                        "Telegram TinyASR — compact CPU model",
                        "Telegram TinyASR — компактная модель CPU",
                    ),
                    tr(
                        ru,
                        "Whisper Turbo Q5 — higher accuracy",
                        "Whisper Turbo Q5 — высокая точность",
                    ),
                ],
            );
            combo_select(self.model, usize::from(s.backend != 0));
            combo_items(
                self.device,
                &[
                    tr(ru, "Auto GPU / CPU", "Авто (GPU / CPU)"),
                    "GPU Vulkan (AMD / Intel / NVIDIA)",
                    tr(ru, "CPU only", "Только CPU"),
                ],
            );
            combo_select(
                self.device,
                if s.backend == 0 {
                    2
                } else {
                    (s.backend - 1).min(2)
                },
            );
            EnableWindow(self.device, i32::from(s.backend != 0));
            combo_items(
                self.language,
                &[
                    tr(
                        ru,
                        "Keyboard layout (RU / EN)",
                        "По раскладке клавиатуры (RU / EN)",
                    ),
                    "English",
                    "Русский",
                    "Українська",
                    tr(
                        ru,
                        "Automatic model detection",
                        "Автоматическое определение",
                    ),
                ],
            );
            combo_select(self.language, s.language.min(4));
            combo_items(self.priority, &["English", "Русский", "Українська"]);
            combo_select(self.priority, s.priority.min(2));
            combo_items(self.ui, &["English", "Русский"]);
            combo_select(self.ui, usize::from(ru));
            set(
                self.start,
                tr(ru, "Open settings on launch", "Настройки при запуске SMART"),
            );
            check(self.start, s.show_on_start);
            set(
                self.commands,
                tr(
                    ru,
                    "Enable voice commands (opt-in)",
                    "Разрешить голосовые команды",
                ),
            );
            check(self.commands, s.voice_commands);
            set(self.prompt, &s.prompt);
            set(
                self.prompt_disabled,
                tr(ru, "Unavailable in TinyASR", "Не поддерживается TinyASR"),
            );
            // EM_SETCUEBANNER: only visual hint, never a stored prompt.
            SendMessageW(
                self.prompt,
                0x1501,
                0,
                wide(tr(
                    ru,
                    "Optional: names, terms, nicknames",
                    "Необязательно: имена, термины, ники (через запятую)",
                ))
                .as_ptr() as LPARAM,
            );
            self.update_prompt_visibility(s.backend != 0);
            combo_items(
                self.idle_unload,
                &[tr(
                    ru,
                    "Immediately after recognition",
                    "Сразу после распознавания",
                )],
            );
            combo_select(self.idle_unload, 0);
            for (h, en, rr, on) in [
                (
                    self.auto_enter,
                    "Automatically press Enter after inserting text",
                    "Автоматически нажимать Enter после вставки текста",
                    s.auto_enter,
                ),
                (
                    self.trailing_space,
                    "Add a space after the inserted text",
                    "Добавлять пробел в конце вставленного текста",
                    s.trailing_space,
                ),
                (
                    self.clipboard,
                    "Preserve the clipboard during insertion",
                    "Сохранять буфер обмена при вставке (всегда)",
                    true,
                ),
                (
                    self.beeps,
                    "Play sounds on recording start/stop",
                    "Звуковые сигналы старта и остановки записи",
                    s.beeps,
                ),
                (
                    self.autostart,
                    "Start SMART with Windows (not available yet)",
                    "Автозапуск SMART вместе с Windows (пока недоступен)",
                    s.autostart,
                ),
                (
                    self.check_updates,
                    "Check updates on launch (not available yet)",
                    "Проверять обновления при запуске (пока недоступно)",
                    s.check_updates,
                ),
            ] {
                set(h, tr(ru, en, rr));
                check(h, on);
                InvalidateRect(h, null(), 0);
            }
            for (h, en, russian) in [
                (self.apply, "Save", "Сохранить"),
                (self.install, "Install model", "Установить модель"),
                (self.mic_refresh, "R", "R"),
                (self.mic_test, "Test", "Проверить"),
                (self.hide, "Cancel", "Отмена"),
                (self.exit, "Uninstall application…", "Удалить приложение..."),
                (self.more, "More…", "Ещё…"),
                (self.updates, "Updates", "Обновления"),
            ] {
                set(h, tr(ru, en, russian));
            }
            InvalidateRect(self.hwnd, null(), 1);
        }
        self.refresh_microphones(s.microphone, ru);
        self.refresh_binding_text();
    }
    fn refresh_binding_text(&self) {
        let ru = self.russian.get();
        unsafe {
            set(
                self.capture,
                &preset_name(self.hotkey_selection.get(), self.binding.get(), ru),
            );
            set(self.capture_hint, "");
            InvalidateRect(self.capture, null(), 1);
            for h in self.presets {
                InvalidateRect(h, null(), 1);
            }
        }
    }
    fn set_preset(&self, n: usize) {
        self.cancel_capture();
        self.hotkey_selection.set(n);
        if n == 5 {
            self.binding.set(Chord {
                key: VK_SPACE,
                mods: 5,
            });
        }
        self.refresh_binding_text();
    }
    fn select_model(&self) {
        unsafe {
            let whisper = combo_get(self.model, 0) != 0;
            combo_select(self.device, if whisper { 0 } else { 2 });
            EnableWindow(self.device, i32::from(whisper));
            self.update_prompt_visibility(whisper);
        }
    }
    fn update_prompt_visibility(&self, whisper: bool) {
        unsafe {
            EnableWindow(self.prompt, i32::from(whisper));
            ShowWindow(
                self.prompt_disabled,
                if whisper { SW_HIDE } else { SW_SHOWNOACTIVATE },
            );
            ShowWindow(
                self.prompt,
                if whisper { SW_SHOWNOACTIVATE } else { SW_HIDE },
            );
            InvalidateRect(self.hwnd, null(), 0);
            InvalidateRect(self.prompt, null(), 0);
        }
    }
    pub(super) fn selftest_prompt_switches(&self, old: &Settings) -> Result<(), String> {
        unsafe {
            let probe = "LMU, MOZA, GT3=1";
            combo_select(self.model, 1);
            self.select_model();
            set(self.prompt, probe);
            if self.read_settings(old).prompt != probe || IsWindowEnabled(self.prompt) == 0 {
                return Err("Whisper dictionary control failed".into());
            }
            combo_select(self.model, 0);
            self.select_model();
            if self.read_settings(old).prompt != probe || IsWindowEnabled(self.prompt) != 0 {
                return Err("TinyASR switch lost dictionary".into());
            }
            combo_select(self.model, 1);
            self.select_model();
            if self.read_settings(old).prompt != probe || IsWindowEnabled(self.prompt) == 0 {
                return Err("Whisper switch lost dictionary".into());
            }
            self.relabel(old);
            if self.read_settings(old) != *old {
                return Err("Dictionary settings restore failed".into());
            }
        }
        Ok(())
    }
    fn capture_active(&self) -> bool {
        self.capture_state.get() != CaptureState::Idle
    }
    fn active_foreground(&self) -> bool {
        unsafe { GetForegroundWindow() == self.hwnd && GetFocus() == self.capture }
    }
    fn begin_capture(&self) {
        if self.capture_active() {
            self.cancel_capture();
            return;
        }
        unsafe {
            if GetForegroundWindow() != self.hwnd {
                return;
            }
            SetFocus(self.capture);
        }
        if !self.active_foreground() {
            return;
        }
        self.capture_state.set(CaptureState::WaitRelease);
        let ru = self.russian.get();
        unsafe {
            set(
                self.capture,
                tr(ru, "Release all keys…", "Отпустите все клавиши…"),
            );
            set(self.capture_hint, "Esc — отмена / Cancel");
            InvalidateRect(self.capture, null(), 1);
            if SetTimer(self.capture, CAPTURE_TIMER, 25, None) == 0 {
                self.cancel_capture();
            }
        }
    }
    fn cancel_capture(&self) {
        if self.capture_state.replace(CaptureState::Idle) != CaptureState::Idle {
            unsafe {
                KillTimer(self.capture, CAPTURE_TIMER);
            }
            self.refresh_binding_text();
        }
    }
    fn capture_chord(&self, key: u16, mods: u8) {
        if !self.active_foreground()
            || self.capture_state.get() != CaptureState::Armed
            || !supported_key(key)
        {
            return;
        }
        let c = Chord {
            key,
            mods: mods & 15,
        };
        self.capture_state.set(CaptureState::AwaitRelease(c));
        unsafe {
            set(self.capture, &chord_name(c, self.russian.get()));
            set(
                self.capture_hint,
                tr(
                    self.russian.get(),
                    "Release to confirm",
                    "Отпусти для записи",
                ),
            );
            InvalidateRect(self.capture, null(), 1);
        }
    }
    fn capture_tick(&self) {
        if !self.active_foreground() {
            self.cancel_capture();
            return;
        }
        let current = self.capture_state.get();
        let released = unsafe { all_released() };
        if !self.active_foreground() {
            self.cancel_capture();
            return;
        }
        let next = capture_transition(current, released);
        match (current, next) {
            (CaptureState::WaitRelease, CaptureState::Armed) => {
                self.capture_state.set(next);
                unsafe {
                    set(
                        self.capture,
                        tr(self.russian.get(), "Press key / chord…", "Нажмите клавишу…"),
                    );
                    InvalidateRect(self.capture, null(), 1);
                }
            }
            (CaptureState::AwaitRelease(c), CaptureState::Idle) => {
                self.binding.set(c);
                self.hotkey_selection.set(5);
                self.capture_state.set(CaptureState::Idle);
                unsafe {
                    KillTimer(self.capture, CAPTURE_TIMER);
                }
                self.refresh_binding_text();
            }
            _ => {}
        }
        // Side mouse buttons are captured only while the pointer is over the active settings panel.
        if self.capture_state.get() == CaptureState::Armed {
            unsafe {
                let mut pt: POINT = zeroed();
                GetCursorPos(&mut pt);
                let w = WindowFromPoint(pt);
                if (w == self.hwnd || IsChild(self.hwnd, w) != 0) && self.active_foreground() {
                    for k in [VK_XBUTTON1, VK_XBUTTON2] {
                        if GetAsyncKeyState(k as i32) < 0 {
                            self.capture_chord(k, current_mods(true));
                            break;
                        }
                    }
                }
            }
        }
    }
    /// Called by the desktop only during the explicit microphone test. No sample storage.
    pub(super) fn set_mic_level(&self, v: f32) {
        self.mic_value
            .set(if v.is_finite() { v.clamp(0., 1.) } else { 0. });
        unsafe {
            InvalidateRect(self.mic_level, null(), 1);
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
                    tr(ru, "Resume", "Продолжить")
                } else {
                    tr(ru, "Pause", "Пауза")
                },
            );
        }
    }
    /// Test-only capture of an actual settings HWND, without showing or activating it.
    pub(super) fn capture_preview(&self, path: &std::path::Path) -> Result<(), String> {
        unsafe {
            let mut r: RECT = zeroed();
            GetClientRect(self.hwnd, &mut r);
            let width = r.right;
            let height = r.bottom;
            if width < 1 || height < 1 {
                return Err("Invalid preview size".into());
            }
            let screen = GetDC(0);
            let dc = CreateCompatibleDC(screen);
            let mut bi: BITMAPINFO = zeroed();
            bi.bmiHeader.biSize = size_of::<BITMAPINFOHEADER>() as u32;
            bi.bmiHeader.biWidth = width;
            bi.bmiHeader.biHeight = -height;
            bi.bmiHeader.biPlanes = 1;
            bi.bmiHeader.biBitCount = 32;
            bi.bmiHeader.biCompression = BI_RGB;
            let mut bits = std::ptr::null_mut();
            let bmp = CreateDIBSection(dc, &bi, DIB_RGB_COLORS, &mut bits, 0, 0);
            if bmp == 0 || bits.is_null() {
                DeleteDC(dc);
                ReleaseDC(0, screen);
                return Err("Cannot allocate screenshot".into());
            }
            let old = SelectObject(dc, bmp);
            paint_background(self.hwnd, dc, Some(self));
            // Hidden windows cannot reliably be composited by PrintWindow. Ask each actual child
            // HWND to render using its production draw routine, using its measured rectangle,
            // selected value, native font, enabled state, and current text.
            let mut child = GetWindow(self.hwnd, GW_CHILD);
            while child != 0 {
                let style = GetWindowLongW(child, GWL_STYLE) as u32;
                if style & WS_VISIBLE != 0 {
                    let mut cr: RECT = zeroed();
                    GetWindowRect(child, &mut cr);
                    let mut pt = POINT {
                        x: cr.left,
                        y: cr.top,
                    };
                    ScreenToClient(self.hwnd, &mut pt);
                    let client = RECT {
                        left: 0,
                        top: 0,
                        right: cr.right - cr.left,
                        bottom: cr.bottom - cr.top,
                    };
                    if client.right > 0 && client.bottom > 0 {
                        let saved = SaveDC(dc);
                        SetViewportOrgEx(dc, pt.x, pt.y, std::ptr::null_mut());
                        IntersectClipRect(dc, 0, 0, client.right, client.bottom);
                        let mut cls = [0u16; 30];
                        let len = GetClassNameW(child, cls.as_mut_ptr(), 30);
                        let cls = String::from_utf16_lossy(&cls[..len.max(0) as usize]);
                        let font = SendMessageW(child, WM_GETFONT, 0, 0) as HFONT;
                        let id = GetDlgCtrlID(child) as u32;
                        let item = DrawItem {
                            ctl_type: if cls == "Button" {
                                DRAW_BUTTON
                            } else {
                                DRAW_STATIC
                            },
                            ctl_id: id,
                            item_id: 0,
                            item_action: 1,
                            item_state: if IsWindowEnabled(child) == 0 {
                                DRAW_DISABLED
                            } else {
                                0
                            },
                            hwnd_item: child,
                            hdc: dc,
                            rc_item: client,
                            item_data: 0,
                        };
                        if cls == "ComboBox" {
                            combo_face(child, dc);
                        } else if cls == "Button" {
                            if style & 0xf == BS_AUTOCHECKBOX as u32 {
                                checkbox_face(child, dc);
                            } else {
                                draw_control(&item, Some(self));
                            }
                        } else if child == self.prompt {
                            let b = CreateSolidBrush(INPUT);
                            FillRect(dc, &client, b);
                            DeleteObject(b);
                            let val = window_text(child);
                            text_in(
                                dc,
                                &val,
                                client,
                                font,
                                TEXT,
                                DT_LEFT
                                    | DT_VCENTER
                                    | DT_SINGLELINE
                                    | DT_END_ELLIPSIS
                                    | DT_NOPREFIX,
                            );
                        } else if child == self.mic_level || child == self.prompt_disabled {
                            draw_control(&item, Some(self));
                        } else {
                            let role = self.labels.iter().find(|l| l.hwnd == child).map(|l| l.role);
                            let color = match role {
                                Some(LabelRole::Title) => 0xfcfaf8,
                                Some(LabelRole::Version) | Some(LabelRole::CardSubtle) => SUBTLE,
                                Some(LabelRole::Section) => SECTION,
                                _ => MUTED,
                            };
                            // Static native labels align their text at the top, like Qt's compact rows.
                            let _ = text_in(
                                dc,
                                &window_text(child),
                                client,
                                font,
                                color,
                                DT_LEFT | DT_SINGLELINE | DT_NOPREFIX | DT_END_ELLIPSIS,
                            );
                        }
                        RestoreDC(dc, saved);
                    }
                }
                child = GetWindow(child, GW_HWNDNEXT);
            }
            GdiFlush();
            let pixels =
                std::slice::from_raw_parts(bits.cast::<u8>(), width as usize * height as usize * 4);
            let mut data = Vec::with_capacity(54 + pixels.len());
            data.extend_from_slice(b"BM");
            data.extend_from_slice(&((54 + pixels.len()) as u32).to_le_bytes());
            data.extend_from_slice(&0u32.to_le_bytes());
            data.extend_from_slice(&54u32.to_le_bytes());
            data.extend_from_slice(&40u32.to_le_bytes());
            data.extend_from_slice(&width.to_le_bytes());
            data.extend_from_slice(&(-height).to_le_bytes());
            data.extend_from_slice(&1u16.to_le_bytes());
            data.extend_from_slice(&32u16.to_le_bytes());
            data.extend_from_slice(&0u32.to_le_bytes());
            data.extend_from_slice(&(pixels.len() as u32).to_le_bytes());
            data.extend_from_slice(&[0u8; 16]);
            data.extend_from_slice(pixels);
            SelectObject(dc, old);
            DeleteObject(bmp);
            DeleteDC(dc);
            ReleaseDC(0, screen);
            std::fs::write(path, data).map_err(|e| e.to_string())
        }
    }
    pub(super) fn show(&self) {
        unsafe {
            ShowWindow(self.hwnd, SW_RESTORE);
            SetForegroundWindow(self.hwnd);
        }
    }
    pub(super) fn close(&self) {
        self.cancel_capture();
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
            for o in [
                self.bg_brush,
                self.card_brush,
                self.input_brush,
                self.font,
                self.title_font,
                self.section_font,
                self.small_font,
            ] {
                DeleteObject(o);
            }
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
    scale: f32,
) -> HWND {
    let hwnd = CreateWindowExW(
        0,
        wide(class).as_ptr(),
        wide(title).as_ptr(),
        WS_CHILD | WS_VISIBLE | style,
        sc(x, scale),
        sc(y, scale),
        sc(w, scale),
        sc(h, scale),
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
unsafe fn combo(
    parent: HWND,
    instance: HINSTANCE,
    font: HFONT,
    id: usize,
    x: i32,
    y: i32,
    w: i32,
    scale: f32,
) -> HWND {
    let h = child(
        parent,
        instance,
        "COMBOBOX",
        "",
        WS_TABSTOP
            | WS_VSCROLL
            | CBS_DROPDOWNLIST as u32
            | CBS_OWNERDRAWFIXED as u32
            | CBS_HASSTRINGS as u32,
        x,
        y,
        w,
        194,
        id,
        font,
        scale,
    );
    if h != 0 {
        SendMessageW(h, CB_SETITEMHEIGHT, usize::MAX, sc(28, scale) as LPARAM);
        SendMessageW(h, CB_SETITEMHEIGHT, 0, sc(27, scale) as LPARAM);
        install_control_paint(h, combo_paint_proc);
    }
    h
}
unsafe fn checkbox(
    parent: HWND,
    instance: HINSTANCE,
    font: HFONT,
    x: i32,
    y: i32,
    w: i32,
    scale: f32,
) -> HWND {
    let h = child(
        parent,
        instance,
        "BUTTON",
        "",
        WS_TABSTOP | BS_AUTOCHECKBOX as u32,
        x,
        y,
        w,
        25,
        0,
        font,
        scale,
    );
    install_control_paint(h, checkbox_paint_proc);
    h
}
#[allow(clippy::too_many_arguments)]
unsafe fn button(
    parent: HWND,
    instance: HINSTANCE,
    font: HFONT,
    id: usize,
    x: i32,
    y: i32,
    w: i32,
    h: i32,
    scale: f32,
) -> HWND {
    child(
        parent,
        instance,
        "BUTTON",
        "",
        WS_TABSTOP | BS_OWNERDRAW as u32,
        x,
        y,
        w,
        h,
        id,
        font,
        scale,
    )
}
unsafe fn window_text(hwnd: HWND) -> String {
    let n = GetWindowTextLengthW(hwnd).max(0).min(4096);
    let mut v = vec![0u16; n as usize + 1];
    let read = GetWindowTextW(hwnd, v.as_mut_ptr(), v.len() as i32).max(0) as usize;
    String::from_utf16_lossy(&v[..read.min(v.len())])
}
// Preserve native keyboard/navigation/accessibility semantics but use the original Qt
// palette, dimensions and control chrome instead of the default white Win32 widgets.
unsafe fn install_control_paint(
    h: HWND,
    proc: unsafe extern "system" fn(HWND, u32, WPARAM, LPARAM) -> LRESULT,
) {
    if h == 0 {
        return;
    }
    let old = GetWindowLongPtrW(h, GWLP_WNDPROC);
    if old != 0 && SetPropW(h, wide("SMARTControlPaint").as_ptr(), old) != 0 {
        SetWindowLongPtrW(h, GWLP_WNDPROC, proc as usize as isize);
    }
}
unsafe fn call_control(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let old = GetPropW(h, wide("SMARTControlPaint").as_ptr());
    if msg == WM_NCDESTROY {
        RemovePropW(h, wide("SMARTControlPaint").as_ptr());
    }
    if old != 0 {
        CallWindowProcW(transmute::<isize, WNDPROC>(old), h, msg, wp, lp)
    } else {
        DefWindowProcW(h, msg, wp, lp)
    }
}
unsafe fn combo_face(h: HWND, dc: HDC) {
    let mut r: RECT = zeroed();
    GetClientRect(h, &mut r);
    let scale = (r.bottom as f32 / 32.0).clamp(0.42, 1.0);
    let back = CreateSolidBrush(CARD);
    FillRect(dc, &r, back);
    DeleteObject(back);
    let enabled = IsWindowEnabled(h) != 0;
    let border = if GetFocus() == h && enabled {
        0x7f7777
    } else {
        0x403b3b
    };
    rounded(dc, r, INPUT, border, sc(12, scale));
    let n = SendMessageW(h, CB_GETCURSEL, 0, 0);
    let mut content = String::new();
    if n >= 0 {
        let len = SendMessageW(h, CB_GETLBTEXTLEN, n as usize, 0);
        if (0..4096).contains(&len) {
            let mut v = vec![0u16; len as usize + 1];
            let got = SendMessageW(h, CB_GETLBTEXT, n as usize, v.as_mut_ptr() as LPARAM);
            if got >= 0 {
                content = String::from_utf16_lossy(&v[..(got as usize).min(v.len())]);
            }
        }
    }
    let font = SendMessageW(h, WM_GETFONT, 0, 0) as HFONT;
    let right = r.right - sc(19, scale);
    let arr = RECT {
        left: right,
        top: 2,
        right: r.right - 2,
        bottom: r.bottom - 2,
    };
    let arr_brush = CreateSolidBrush(0x1a1818);
    FillRect(dc, &arr, arr_brush);
    DeleteObject(arr_brush);
    let cx = (arr.left + arr.right) / 2;
    let cy = r.bottom / 2;
    let triangle = [
        POINT {
            x: cx - sc(4, scale),
            y: cy - sc(2, scale),
        },
        POINT {
            x: cx + sc(4, scale),
            y: cy - sc(2, scale),
        },
        POINT {
            x: cx,
            y: cy + sc(3, scale),
        },
    ];
    let brush = CreateSolidBrush(SUBTLE);
    let pen = CreatePen(PS_SOLID, 1, SUBTLE);
    let ob = SelectObject(dc, brush);
    let op = SelectObject(dc, pen);
    Polygon(dc, triangle.as_ptr(), 3);
    SelectObject(dc, ob);
    SelectObject(dc, op);
    DeleteObject(brush);
    DeleteObject(pen);
    r.left += sc(10, scale);
    r.right = right - 2;
    text_in(
        dc,
        &content,
        r,
        font,
        if enabled { TEXT } else { SUBTLE },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
}
unsafe extern "system" fn combo_paint_proc(h: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut p: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(h, &mut p);
            combo_face(h, dc);
            EndPaint(h, &p);
            return 0;
        }
        WM_PRINTCLIENT => {
            combo_face(h, wp as HDC);
            return 0;
        }
        _ => {}
    }
    let result = call_control(h, msg, wp, lp);
    if matches!(
        msg,
        CB_SETCURSEL
            | WM_ENABLE
            | WM_SETFOCUS
            | WM_KILLFOCUS
            | WM_KEYUP
            | WM_LBUTTONUP
            | WM_MOUSEWHEEL
    ) {
        InvalidateRect(h, null(), 0);
    }
    result
}
unsafe fn checkbox_face(h: HWND, dc: HDC) {
    let mut r: RECT = zeroed();
    GetClientRect(h, &mut r);
    let scale = (r.bottom as f32 / 25.0).clamp(0.42, 1.0);
    let back = CreateSolidBrush(CARD);
    FillRect(dc, &r, back);
    DeleteObject(back);
    let on = checked(h);
    let size = sc(19, scale);
    let boxr = RECT {
        left: 0,
        top: (r.bottom - size) / 2,
        right: size,
        bottom: (r.bottom + size) / 2,
    };
    rounded(
        dc,
        boxr,
        if on { BTN_PRIMARY } else { INPUT },
        if on { SECTION } else { 0x695547 },
        sc(8, scale),
    );
    r.left = size + sc(8, scale);
    let font = SendMessageW(h, WM_GETFONT, 0, 0) as HFONT;
    text_in(
        dc,
        &window_text(h),
        r,
        font,
        if IsWindowEnabled(h) != 0 {
            0xf0e8e2
        } else {
            SUBTLE
        },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
    if GetFocus() == h {
        let mut f = r;
        InflateRect(&mut f, -1, -2);
        DrawFocusRect(dc, &f);
    }
}
unsafe extern "system" fn checkbox_paint_proc(
    h: HWND,
    msg: u32,
    wp: WPARAM,
    lp: LPARAM,
) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => {
            let mut p: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(h, &mut p);
            checkbox_face(h, dc);
            EndPaint(h, &p);
            return 0;
        }
        WM_PRINTCLIENT => {
            checkbox_face(h, wp as HDC);
            return 0;
        }
        _ => {}
    }
    let r = call_control(h, msg, wp, lp);
    if matches!(
        msg,
        BM_SETCHECK | WM_ENABLE | WM_SETTEXT | WM_SETFOCUS | WM_KILLFOCUS | WM_KEYUP | WM_LBUTTONUP
    ) {
        InvalidateRect(h, null(), 0);
    }
    r
}
unsafe fn paint_background(hwnd: HWND, dc: HDC, p: Option<&Panel>) {
    let mut r: RECT = zeroed();
    GetClientRect(hwnd, &mut r);
    let back = CreateSolidBrush(BG);
    FillRect(dc, &r, back);
    DeleteObject(back);
    let s = p.map(|p| p.scale).unwrap_or(1.0);
    for (x, y, w, h) in [
        (18, 84, 513, 174),
        (18, 300, 513, 99),
        (18, 441, 513, 232),
        (18, 715, 513, 171),
    ] {
        rounded(dc, rect(x, y, w, h, s), CARD, OUTLINE, sc(20, s));
    }
    rounded(dc, rect(156, 583, 360, 34, s), INPUT, 0x403b3b, sc(12, s));
}
unsafe fn draw_control(d: &DrawItem, p: Option<&Panel>) {
    let s = p.map(|p| p.scale).unwrap_or(1.0);
    let font = SendMessageW(d.hwnd_item, WM_GETFONT, 0, 0) as HFONT;
    if d.ctl_type == DRAW_BUTTON {
        let r = d.rc_item;
        let active = p.is_some_and(|p| d.ctl_id as usize == CAPTURE && p.capture_active());
        let (bg, border) = if active {
            (BTN_ACTIVE, 0x4444ef)
        } else if d.ctl_id as usize == APPLY {
            (BTN_PRIMARY, 0x7f7777)
        } else if d.ctl_id as usize == UNINSTALL {
            (0x1a162a, 0x1d1d7f)
        } else if d.item_state & DRAW_SELECTED != 0 {
            (BTN_FOCUS, 0x7f7777)
        } else {
            (BTN, 0x433e3e)
        };
        rounded(
            d.hdc,
            r,
            bg,
            border,
            sc(
                if (PRESET_FIRST..PRESET_FIRST + 6).contains(&(d.ctl_id as usize)) {
                    10
                } else {
                    14
                },
                s,
            ),
        );
        let color = if d.item_state & DRAW_DISABLED != 0 {
            SUBTLE
        } else if d.ctl_id as usize == UNINSTALL {
            0xa5a5fc
        } else {
            TEXT
        };
        text_in(
            d.hdc,
            &window_text(d.hwnd_item),
            r,
            font,
            color,
            DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        if d.item_state & DRAW_FOCUS != 0 {
            let mut f = r;
            InflateRect(&mut f, -3, -3);
            DrawFocusRect(d.hdc, &f);
        }
    } else if d.ctl_type == DRAW_COMBO {
        let selected = d.item_state & DRAW_SELECTED != 0;
        let brush = CreateSolidBrush(if selected { BTN_FOCUS } else { INPUT });
        FillRect(d.hdc, &d.rc_item, brush);
        DeleteObject(brush);
        if d.item_id != u32::MAX {
            let n = SendMessageW(d.hwnd_item, CB_GETLBTEXTLEN, d.item_id as usize, 0);
            if (0..4096).contains(&n) {
                let mut v = vec![0u16; n as usize + 1];
                let read = SendMessageW(
                    d.hwnd_item,
                    CB_GETLBTEXT,
                    d.item_id as usize,
                    v.as_mut_ptr() as LPARAM,
                );
                if read >= 0 {
                    let text = String::from_utf16_lossy(&v[..(read as usize).min(v.len())]);
                    let mut r = d.rc_item;
                    r.left += sc(8, s);
                    text_in(
                        d.hdc,
                        &text,
                        r,
                        font,
                        if d.item_state & DRAW_DISABLED != 0 {
                            SUBTLE
                        } else {
                            TEXT
                        },
                        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                    );
                }
            }
        }
    } else if d.ctl_type == DRAW_STATIC {
        if let Some(p) = p.filter(|p| d.hwnd_item == p.prompt_disabled) {
            let mut r = d.rc_item;
            rounded(d.hdc, r, INPUT, 0x403b3b, sc(12, s));
            r.left += sc(12, s);
            text_in(
                d.hdc,
                &window_text(d.hwnd_item),
                r,
                font,
                SUBTLE,
                DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
            );
            let _ = p;
        } else if let Some(p) = p.filter(|p| d.hwnd_item == p.mic_level) {
            let mut r = d.rc_item;
            rounded(d.hdc, r, INPUT, 0x403b3b, sc(10, s));
            InflateRect(&mut r, -2, -2);
            let v = p.mic_value.get();
            let mut bar = r;
            bar.right = bar.left + ((bar.right - bar.left) as f32 * v).round() as i32;
            if bar.right > bar.left {
                rounded(d.hdc, bar, LEVEL, LEVEL, sc(5, s));
            }
        }
    }
}
unsafe extern "system" fn capture_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let old = GetPropW(hwnd, wide("SMARTCaptureWndProc").as_ptr());
    let panel_hwnd = GetParent(hwnd);
    let ptr = GetWindowLongPtrW(panel_hwnd, GWLP_USERDATA) as *mut State;
    if !ptr.is_null() {
        if let Some(p) = (*ptr).panel.as_ref() {
            if p.capture_active() {
                match msg {
                    WM_TIMER if wp == CAPTURE_TIMER => {
                        p.capture_tick();
                        return 0;
                    }
                    WM_KILLFOCUS | WM_CANCELMODE => p.cancel_capture(),
                    WM_GETDLGCODE => return (DLGC_WANTALLKEYS | DLGC_WANTCHARS) as LRESULT,
                    WM_KEYDOWN | WM_SYSKEYDOWN => {
                        if !p.active_foreground() {
                            p.cancel_capture();
                            return 0;
                        }
                        let k = wp as u16;
                        if k == VK_ESCAPE {
                            p.cancel_capture();
                        } else if lp & (1 << 30) == 0 {
                            p.capture_chord(k, current_mods(false));
                        }
                        return 0;
                    }
                    WM_KEYUP | WM_SYSKEYUP | WM_CHAR | WM_SYSCHAR => return 0,
                    WM_XBUTTONDOWN => {
                        let k = if (wp >> 16) & 0xffff == 1 {
                            VK_XBUTTON1
                        } else {
                            VK_XBUTTON2
                        };
                        p.capture_chord(k, current_mods(true));
                        return 1;
                    }
                    _ => {}
                }
            }
        }
    }
    if msg == WM_NCDESTROY {
        KillTimer(hwnd, CAPTURE_TIMER);
        RemovePropW(hwnd, wide("SMARTCaptureWndProc").as_ptr());
    }
    if old != 0 {
        CallWindowProcW(transmute::<isize, WNDPROC>(old), hwnd, msg, wp, lp)
    } else {
        DefWindowProcW(hwnd, msg, wp, lp)
    }
}
unsafe fn show_more(hwnd: HWND, overlay: HWND, p: &Panel, state: &mut State) {
    let menu = CreatePopupMenu();
    if menu == 0 {
        return;
    }
    let ru = p.russian.get();
    let add = |id: usize, label: &str, on: bool, enabled: bool| {
        AppendMenuW(
            menu,
            MF_STRING
                | if on { MF_CHECKED } else { MF_UNCHECKED }
                | if enabled { MF_ENABLED } else { MF_GRAYED },
            id,
            wide(label).as_ptr(),
        );
    };
    add(
        INSTALL,
        tr(ru, "Install selected model", "Установить выбранную модель"),
        false,
        IsWindowEnabled(p.install) != 0,
    );
    add(
        PAUSE,
        tr(
            ru,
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
        false,
        true,
    );
    add(
        MENU_UI_LANGUAGE,
        tr(ru, "Russian interface", "Русский интерфейс"),
        combo_get(p.ui, 0) == 1,
        true,
    );
    add(
        MENU_OPEN_SETTINGS,
        tr(ru, "Open settings on launch", "Настройки при запуске"),
        checked(p.start),
        true,
    );
    add(
        MENU_VOICE_COMMAND,
        tr(
            ru,
            "Enable safe voice commands",
            "Разрешить безопасные голосовые команды",
        ),
        checked(p.commands),
        true,
    );
    for (i, t) in ["English", "Русский", "Українська"].into_iter().enumerate() {
        add(
            MENU_PRIORITY + i,
            &format!("{}: {t}", tr(ru, "Fallback language", "Приоритет языка")),
            combo_get(p.priority, 0) == i,
            true,
        );
    }
    let mut r: RECT = zeroed();
    GetWindowRect(p.more, &mut r);
    let id = TrackPopupMenu(
        menu,
        TPM_RETURNCMD | TPM_NONOTIFY,
        r.left,
        r.bottom,
        0,
        hwnd,
        null(),
    ) as usize;
    DestroyMenu(menu);
    match id {
        INSTALL | PAUSE => {
            PostMessageW(hwnd, WM_COMMAND, id, 0);
        }
        MENU_UI_LANGUAGE => combo_select(p.ui, 1 - combo_get(p.ui, 0).min(1)),
        MENU_OPEN_SETTINGS => check(p.start, !checked(p.start)),
        MENU_VOICE_COMMAND => check(p.commands, !checked(p.commands)),
        MENU_PRIORITY..=1112 => combo_select(p.priority, id - MENU_PRIORITY),
        _ => {}
    }
    let _ = overlay;
}
unsafe extern "system" fn panel_proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
    let overlay = GetPropW(hwnd, wide("SMARTOverlay").as_ptr());
    let panel = ptr.as_ref().and_then(|s| s.panel.as_ref());
    match msg {
        WM_ERASEBKGND => {
            paint_background(hwnd, wp as HDC, panel);
            1
        }
        WM_PRINTCLIENT => {
            paint_background(hwnd, wp as HDC, panel);
            0
        }
        WM_PAINT => {
            let mut ps: PAINTSTRUCT = zeroed();
            let dc = BeginPaint(hwnd, &mut ps);
            paint_background(hwnd, dc, panel);
            EndPaint(hwnd, &ps);
            0
        }
        WM_MEASUREITEM if lp != 0 => {
            let m = &mut *(lp as *mut MeasureItem);
            if m.ctl_type == DRAW_COMBO {
                m.item_height = sc(25, panel.map(|p| p.scale).unwrap_or(1.)) as u32;
                return 1;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_DRAWITEM if lp != 0 => {
            draw_control(&*(lp as *const DrawItem), panel);
            1
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN | WM_CTLCOLOREDIT | WM_CTLCOLORLISTBOX => {
            if let Some(p) = panel {
                let h = lp as HWND;
                let role = p.labels.iter().find(|l| l.hwnd == h).map(|l| l.role);
                let (color, bg, brush) = if h == p.status {
                    (SUBTLE, BG, p.bg_brush)
                } else if h == p.prompt {
                    (TEXT, INPUT, p.input_brush)
                } else if h == p.prompt_disabled {
                    (SUBTLE, INPUT, p.input_brush)
                } else if msg == WM_CTLCOLORLISTBOX || msg == WM_CTLCOLOREDIT {
                    (TEXT, INPUT, p.input_brush)
                } else {
                    match role {
                        Some(LabelRole::Title) => (TEXT, BG, p.bg_brush),
                        Some(LabelRole::Version) => (SUBTLE, BG, p.bg_brush),
                        Some(LabelRole::Section) => (SECTION, BG, p.bg_brush),
                        Some(LabelRole::CardSubtle) => (SUBTLE, CARD, p.card_brush),
                        _ => (MUTED, CARD, p.card_brush),
                    }
                };
                SetBkColor(wp as HDC, bg);
                SetBkMode(
                    wp as HDC,
                    if msg == WM_CTLCOLORLISTBOX {
                        OPAQUE as i32
                    } else {
                        TRANSPARENT as i32
                    },
                );
                SetTextColor(wp as HDC, color);
                return brush as LRESULT;
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_ACTIVATE if (wp & 0xffff) == WA_INACTIVE as usize => {
            if let Some(p) = panel {
                p.cancel_capture();
            }
            DefWindowProcW(hwnd, msg, wp, lp)
        }
        WM_COMMAND if !ptr.is_null() => {
            let id = wp & 0xffff;
            let notification = (wp >> 16) & 0xffff;
            if id == MODEL && notification == CBN_SELCHANGE as usize {
                if let Some(p) = panel {
                    p.select_model();
                }
                return 0;
            }
            if notification != BN_CLICKED as usize {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            if (PRESET_FIRST..PRESET_FIRST + 6).contains(&id) {
                if let Some(p) = panel {
                    p.set_preset(id - PRESET_FIRST);
                }
                return 0;
            }
            match id {
                CAPTURE => {
                    if let Some(p) = panel {
                        p.begin_capture();
                    }
                }
                REFRESH_MIC => {
                    if let Some(p) = panel {
                        p.refresh_microphones(
                            p.selected_microphone((*ptr).settings.microphone),
                            p.russian.get(),
                        );
                    }
                }
                TEST_MIC => {
                    (*ptr).test_microphone(overlay);
                }
                APPLY => {
                    (*ptr).apply_settings(overlay);
                    if (*ptr).tray && (*ptr).setup.is_none() {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                }
                INSTALL => {
                    (*ptr).apply_settings(overlay);
                    (*ptr).install_models(overlay);
                }
                PAUSE => (*ptr).pause(overlay),
                HIDE => {
                    if let Some(p) = panel {
                        p.relabel(&(*ptr).settings);
                        p.set_pause((*ptr).paused, (*ptr).settings.russian_ui);
                        p.status_ready((*ptr).ready());
                    }
                    if (*ptr).tray {
                        ShowWindow(hwnd, SW_HIDE);
                    }
                }
                UPDATES => {
                    let code = ShellExecuteW(
                        hwnd,
                        wide("open").as_ptr(),
                        wide("https://github.com/Kaban6754/SMART-ymnaya-govorilka/releases")
                            .as_ptr(),
                        null(),
                        null(),
                        SW_SHOWNORMAL,
                    );
                    if code <= 32 {
                        if let Some(p) = panel {
                            p.set_status("Cannot open GitHub releases");
                        }
                    }
                }
                MORE => {
                    if let Some(p) = panel {
                        show_more(hwnd, overlay, p, &mut *ptr);
                    }
                }
                UNINSTALL => {
                    let uninstall = (*ptr).base.join("unins000.exe");
                    let ru = (*ptr).settings.russian_ui;
                    if !uninstall.is_file() {
                        MessageBoxW(
                            hwnd,
                            wide(tr(
                                ru,
                                "Portable edition: close SMART, then remove its folder if desired.",
                                "Portable-версия: закройте SMART и при желании удалите её папку.",
                            ))
                            .as_ptr(),
                            wide("SMART").as_ptr(),
                            MB_OK | MB_ICONINFORMATION,
                        );
                    } else if MessageBoxW(
                        hwnd,
                        wide(tr(
                            ru,
                            "Launch the SMART uninstaller?",
                            "Запустить удаление SMART?",
                        ))
                        .as_ptr(),
                        wide("SMART").as_ptr(),
                        MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                    ) == IDYES
                    {
                        let path = uninstall.to_string_lossy();
                        if ShellExecuteW(
                            hwnd,
                            wide("open").as_ptr(),
                            wide(&path).as_ptr(),
                            null(),
                            null(),
                            SW_SHOWNORMAL,
                        ) > 32
                        {
                            PostMessageW(overlay, WM_CLOSE, 0, 0);
                        }
                    }
                }
                EXIT => {
                    PostMessageW(overlay, WM_CLOSE, 0, 0);
                }
                _ => return DefWindowProcW(hwnd, msg, wp, lp),
            }
            0
        }
        WM_CLOSE if !ptr.is_null() => {
            if let Some(p) = panel {
                p.cancel_capture();
                p.relabel(&(*ptr).settings);
            }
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

// The exact original SMART floating-pill layout: 270 × 50, gray mic disc,
// title/detail on two lines, recording waveform/time, status glyph or menu at right.
pub(super) unsafe fn paint_pill(hwnd: HWND, dc: HDC, state: Option<&State>) {
    let mut r: RECT = zeroed();
    GetClientRect(hwnd, &mut r);
    // Qt preview has a subtle neutral dark gradient and a one-pixel silver border.
    let clip = CreateRoundRectRgn(0, 0, r.right, r.bottom, 50, 50);
    SelectClipRgn(dc, clip);
    for y in 0..r.bottom {
        let v = (35 - (12 * y / r.bottom.max(1))) as u32;
        let color = v | (v << 8) | ((v + 1) << 16);
        let b = CreateSolidBrush(color);
        FillRect(
            dc,
            &RECT {
                left: 0,
                top: y,
                right: r.right,
                bottom: y + 1,
            },
            b,
        );
        DeleteObject(b);
    }
    let pen = CreatePen(PS_SOLID, 1, 0x444040);
    let oldp = SelectObject(dc, pen);
    let oldb = SelectObject(dc, GetStockObject(NULL_BRUSH));
    RoundRect(dc, 0, 0, r.right, r.bottom, 50, 50);
    SelectObject(dc, oldp);
    SelectObject(dc, oldb);
    DeleteObject(pen);
    let ru = state.is_some_and(|s| s.settings.russian_ui);
    let recording = state.is_some_and(|s| s.rec.is_some());
    let recognizing = state.is_some_and(|s| s.waiting.is_some());
    let loading = state.is_some_and(|s| s.setup.is_some());
    let message = state.map(|s| s.message.as_str()).unwrap_or("SMART");
    let inserted = message == "Inserted" || message == "Вставлено";
    let idle = state.is_none()
        || message == "Ready to dictate"
        || message == "Готов к диктовке"
        || message == "SMART";
    let error = !recording && !recognizing && !loading && !inserted && !idle;
    let label = if recording {
        tr(ru, "Listening", "Слушаю")
    } else if recognizing {
        tr(ru, "Recognizing", "Распознаю")
    } else if loading {
        tr(ru, "Loading", "Загрузка")
    } else if inserted {
        tr(ru, "Inserted", "Вставлено")
    } else if error {
        tr(ru, "Dictation error", "Ошибка диктовки")
    } else {
        tr(ru, "SMART voice typing", "SMART говорилка")
    };
    let label = if recording {
        format!(
            "{label}  ·  {}",
            state.map(|s| s.lang.to_uppercase()).unwrap_or_default()
        )
    } else {
        label.into()
    };
    let font = make_font(13, 600);
    let detail_font = make_font(11, 400);
    let backend = state
        .map(|s| {
            if s.settings.backend == 0 {
                "TinyASR"
            } else {
                "Whisper"
            }
        })
        .unwrap_or("TinyASR");
    let hotkey = state
        .map(|s| {
            preset_name(
                s.settings.hotkey,
                Chord {
                    key: s.settings.custom_key,
                    mods: s.settings.custom_mods,
                },
                ru,
            )
        })
        .unwrap_or_else(|| "Right Ctrl".into());
    let detail = if recognizing {
        format!(
            "{backend}  ·  {}",
            state.map(|s| s.lang.to_uppercase()).unwrap_or_default()
        )
    } else if loading {
        format!("{} {backend}", tr(ru, "Preparing", "Подготовка"))
    } else if inserted {
        tr(ru, "Dictation complete", "Диктовка завершена").into()
    } else if error {
        message.into()
    } else {
        format!("{hotkey}  ·  {}", tr(ru, "Dictation", "Диктовка"))
    };
    // Left circular background at original relative position (9,9) size 32.
    let disc = CreateSolidBrush(0x413f3f);
    let op = SelectObject(dc, GetStockObject(NULL_PEN));
    let ob = SelectObject(dc, disc);
    Ellipse(dc, 9, 9, 41, 41);
    SelectObject(dc, op);
    SelectObject(dc, ob);
    DeleteObject(disc);
    let draw_ellipse = |x1, y1, x2, y2, c| {
        let b = CreateSolidBrush(c);
        let o = SelectObject(dc, b);
        let op = SelectObject(dc, GetStockObject(NULL_PEN));
        Ellipse(dc, x1, y1, x2, y2);
        SelectObject(dc, o);
        SelectObject(dc, op);
        DeleteObject(b);
    };
    let line = |x1, y1, x2, y2, c, width| {
        let p = CreatePen(PS_SOLID, width, c);
        let o = SelectObject(dc, p);
        MoveToEx(dc, x1, y1, std::ptr::null_mut());
        LineTo(dc, x2, y2);
        SelectObject(dc, o);
        DeleteObject(p);
    };
    if recording {
        draw_ellipse(20, 20, 30, 30, 0x636bff);
    } else if inserted {
        line(18, 25, 23, 29, 0xa9d88d, 2);
        line(23, 29, 32, 20, 0xa9d88d, 2);
    } else if error {
        line(25, 17, 25, 28, 0x8e92ff, 2);
        draw_ellipse(24, 30, 27, 33, 0x8e92ff);
    } else {
        rounded(
            dc,
            RECT {
                left: 22,
                top: 17,
                right: 28,
                bottom: 29,
            },
            0xf7f5f1,
            0xf7f5f1,
            6,
        );
        let p = CreatePen(PS_SOLID, 1, 0xf7f5f1);
        let op = SelectObject(dc, p);
        Arc(dc, 18, 19, 32, 34, 32, 25, 18, 25);
        SelectObject(dc, op);
        DeleteObject(p);
        line(25, 32, 25, 36, 0xf7f5f1, 1);
        line(20, 36, 30, 36, 0xf7f5f1, 1);
    }
    text_in(
        dc,
        &label,
        RECT {
            left: 49,
            top: 8,
            right: 245,
            bottom: 27,
        },
        font,
        if error { 0x9ca9ff } else { 0xfcfaf8 },
        DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
    );
    if recording {
        for i in 0..11 {
            let v = state.map(|s| s.waveform[i]).unwrap_or(0.0);
            let h = (5.0 + v.sqrt() * 11.0).round() as i32;
            let x = 49 + i as i32 * 5;
            rounded(
                dc,
                RECT {
                    left: x,
                    top: 35 - h / 2,
                    right: x + 3,
                    bottom: 35 + (h + 1) / 2,
                },
                0xf3eeeb,
                0xf3eeeb,
                3,
            );
        }
        let secs = state.map(|s| s.started.elapsed().as_secs()).unwrap_or(0);
        text_in(
            dc,
            &format!("{:02}:{:02}", secs / 60, secs % 60),
            RECT {
                left: 111,
                top: 27,
                right: 180,
                bottom: 44,
            },
            detail_font,
            SUBTLE,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE,
        );
        draw_ellipse(231, 10, 261, 40, 0xf6f5f5);
        rounded(
            dc,
            RECT {
                left: 241,
                top: 20,
                right: 251,
                bottom: 30,
            },
            INPUT,
            INPUT,
            3,
        );
    } else {
        text_in(
            dc,
            &detail,
            RECT {
                left: 49,
                top: 26,
                right: 234,
                bottom: 44,
            },
            detail_font,
            SUBTLE,
            DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
        );
        if recognizing || loading {
            let p = CreatePen(PS_SOLID, 2, 0xdfd7d2);
            let o = SelectObject(dc, p);
            Arc(dc, 237, 17, 255, 35, 255, 26, 245, 35);
            SelectObject(dc, o);
            DeleteObject(p);
        } else if !inserted && !error {
            for y in [20, 24, 28] {
                draw_ellipse(245, y, 247, y + 2, 0x858080);
            }
        }
    }
    DeleteObject(font);
    DeleteObject(detail_font);
    SelectClipRgn(dc, 0);
    DeleteObject(clip);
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
    fn custom_capture_waits_for_release() {
        let c = Chord { key: 0x4b, mods: 5 };
        assert_eq!(
            capture_transition(CaptureState::WaitRelease, false),
            CaptureState::WaitRelease
        );
        assert_eq!(
            capture_transition(CaptureState::WaitRelease, true),
            CaptureState::Armed
        );
        assert_eq!(
            capture_transition(CaptureState::AwaitRelease(c), true),
            CaptureState::Idle
        );
        assert_eq!(chord_name(c, false), "Ctrl+Shift+K");
        assert!(supported_key(c.key));
    }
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

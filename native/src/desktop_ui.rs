//! SMART 1.5 native workspace: original dark-mint navigation, local controls and scoped capture.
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
    System::{DataExchange::*, Memory::*},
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
const NAV_FIRST: usize = 1200;
const HISTORY_SEARCH: usize = 1210;
const HISTORY_LIST: usize = 1211;
const HISTORY_COPY: usize = 1212;
const HISTORY_CLEAR: usize = 1213;
const HISTORY_REFRESH: usize = 1214;
const HISTORY_LAST: usize = 1215;
const EDIT_PROFILES: usize = 1216;

const BG: COLORREF = 0x191310;
const SIDEBAR: COLORREF = 0x201915;
const CARD: COLORREF = 0x28201a;
const OUTLINE: COLORREF = 0x3d332b;
const INPUT: COLORREF = 0x1c1610;
const BTN: COLORREF = 0x372e23;
const BTN_FOCUS: COLORREF = 0x4a4130;
const BTN_PRIMARY: COLORREF = 0xbed580;
const BTN_ACTIVE: COLORREF = 0x283b66;
const TEXT: COLORREF = 0xfaf7f5;
const MUTED: COLORREF = 0xdbd1c9;
const SUBTLE: COLORREF = 0xa99b8f;
const SECTION: COLORREF = 0xcbe5a0;
const LEVEL: COLORREF = 0xb2d46f;
const NAV_ACTIVE: COLORREF = 0x383b22;
const DRAW_LIST: u32 = 2;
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
    SideBrand,
    SideSubtle,
    PageSubtitle,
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
    page: Cell<usize>,
    pages: [Vec<HWND>; 4],
    nav: [HWND; 4],
    history_enable: HWND,
    history_days: HWND,
    history_search: HWND,
    history_list: HWND,
    history_copy: HWND,
    history_last: HWND,
    history_rows: RefCell<Vec<(String, String)>>,
    history_retention: RefCell<Vec<u32>>,
    profile_edit: HWND,
    history_clear: HWND,
    history_refresh: HWND,
    history_status: HWND,
    profiles: HWND,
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
    side_brush: HBRUSH,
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
        let class = wide("SmartGovorilkaPanel150Dev");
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
        let scale = ((avail_h - 58.0) / 720.0)
            .min((area.right - area.left) as f32 / 900.0)
            .clamp(0.48, 1.0);
        let bg_brush = CreateSolidBrush(BG);
        let side_brush = CreateSolidBrush(SIDEBAR);
        let card_brush = CreateSolidBrush(CARD);
        let input_brush = CreateSolidBrush(INPUT);
        let font = make_font(sc(13, scale), 400);
        let title_font = make_font(sc(27, scale), 700);
        let section_font = make_font(sc(15, scale), 600);
        let small_font = make_font(sc(12, scale), 400);
        let style = WS_CAPTION | WS_SYSMENU | WS_MINIMIZEBOX | WS_CLIPCHILDREN;
        let exstyle = WS_EX_APPWINDOW;
        let mut outer = rect(0, 0, 880, 720, scale);
        AdjustWindowRectEx(&mut outer, style, 0, exstyle);
        let w = outer.right - outer.left;
        let h = outer.bottom - outer.top;
        let hwnd = CreateWindowExW(
            exstyle,
            class.as_ptr(),
            wide("SMART — 1.5.0 DEV").as_ptr(),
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
                side_brush,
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
            page: Cell::new(0),
            pages: std::array::from_fn(|_| Vec::new()),
            nav: [0; 4],
            history_enable: 0,
            history_days: 0,
            history_search: 0,
            history_list: 0,
            history_copy: 0,
            history_last: 0,
            history_rows: RefCell::new(Vec::new()),
            history_retention: RefCell::new(vec![1, 3, 7, 14, 30, 60, 90]),
            profile_edit: 0,
            history_clear: 0,
            history_refresh: 0,
            history_status: 0,
            profiles: 0,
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
            side_brush,
            card_brush,
            input_brush,
            font,
            title_font,
            section_font,
            small_font,
        };
        use LabelRole::*;
        // Sidebar is persistent across all pages; no inherited Hex identity or assets.
        for (en, ru, role, x, y, w, h) in [
            ("SMART", "SMART", SideBrand, 24, 24, 150, 38),
            (
                "VOICE WORKSPACE",
                "ГОЛОСОВОЙ ВВОД",
                SideSubtle,
                24,
                64,
                160,
                20,
            ),
            ("WORKSPACE", "ПРОСТРАНСТВО", SideSubtle, 24, 106, 160, 18),
            (
                "LOCAL FIRST",
                "ЛОКАЛЬНЫЙ РЕЖИМ",
                SideSubtle,
                24,
                578,
                158,
                20,
            ),
            (
                "Audio stays on this device",
                "Аудио только на устройстве",
                SideSubtle,
                24,
                604,
                159,
                34,
            ),
            ("v1.5.0 · DEV", "v1.5.0 · DEV", Version, 24, 676, 159, 18),
        ] {
            p.label(instance, en, ru, role, x, y, w, h);
        }
        for i in 0..4 {
            p.nav[i] = button(
                hwnd,
                instance,
                section_font,
                NAV_FIRST + i,
                16,
                134 + i as i32 * 48,
                164,
                43,
                scale,
            );
        }
        let page_labels: [&[(&str, &str, LabelRole, i32, i32, i32, i32)]; 4] = [
            &[
                ("General", "Основное", Title, 218, 21, 638, 40),
                (
                    "Make SMART yours: hotkeys, microphone and recognition.",
                    "Настройте управление, микрофон и распознавание.",
                    PageSubtitle,
                    219,
                    62,
                    638,
                    20,
                ),
                ("Activation", "Управление", Section, 234, 100, 590, 22),
                ("Hotkey", "Горячая клавиша", Card, 234, 137, 180, 22),
                ("Quick presets", "Быстрый выбор", Card, 234, 173, 180, 22),
                (
                    "Activation mode",
                    "Режим активации",
                    Card,
                    234,
                    209,
                    180,
                    22,
                ),
                (
                    "Floating indicator",
                    "Плавающий индикатор",
                    Card,
                    234,
                    247,
                    180,
                    22,
                ),
                ("Microphone", "Микрофон", Section, 234, 299, 590, 22),
                ("Input device", "Устройство ввода", Card, 234, 331, 180, 22),
                ("Signal level", "Уровень сигнала", Card, 234, 371, 180, 22),
                ("Recognition", "Распознавание", Section, 234, 421, 590, 22),
                ("Speech model", "Модель речи", Card, 234, 455, 180, 22),
                (
                    "Compute device",
                    "Устройство расчёта",
                    Card,
                    234,
                    494,
                    180,
                    22,
                ),
                ("Speech language", "Язык речи", Card, 234, 533, 180, 22),
                (
                    "Custom vocabulary",
                    "Словарь-подсказка",
                    Card,
                    234,
                    572,
                    180,
                    22,
                ),
                ("VRAM release", "Освобождение VRAM", Card, 234, 611, 180, 22),
            ],
            &[
                ("Output", "Вставка текста", Title, 218, 21, 638, 40),
                (
                    "Fine-tune text delivery, feedback and your desktop experience.",
                    "Настройте вставку текста, обратную связь и интерфейс.",
                    PageSubtitle,
                    219,
                    62,
                    638,
                    20,
                ),
                (
                    "Text delivery",
                    "Вставка текста",
                    Section,
                    234,
                    103,
                    590,
                    22,
                ),
                (
                    "SMART inserts Unicode directly into the active window.",
                    "SMART вводит Unicode напрямую в активное окно.",
                    CardSubtle,
                    260,
                    288,
                    570,
                    21,
                ),
                (
                    "Desktop and language",
                    "Система и язык",
                    Section,
                    234,
                    371,
                    590,
                    22,
                ),
                (
                    "Interface language",
                    "Язык интерфейса",
                    Card,
                    234,
                    407,
                    180,
                    22,
                ),
                (
                    "Fallback language",
                    "Резервный язык",
                    Card,
                    234,
                    451,
                    180,
                    22,
                ),
                (
                    "Unavailable options are disabled until supported.",
                    "Недоступные функции отключены до их реализации.",
                    CardSubtle,
                    260,
                    606,
                    565,
                    21,
                ),
            ],
            &[
                ("History", "История", Title, 218, 21, 638, 40),
                (
                    "An optional, searchable local archive of recognized text.",
                    "Необязательный локальный архив распознанного текста.",
                    PageSubtitle,
                    219,
                    62,
                    638,
                    20,
                ),
                (
                    "Privacy controls",
                    "Конфиденциальность",
                    Section,
                    234,
                    100,
                    590,
                    22,
                ),
                ("Keep text for", "Хранить текст", Card, 234, 164, 180, 22),
                (
                    "Audio is not retained. History is off by default.",
                    "Аудио не сохраняется после распознавания. История выключена по умолчанию.",
                    CardSubtle,
                    234,
                    200,
                    590,
                    21,
                ),
                (
                    "Recent phrases",
                    "Недавние фразы",
                    Section,
                    234,
                    255,
                    590,
                    22,
                ),
            ],
            &[
                ("Labs", "Лаборатория", Title, 218, 21, 638, 40),
                (
                    "Optional, local-only tools. Try features without changing the defaults.",
                    "Дополнительные локальные инструменты и настройки.",
                    PageSubtitle,
                    219,
                    62,
                    638,
                    20,
                ),
                ("Experiments", "Эксперименты", Section, 234, 103, 590, 22),
                (
                    "Commands use a restricted, opt-in action list.",
                    "Команды используют ограниченный список действий.",
                    CardSubtle,
                    260,
                    166,
                    570,
                    21,
                ),
                (
                    "Apply local replacements by application name.",
                    "Локальные замены зависят от активного приложения.",
                    CardSubtle,
                    260,
                    234,
                    570,
                    21,
                ),
                (
                    "Engine tools",
                    "Управление движком",
                    Section,
                    234,
                    332,
                    590,
                    22,
                ),
                (
                    "Install model assets locally or pause listening.",
                    "Установите модель локально или приостановите диктовку.",
                    CardSubtle,
                    234,
                    365,
                    590,
                    22,
                ),
                ("Maintenance", "Обслуживание", Section, 234, 507, 590, 22),
                (
                    "These actions open the update page or SMART uninstaller.",
                    "Управление обновлениями и удалением приложения.",
                    CardSubtle,
                    234,
                    541,
                    590,
                    22,
                ),
            ],
        ];
        for (page, labels) in page_labels.into_iter().enumerate() {
            for &(en, ru, role, x, y, w, h) in labels {
                p.label(instance, en, ru, role, x, y, w, h);
                p.pages[page].push(p.labels.last().unwrap().hwnd);
            }
        }
        p.capture = button(hwnd, instance, font, CAPTURE, 420, 130, 260, 32, scale);
        p.capture_hint = child(
            hwnd, instance, "STATIC", "", 0, 690, 137, 145, 22, 0, small_font, scale,
        );
        let mut x = 420;
        for (i, w) in [72, 71, 35, 35, 35, 119].into_iter().enumerate() {
            p.presets[i] = button(
                hwnd,
                instance,
                small_font,
                PRESET_FIRST + i,
                x,
                166,
                w,
                29,
                scale,
            );
            x += w + 5;
        }
        p.toggle = combo(hwnd, instance, font, 0, 420, 201, 420, scale);
        p.pill = combo(hwnd, instance, font, 0, 420, 239, 420, scale);
        p.microphone = combo(hwnd, instance, font, 0, 420, 325, 338, scale);
        p.mic_refresh = button(hwnd, instance, font, REFRESH_MIC, 768, 325, 72, 33, scale);
        p.mic_level = child(
            hwnd, instance, "STATIC", "", 0x0000000d, 420, 372, 300, 18, 0, font, scale,
        );
        p.mic_test = button(hwnd, instance, font, TEST_MIC, 732, 365, 108, 32, scale);
        p.model = combo(hwnd, instance, font, MODEL, 420, 448, 420, scale);
        p.device = combo(hwnd, instance, font, 0, 420, 487, 420, scale);
        p.language = combo(hwnd, instance, font, 0, 420, 526, 420, scale);
        p.prompt_disabled = child(
            hwnd, instance, "STATIC", "", 0x0000000d, 420, 565, 420, 34, 0, font, scale,
        );
        p.prompt = child(
            hwnd,
            instance,
            "EDIT",
            "",
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
            430,
            574,
            400,
            19,
            0,
            font,
            scale,
        );
        SendMessageW(p.prompt, 0x00c5, 1000, 0);
        EnableWindow(p.prompt_disabled, 0);
        p.idle_unload = combo(hwnd, instance, font, 0, 420, 604, 420, scale);
        EnableWindow(p.idle_unload, 0);
        p.pages[0].extend([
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
            p.prompt_disabled,
            p.prompt,
            p.idle_unload,
        ]);
        p.pages[0].extend(p.presets);
        p.auto_enter = checkbox(hwnd, instance, font, 234, 135, 606, scale);
        p.trailing_space = checkbox(hwnd, instance, font, 234, 174, 606, scale);
        p.clipboard = checkbox(hwnd, instance, font, 234, 213, 606, scale);
        p.beeps = checkbox(hwnd, instance, font, 234, 252, 606, scale);
        EnableWindow(p.clipboard, 0);
        p.ui = combo(hwnd, instance, font, 0, 420, 400, 420, scale);
        p.priority = combo(hwnd, instance, font, 0, 420, 444, 420, scale);
        p.start = checkbox(hwnd, instance, font, 234, 490, 606, scale);
        p.autostart = checkbox(hwnd, instance, font, 234, 528, 606, scale);
        p.check_updates = checkbox(hwnd, instance, font, 234, 566, 606, scale);
        EnableWindow(p.autostart, 0);
        EnableWindow(p.check_updates, 0);
        p.pages[1].extend([
            p.auto_enter,
            p.trailing_space,
            p.clipboard,
            p.beeps,
            p.ui,
            p.priority,
            p.start,
            p.autostart,
            p.check_updates,
        ]);
        p.history_enable = checkbox(hwnd, instance, font, 234, 130, 606, scale);
        p.history_days = combo(hwnd, instance, font, 0, 420, 157, 420, scale);
        p.history_search = child(
            hwnd,
            instance,
            "EDIT",
            "",
            WS_TABSTOP | ES_AUTOHSCROLL as u32,
            244,
            293,
            586,
            22,
            HISTORY_SEARCH,
            font,
            scale,
        );
        SendMessageW(p.history_search, 0x00c5, 256, 0);
        p.history_list = child(
            hwnd,
            instance,
            "LISTBOX",
            "",
            WS_TABSTOP
                | WS_VSCROLL
                | LBS_NOTIFY as u32
                | LBS_OWNERDRAWFIXED as u32
                | LBS_HASSTRINGS as u32
                | LBS_NOINTEGRALHEIGHT as u32,
            234,
            328,
            606,
            254,
            HISTORY_LIST,
            font,
            scale,
        );
        SendMessageW(p.history_list, LB_SETITEMHEIGHT, 0, sc(50, scale) as LPARAM);
        p.history_status = child(
            hwnd, instance, "STATIC", "", 0, 234, 589, 606, 19, 0, small_font, scale,
        );
        p.history_copy = button(hwnd, instance, font, HISTORY_COPY, 234, 614, 146, 30, scale);
        p.history_last = button(hwnd, instance, font, HISTORY_LAST, 390, 614, 150, 30, scale);
        p.history_refresh = button(
            hwnd,
            instance,
            font,
            HISTORY_REFRESH,
            550,
            614,
            118,
            30,
            scale,
        );
        p.history_clear = button(
            hwnd,
            instance,
            font,
            HISTORY_CLEAR,
            682,
            614,
            158,
            30,
            scale,
        );
        p.pages[2].extend([
            p.history_enable,
            p.history_days,
            p.history_search,
            p.history_list,
            p.history_status,
            p.history_copy,
            p.history_last,
            p.history_refresh,
            p.history_clear,
        ]);
        p.commands = checkbox(hwnd, instance, font, 234, 134, 606, scale);
        p.profiles = checkbox(hwnd, instance, font, 234, 202, 400, scale);
        p.profile_edit = button(
            hwnd,
            instance,
            font,
            EDIT_PROFILES,
            656,
            198,
            184,
            32,
            scale,
        );
        p.install = button(hwnd, instance, font, INSTALL, 234, 408, 280, 42, scale);
        p.pause = button(hwnd, instance, font, PAUSE, 534, 408, 306, 42, scale);
        p.exit = button(hwnd, instance, font, UNINSTALL, 534, 583, 306, 40, scale);
        p.updates = button(hwnd, instance, font, UPDATES, 234, 583, 280, 40, scale);
        p.pages[3].extend([
            p.commands,
            p.profiles,
            p.profile_edit,
            p.install,
            p.pause,
            p.exit,
            p.updates,
        ]);
        p.status = child(
            hwnd, instance, "STATIC", "", 0, 219, 685, 390, 24, 0, small_font, scale,
        );
        p.more = button(hwnd, instance, font, MORE, 0, 0, 1, 1, scale);
        ShowWindow(p.more, SW_HIDE);
        p.hide = button(hwnd, instance, font, HIDE, 628, 677, 100, 33, scale);
        p.apply = button(hwnd, instance, font, APPLY, 740, 675, 116, 37, scale);
        p.show_page(0);
        if p.labels.iter().any(|l| l.hwnd == 0)
            || [
                p.capture,
                p.history_enable,
                p.history_days,
                p.history_search,
                p.history_list,
                p.history_copy,
                p.history_last,
                p.profile_edit,
                p.history_clear,
                p.history_refresh,
                p.history_status,
                p.profiles,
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
            || p.nav.contains(&0)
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
    pub(super) fn show_page(&self, page: usize) {
        self.cancel_capture();
        self.page.set(page.min(3));
        unsafe {
            for (i, controls) in self.pages.iter().enumerate() {
                for h in controls {
                    ShowWindow(
                        *h,
                        if i == self.page.get() {
                            SW_SHOWNOACTIVATE
                        } else {
                            SW_HIDE
                        },
                    );
                }
            }
            if self.page.get() == 0 {
                self.update_prompt_visibility(combo_get(self.model, 0) != 0);
            }
            for h in self.nav {
                InvalidateRect(h, null(), 0);
            }
            InvalidateRect(self.hwnd, null(), 1);
        }
    }
    pub(super) fn history_visible(&self) -> bool {
        self.page.get() == 2
    }
    pub(super) fn refresh_history(&self, history: &crate::history::History) {
        if !self.history_visible() {
            return;
        }
        let query = unsafe { window_text(self.history_search) };
        self.populate_history(history, &query);
    }
    fn populate_history(&self, history: &crate::history::History, query: &str) {
        let ru = self.russian.get();
        let rows = history.search(query);
        let now = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_secs();
        let mut data = Vec::new();
        for entry in rows {
            let age = now.saturating_sub(entry.timestamp);
            let elapsed = if age < 60 {
                tr(ru, "Just now", "Только что").to_string()
            } else if age < 3600 {
                format!("{} {}", age / 60, tr(ru, "min ago", "мин назад"))
            } else if age < 86400 {
                format!("{} {}", age / 3600, tr(ru, "h ago", "ч назад"))
            } else {
                format!("{} {}", age / 86400, tr(ru, "days ago", "дн назад"))
            };
            let meta = if let Some(app) = entry.app.as_deref() {
                format!("{elapsed}  ·  {app}")
            } else {
                elapsed
            };
            data.push((entry.text.clone(), meta));
        }
        let count = data.len();
        unsafe {
            SendMessageW(self.history_list, LB_RESETCONTENT, 0, 0);
            for (text, _) in &data {
                let label = text
                    .chars()
                    .filter(|c| !c.is_control())
                    .take(512)
                    .collect::<String>();
                SendMessageW(
                    self.history_list,
                    LB_ADDSTRING,
                    0,
                    wide(&label).as_ptr() as LPARAM,
                );
            }
            if count == 0 {
                let placeholder = if history.enabled() {
                    tr(ru, "No matching phrases", "Нет подходящих фраз")
                } else {
                    tr(ru, "History is disabled", "История отключена")
                };
                SendMessageW(
                    self.history_list,
                    LB_ADDSTRING,
                    0,
                    wide(placeholder).as_ptr() as LPARAM,
                );
            } else {
                SendMessageW(self.history_list, LB_SETCURSEL, 0, 0);
            }
            let status = if !history.enabled() {
                tr(
                    ru,
                    "Enable history and Save to start collecting text.",
                    "Включите историю и нажмите «Сохранить».",
                )
                .to_string()
            } else {
                format!(
                    "{count} {} · {}",
                    tr(ru, "phrases", "фраз"),
                    tr(ru, "local only", "только локально")
                )
            };
            set(self.history_status, &status);
            EnableWindow(self.history_copy, i32::from(count > 0));
            EnableWindow(self.history_last, i32::from(history.recent().is_some()));
            InvalidateRect(self.history_list, null(), 1);
        }
        *self.history_rows.borrow_mut() = data;
    }
    fn selected_history(&self) -> Option<String> {
        let n = unsafe { SendMessageW(self.history_list, LB_GETCURSEL, 0, 0) };
        if n < 0 {
            return None;
        }
        self.history_rows
            .borrow()
            .get(n as usize)
            .map(|row| row.0.clone())
    }
    pub(super) fn selftest_history(&self) -> Result<(), String> {
        // Only synthetic fixture strings in a unique temporary directory; never load
        // or modify user history and never exercise the OS clipboard.
        let nonce = std::time::SystemTime::now()
            .duration_since(std::time::UNIX_EPOCH)
            .unwrap_or_default()
            .as_nanos();
        let dir =
            std::env::temp_dir().join(format!("smart-history-ui-{}-{nonce}", std::process::id()));
        std::fs::create_dir(&dir).map_err(|e| e.to_string())?;
        let path = dir.join("fixture.txt");
        let mut fixture =
            crate::history::History::open(path, true, 7).map_err(|e| e.to_string())?;
        let page = self.page.get();
        self.show_page(2);
        let result = (|| -> Result<(), String> {
            fixture
                .record("Synthetic LMU phrase", Some("notepad.exe"))
                .map_err(|e| e.to_string())?;
            fixture
                .record("Synthetic MOZA phrase", Some("notepad.exe"))
                .map_err(|e| e.to_string())?;
            self.populate_history(&fixture, "LMU");
            unsafe {
                if SendMessageW(self.history_list, LB_GETCOUNT, 0, 0) != 1
                    || IsWindowEnabled(self.history_copy) == 0
                    || IsWindowEnabled(self.history_last) == 0
                    || self.selected_history().as_deref() != Some("Synthetic LMU phrase")
                {
                    return Err("History UI search/selection failed".into());
                }
            }
            fixture.configure(false, 7).map_err(|e| e.to_string())?;
            self.populate_history(&fixture, "");
            unsafe {
                if self.selected_history().is_some()
                    || IsWindowEnabled(self.history_copy) != 0
                    || IsWindowEnabled(self.history_last) == 0
                {
                    return Err("Disabled History did not hide stored rows".into());
                }
            }
            Ok(())
        })();
        let clear_result = fixture.clear().map_err(|e| e.to_string());
        self.populate_history(&fixture, "");
        self.show_page(page);
        let cleanup = std::fs::remove_dir(&dir).map_err(|e| e.to_string());
        result?;
        clear_result?;
        cleanup
    }
    pub(super) fn selftest_pages(&self, old: &Settings) -> Result<(), String> {
        for page in [1, 2, 3, 0] {
            self.show_page(page);
            if self.page.get() != page || self.read_settings(old) != *old {
                return Err("Page navigation lost settings".into());
            }
            unsafe {
                for (i, group) in self.pages.iter().enumerate() {
                    for &h in group {
                        if h == self.prompt || h == self.prompt_disabled {
                            continue;
                        }
                        let visible = (GetWindowLongW(h, GWL_STYLE) as u32 & WS_VISIBLE) != 0;
                        if visible != (i == page) {
                            return Err("Page navigation leaked another page".into());
                        }
                    }
                }
            }
        }
        Ok(())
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
            LabelRole::Title | LabelRole::SideBrand => self.title_font,
            LabelRole::Section => self.section_font,
            LabelRole::Version
            | LabelRole::CardSubtle
            | LabelRole::SideSubtle
            | LabelRole::PageSubtitle => self.small_font,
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
            tr(
                ru,
                "Ready · local recognition",
                "Готово · локальное распознавание",
            )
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
            let mode = combo_get(
                self.toggle,
                if old.double_tap {
                    2
                } else {
                    usize::from(old.toggle)
                },
            )
            .min(2);
            s.toggle = mode == 1;
            s.double_tap = mode == 2;
            s.history_enabled = checked(self.history_enable);
            s.history_days = self
                .history_retention
                .borrow()
                .get(combo_get(self.history_days, 2))
                .copied()
                .unwrap_or(old.history_days);
            s.profile_enabled = checked(self.profiles);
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
                set(l.hwnd, tr(ru, l.en, l.ru));
            }
            for (i, h) in self.nav.iter().enumerate() {
                set(
                    *h,
                    if ru {
                        ["Основное", "Вставка текста", "История", "Лаборатория"][i]
                    } else {
                        ["General", "Output", "History", "Labs"][i]
                    },
                );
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
                    tr(
                        ru,
                        "Double tap — two taps to start/stop",
                        "Двойное нажатие — дважды для старта / стопа",
                    ),
                ],
            );
            combo_select(
                self.toggle,
                if s.double_tap {
                    2
                } else {
                    usize::from(s.toggle)
                },
            );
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
            set(
                self.profiles,
                tr(
                    ru,
                    "Enable local application profiles",
                    "Включить локальные профили приложений",
                ),
            );
            check(self.profiles, s.profile_enabled);
            set(
                self.history_enable,
                tr(
                    ru,
                    "Keep recognized text history on this device",
                    "Сохранять историю распознанного текста на устройстве",
                ),
            );
            check(self.history_enable, s.history_enabled);
            let mut days = vec![1, 3, 7, 14, 30, 60, 90];
            if !days.contains(&s.history_days) {
                days.push(s.history_days);
                days.sort_unstable();
            }
            let names = days
                .iter()
                .map(|d| format!("{d} {}", tr(ru, "days", "дн.")))
                .collect::<Vec<_>>();
            combo_items(
                self.history_days,
                &names.iter().map(String::as_str).collect::<Vec<_>>(),
            );
            combo_select(
                self.history_days,
                days.iter().position(|v| *v == s.history_days).unwrap_or(2),
            );
            *self.history_retention.borrow_mut() = days;
            SendMessageW(
                self.history_search,
                0x1501,
                0,
                wide(tr(ru, "Search phrases", "Поиск по истории")).as_ptr() as LPARAM,
            );
            set(self.history_copy, tr(ru, "Copy selected", "Копировать"));
            set(
                self.history_last,
                tr(ru, "Copy last", "Копировать последнюю"),
            );
            set(
                self.profile_edit,
                tr(ru, "Edit profiles…", "Изменить профили…"),
            );
            set(self.history_refresh, tr(ru, "Refresh", "Обновить"));
            set(self.history_clear, tr(ru, "Clear history…", "Очистить…"));
            set(
                self.history_status,
                tr(
                    ru,
                    "Local text only — no audio files.",
                    "Только локальный текст, без аудиофайлов.",
                ),
            );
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
                (self.mic_refresh, "Refresh", "Обновить"),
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
            set(
                self.capture_hint,
                tr(ru, "Click to change", "Нажмите для замены"),
            );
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
                if !whisper && self.page.get() == 0 {
                    SW_SHOWNOACTIVATE
                } else {
                    SW_HIDE
                },
            );
            ShowWindow(
                self.prompt,
                if whisper && self.page.get() == 0 {
                    SW_SHOWNOACTIVATE
                } else {
                    SW_HIDE
                },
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
                        } else if cls == "ListBox" {
                            let b = CreateSolidBrush(INPUT);
                            FillRect(dc, &client, b);
                            DeleteObject(b);
                            let count = SendMessageW(child, LB_GETCOUNT, 0, 0).max(0) as usize;
                            let height = sc(50, self.scale).max(1);
                            for i in 0..count.min((client.bottom / height + 1) as usize) {
                                let r = RECT {
                                    left: 0,
                                    top: i as i32 * height,
                                    right: client.right,
                                    bottom: ((i as i32 + 1) * height).min(client.bottom),
                                };
                                let item = DrawItem {
                                    ctl_type: DRAW_LIST,
                                    ctl_id: id,
                                    item_id: i as u32,
                                    item_action: 1,
                                    item_state: 0,
                                    hwnd_item: child,
                                    hdc: dc,
                                    rc_item: r,
                                    item_data: 0,
                                };
                                draw_control(&item, Some(self));
                            }
                        } else if cls == "Button" {
                            if style & 0xf == BS_AUTOCHECKBOX as u32 {
                                checkbox_face(child, dc);
                            } else {
                                draw_control(&item, Some(self));
                            }
                        } else if child == self.prompt || child == self.history_search {
                            let b = CreateSolidBrush(INPUT);
                            FillRect(dc, &client, b);
                            DeleteObject(b);
                            let val = window_text(child);
                            let hint = val.is_empty();
                            let val = if hint {
                                if child == self.history_search {
                                    tr(self.russian.get(), "Search phrases", "Поиск по истории")
                                        .to_string()
                                } else {
                                    tr(
                                        self.russian.get(),
                                        "Optional: names, terms, nicknames",
                                        "Необязательно: имена, термины, ники",
                                    )
                                    .to_string()
                                }
                            } else {
                                val
                            };
                            text_in(
                                dc,
                                &val,
                                client,
                                font,
                                if hint { SUBTLE } else { TEXT },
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
                                Some(LabelRole::Title) => TEXT,
                                Some(LabelRole::Version)
                                | Some(LabelRole::SideSubtle)
                                | Some(LabelRole::PageSubtitle)
                                | Some(LabelRole::CardSubtle) => SUBTLE,
                                Some(LabelRole::Section) | Some(LabelRole::SideBrand) => SECTION,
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
                self.side_brush,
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
        0x707f48
    } else {
        OUTLINE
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
    if on {
        let pen = CreatePen(PS_SOLID, sc(2, scale).max(1), INPUT);
        let old = SelectObject(dc, pen);
        MoveToEx(
            dc,
            boxr.left + sc(5, scale),
            boxr.top + sc(10, scale),
            std::ptr::null_mut(),
        );
        LineTo(dc, boxr.left + sc(8, scale), boxr.top + sc(13, scale));
        LineTo(dc, boxr.left + sc(14, scale), boxr.top + sc(6, scale));
        SelectObject(dc, old);
        DeleteObject(pen);
    }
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
    let scale = p.map(|p| p.scale).unwrap_or(1.0);
    let side = CreateSolidBrush(SIDEBAR);
    FillRect(dc, &rect(0, 0, 195, 720, scale), side);
    DeleteObject(side);
    let line = CreateSolidBrush(OUTLINE);
    FillRect(dc, &rect(194, 0, 1, 720, scale), line);
    FillRect(dc, &rect(218, 664, 638, 1, scale), line);
    DeleteObject(line);
    let cards: &[(i32, i32, i32, i32)] = match p.map(|p| p.page.get()).unwrap_or_default() {
        0 => &[
            (218, 88, 638, 188),
            (218, 288, 638, 112),
            (218, 412, 638, 239),
        ],
        1 => &[(218, 88, 638, 257), (218, 359, 638, 292)],
        2 => &[(218, 88, 638, 142), (218, 242, 638, 409)],
        _ => &[(218, 88, 638, 186), (218, 320, 638, 331)],
    };
    for &(x, y, w, h) in cards {
        rounded(dc, rect(x, y, w, h, scale), CARD, OUTLINE, sc(20, scale));
    }
    let page = p.map(|p| p.page.get()).unwrap_or_default();
    if page == 0 {
        rounded(
            dc,
            rect(420, 565, 420, 34, scale),
            INPUT,
            OUTLINE,
            sc(12, scale),
        );
    }
    if page == 2 {
        rounded(
            dc,
            rect(234, 284, 606, 34, scale),
            INPUT,
            OUTLINE,
            sc(12, scale),
        );
    }
}
unsafe fn draw_control(d: &DrawItem, p: Option<&Panel>) {
    let s = p.map(|p| p.scale).unwrap_or(1.0);
    let font = SendMessageW(d.hwnd_item, WM_GETFONT, 0, 0) as HFONT;
    if d.ctl_type == DRAW_BUTTON {
        let r = d.rc_item;
        let active = p.is_some_and(|p| d.ctl_id as usize == CAPTURE && p.capture_active());
        let nav_id = d.ctl_id as usize;
        let nav = (NAV_FIRST..NAV_FIRST + 4).contains(&nav_id);
        let nav_selected = nav && p.is_some_and(|p| p.page.get() == nav_id - NAV_FIRST);
        let (bg, border) = if nav_selected {
            (NAV_ACTIVE, 0x707f48)
        } else if nav {
            (SIDEBAR, SIDEBAR)
        } else if active {
            (BTN_ACTIVE, 0x4444ef)
        } else if d.ctl_id as usize == APPLY {
            (BTN_PRIMARY, BTN_PRIMARY)
        } else if d.ctl_id as usize == UNINSTALL {
            (0x1a162a, 0x1d1d7f)
        } else if d.item_state & DRAW_SELECTED != 0 {
            (BTN_FOCUS, 0x707f48)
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
        let color = if d.ctl_id as usize == APPLY {
            INPUT
        } else if nav_selected {
            SECTION
        } else if d.item_state & DRAW_DISABLED != 0 {
            SUBTLE
        } else if d.ctl_id as usize == UNINSTALL {
            0xa5a5fc
        } else {
            TEXT
        };
        let mut labelr = r;
        if nav {
            labelr.left += sc(14, s);
            if nav_selected {
                rounded(
                    d.hdc,
                    RECT {
                        left: r.left + sc(3, s),
                        top: r.top + sc(10, s),
                        right: r.left + sc(6, s),
                        bottom: r.bottom - sc(10, s),
                    },
                    SECTION,
                    SECTION,
                    sc(3, s),
                );
            }
        }
        text_in(
            d.hdc,
            &window_text(d.hwnd_item),
            labelr,
            font,
            color,
            (if nav { DT_LEFT } else { DT_CENTER })
                | DT_VCENTER
                | DT_SINGLELINE
                | DT_END_ELLIPSIS
                | DT_NOPREFIX,
        );
        if d.item_state & DRAW_FOCUS != 0 {
            let mut f = r;
            InflateRect(&mut f, -3, -3);
            DrawFocusRect(d.hdc, &f);
        }
    } else if d.ctl_type == DRAW_LIST {
        let r = d.rc_item;
        let selected = d.item_state & DRAW_SELECTED != 0;
        let b = CreateSolidBrush(if selected { NAV_ACTIVE } else { INPUT });
        FillRect(d.hdc, &r, b);
        DeleteObject(b);
        if let Some(p) = p {
            let rows = p.history_rows.borrow();
            if let Some((phrase, meta)) = rows.get(d.item_id as usize) {
                let mut top = r;
                top.left += sc(12, s);
                top.right -= sc(10, s);
                top.top += sc(4, s);
                top.bottom = top.top + sc(18, s);
                text_in(
                    d.hdc,
                    meta,
                    top,
                    p.small_font,
                    SUBTLE,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
                let mut bottom = r;
                bottom.left = top.left;
                bottom.right = top.right;
                bottom.top = top.bottom;
                bottom.bottom -= sc(4, s);
                let phrase = phrase
                    .chars()
                    .map(|c| if c.is_control() { ' ' } else { c })
                    .collect::<String>();
                text_in(
                    d.hdc,
                    &phrase,
                    bottom,
                    p.font,
                    TEXT,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS | DT_NOPREFIX,
                );
            } else {
                let mut r = r;
                r.left += sc(12, s);
                text_in(
                    d.hdc,
                    tr(p.russian.get(), "No saved phrases", "Нет сохранённых фраз"),
                    r,
                    p.font,
                    SUBTLE,
                    DT_LEFT | DT_VCENTER | DT_SINGLELINE | DT_NOPREFIX,
                );
            }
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
            rounded(d.hdc, r, INPUT, OUTLINE, sc(12, s));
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
            rounded(d.hdc, r, INPUT, OUTLINE, sc(10, s));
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
fn copy_phrase(hwnd: HWND, phrase: &str) -> Result<(), String> {
    if phrase.is_empty() {
        return Err("No phrase available".into());
    }
    unsafe {
        let units = wide(phrase);
        let len = units.len() * 2;
        let mem = GlobalAlloc(GMEM_MOVEABLE, len);
        if mem.is_null() {
            return Err("Clipboard allocation failed".into());
        }
        let ptr = GlobalLock(mem);
        if ptr.is_null() {
            GlobalFree(mem);
            return Err("Clipboard allocation lock failed".into());
        }
        std::ptr::copy_nonoverlapping(units.as_ptr().cast::<u8>(), ptr.cast::<u8>(), len);
        GlobalUnlock(mem);
        if OpenClipboard(hwnd) == 0 {
            GlobalFree(mem);
            return Err("Clipboard is busy".into());
        }
        let result = EmptyClipboard() != 0 && SetClipboardData(13, mem as isize) != 0;
        CloseClipboard();
        if result {
            Ok(())
        } else {
            GlobalFree(mem);
            Err("Could not copy phrase".into())
        }
    }
}
fn edit_profiles(hwnd: HWND, state: &State) -> Result<(), String> {
    use std::io::Write;
    let base = state
        .settings_path
        .parent()
        .ok_or("Missing settings directory")?;
    std::fs::create_dir_all(base).map_err(|e| e.to_string())?;
    let path = base.join("profiles.txt");
    match std::fs::OpenOptions::new()
        .create_new(true)
        .write(true)
        .open(&path)
    {
        Ok(mut f) => f
            .write_all(
                b"# SMART local profiles; remove # to enable a sample rule.
# [global]
# lmu => LMU
# gt 3 => GT3
# moza => MOZA
# [notepad.exe]
# words => replacement
",
            )
            .map_err(|e| e.to_string())?,
        Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => {}
        Err(e) => return Err(e.to_string()),
    }
    let path = path.to_string_lossy();
    unsafe {
        if ShellExecuteW(
            hwnd,
            wide("open").as_ptr(),
            wide(&path).as_ptr(),
            null(),
            null(),
            SW_SHOWNORMAL,
        ) <= 32
        {
            return Err("Could not open profiles.txt".into());
        }
    }
    Ok(())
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
            if m.ctl_type == DRAW_LIST {
                m.item_height = sc(50, panel.map(|p| p.scale).unwrap_or(1.0)) as u32;
                return 1;
            }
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
                } else if h == p.history_status {
                    (SUBTLE, CARD, p.card_brush)
                } else if h == p.prompt || h == p.history_search {
                    (TEXT, INPUT, p.input_brush)
                } else if h == p.prompt_disabled {
                    (SUBTLE, INPUT, p.input_brush)
                } else if msg == WM_CTLCOLORLISTBOX || msg == WM_CTLCOLOREDIT {
                    (TEXT, INPUT, p.input_brush)
                } else {
                    match role {
                        Some(LabelRole::Title) => (TEXT, BG, p.bg_brush),
                        Some(LabelRole::Version) | Some(LabelRole::SideSubtle) => {
                            (SUBTLE, SIDEBAR, p.side_brush)
                        }
                        Some(LabelRole::SideBrand) => (SECTION, SIDEBAR, p.side_brush),
                        Some(LabelRole::PageSubtitle) => (SUBTLE, BG, p.bg_brush),
                        Some(LabelRole::Section) => (SECTION, CARD, p.card_brush),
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
            if id == HISTORY_SEARCH && notification == 0x0300 {
                // EN_CHANGE
                if let Some(p) = panel {
                    p.refresh_history(&(*ptr).history);
                }
                return 0;
            }
            if id == MODEL && notification == CBN_SELCHANGE as usize {
                if let Some(p) = panel {
                    p.select_model();
                }
                return 0;
            }
            if notification != BN_CLICKED as usize {
                return DefWindowProcW(hwnd, msg, wp, lp);
            }
            if (NAV_FIRST..NAV_FIRST + 4).contains(&id) {
                if let Some(p) = panel {
                    p.show_page(id - NAV_FIRST);
                    if p.history_visible() {
                        p.refresh_history(&(*ptr).history);
                    }
                }
                return 0;
            }
            if (PRESET_FIRST..PRESET_FIRST + 6).contains(&id) {
                if let Some(p) = panel {
                    p.set_preset(id - PRESET_FIRST);
                }
                return 0;
            }
            match id {
                HISTORY_REFRESH => {
                    if let Some(p) = panel {
                        p.refresh_history(&(*ptr).history);
                    }
                }
                HISTORY_COPY | HISTORY_LAST => {
                    if let Some(p) = panel {
                        let text = if id == HISTORY_LAST {
                            (*ptr).history.recent().map(str::to_string)
                        } else {
                            p.selected_history()
                        };
                        if let Some(text) = text {
                            let result = copy_phrase(hwnd, &text);
                            let ru = p.russian.get();
                            set(
                                p.history_status,
                                &match result {
                                    Ok(()) => {
                                        tr(ru, "Copied to clipboard", "Скопировано в буфер обмена")
                                            .into()
                                    }
                                    Err(e) => e,
                                },
                            );
                        }
                    }
                }
                HISTORY_CLEAR => {
                    if let Some(p) = panel {
                        let ru = p.russian.get();
                        if MessageBoxW(
                            hwnd,
                            wide(tr(
                                ru,
                                "Permanently clear saved phrases and the last phrase?",
                                "Удалить сохранённую историю и последнюю фразу?",
                            ))
                            .as_ptr(),
                            wide("SMART").as_ptr(),
                            MB_YESNO | MB_ICONQUESTION | MB_DEFBUTTON2,
                        ) == IDYES
                        {
                            match (*ptr).history.clear() {
                                Ok(()) => {
                                    p.refresh_history(&(*ptr).history);
                                    set(
                                        p.history_status,
                                        tr(ru, "History cleared", "История очищена"),
                                    );
                                }
                                Err(e) => set(p.history_status, &e.to_string()),
                            }
                        }
                    }
                }
                EDIT_PROFILES => {
                    if let Some(p) = panel {
                        if let Err(e) = edit_profiles(hwnd, &*ptr) {
                            p.set_status(&e);
                        }
                    }
                }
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

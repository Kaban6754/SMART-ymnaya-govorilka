use smart_govorilka::{language_from_layout, Engine};
use std::{
    mem::{size_of, zeroed},
    ptr::null,
    sync::mpsc::{self, Receiver},
    time::{Duration, Instant},
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    Media::Audio::*,
    System::LibraryLoader::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*},
};
const TICK: usize = 1;
const MAX_SAMPLES: usize = 16_000 * 120;
fn wide(s: &str) -> Vec<u16> {
    s.encode_utf16().chain(Some(0)).collect()
}
struct Buffer {
    samples: Box<[i16; 1600]>,
    header: Box<WAVEHDR>,
    prepared: bool,
}
struct Recorder {
    handle: HWAVEIN,
    buffers: Vec<Buffer>,
    samples: Vec<f32>,
    next: usize,
}
impl Recorder {
    fn start() -> Result<Self, String> {
        unsafe {
            let f = WAVEFORMATEX {
                wFormatTag: 1,
                nChannels: 1,
                nSamplesPerSec: 16000,
                nAvgBytesPerSec: 32000,
                nBlockAlign: 2,
                wBitsPerSample: 16,
                cbSize: 0,
            };
            let mut handle = 0;
            let r = waveInOpen(&mut handle, WAVE_MAPPER, &f, 0, 0, 0);
            if r != 0 {
                return Err(format!("Microphone unavailable ({r})"));
            }
            let mut rec = Self {
                handle,
                buffers: Vec::new(),
                samples: Vec::new(),
                next: 0,
            };
            for _ in 0..8 {
                let mut b = Buffer {
                    samples: Box::new([0; 1600]),
                    header: Box::new(zeroed()),
                    prepared: false,
                };
                b.header.lpData = b.samples.as_mut_ptr().cast();
                b.header.dwBufferLength = 3200;
                let r = waveInPrepareHeader(handle, &mut *b.header, size_of::<WAVEHDR>() as u32);
                if r != 0 {
                    return Err(format!("Microphone prepare failed ({r})"));
                }
                b.prepared = true;
                rec.buffers.push(b);
                let r = waveInAddBuffer(
                    handle,
                    &mut *rec.buffers.last_mut().unwrap().header,
                    size_of::<WAVEHDR>() as u32,
                );
                if r != 0 {
                    return Err(format!("Microphone buffer failed ({r})"));
                }
            }
            if waveInStart(handle) != 0 {
                return Err("Cannot start microphone".into());
            }
            Ok(rec)
        }
    }
    fn collect(&mut self, again: bool) {
        unsafe {
            for _ in 0..self.buffers.len() {
                let b = &mut self.buffers[self.next];
                if std::ptr::read_volatile(std::ptr::addr_of!(b.header.dwFlags)) & WHDR_DONE != 0 {
                    let n = (b.header.dwBytesRecorded as usize / 2)
                        .min(b.samples.len())
                        .min(MAX_SAMPLES.saturating_sub(self.samples.len()));
                    self.samples
                        .extend(b.samples[..n].iter().map(|&v| v as f32 / 32768.));
                    if again {
                        waveInAddBuffer(self.handle, &mut *b.header, size_of::<WAVEHDR>() as u32);
                    }
                    self.next = (self.next + 1) % self.buffers.len();
                }
            }
        }
    }
    fn finish(mut self) -> Vec<f32> {
        unsafe {
            waveInReset(self.handle);
        }
        self.collect(false);
        std::mem::take(&mut self.samples)
    }
}
impl Drop for Recorder {
    fn drop(&mut self) {
        unsafe {
            waveInReset(self.handle);
            for b in &mut self.buffers {
                if b.prepared {
                    waveInUnprepareHeader(self.handle, &mut *b.header, size_of::<WAVEHDR>() as u32);
                }
            }
            waveInClose(self.handle);
        }
    }
}
fn insert(target: HWND, text: &str) -> Result<(), String> {
    unsafe {
        if target == 0 || GetForegroundWindow() != target {
            return Err("Focus changed; text not inserted".into());
        }
        if [VK_CONTROL, VK_MENU, VK_SHIFT, VK_LWIN, VK_RWIN]
            .into_iter()
            .any(|k| GetAsyncKeyState(k as i32) < 0)
        {
            return Err("Modifier held; text not inserted".into());
        }
        let mut inputs = Vec::new();
        for unit in text.encode_utf16() {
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
    last_down: bool,
    rec: Option<Recorder>,
    target: HWND,
    lang: &'static str,
    started: Instant,
    waiting: Option<Receiver<Result<(String, String), String>>>,
    message: String,
    hide_at: Option<Instant>,
}
impl State {
    fn status(&self, en: &str, ru: &str) -> String {
        if self.lang == "ru" {
            ru.into()
        } else {
            en.into()
        }
    }
    fn show(&mut self, hwnd: HWND, s: String) {
        self.message = s;
        unsafe {
            ShowWindow(hwnd, SW_SHOWNOACTIVATE);
            InvalidateRect(hwnd, null(), 0);
        }
    }
    fn tick(&mut self, hwnd: HWND) {
        unsafe {
            let down = GetAsyncKeyState(VK_RCONTROL as i32) < 0;
            if down && !self.last_down && self.waiting.is_none() {
                self.target = GetForegroundWindow();
                let thread = GetWindowThreadProcessId(self.target, std::ptr::null_mut());
                self.lang = language_from_layout(GetKeyboardLayout(thread) as usize);
                self.hide_at = None;
                match Recorder::start() {
                    Ok(rec) => {
                        self.rec = Some(rec);
                        self.started = Instant::now();
                        self.show(
                            hwnd,
                            format!(
                                "\u{25cf}  {}   |   {}  0:00",
                                self.lang.to_uppercase(),
                                self.status(
                                    "Listening",
                                    "\u{417}\u{430}\u{43f}\u{438}\u{441}\u{44c}"
                                )
                            ),
                        );
                    }
                    Err(e) => {
                        self.show(hwnd, e);
                        self.hide_at = Some(Instant::now() + Duration::from_secs(5));
                    }
                }
            }
            let mut finished = false;
            if let Some(rec) = self.rec.as_mut() {
                rec.collect(true);
                let secs = self.started.elapsed().as_secs();
                finished = secs >= 120 || !down;
                self.message = format!(
                    "\u{25cf} {}   |   {}  {}:{:02}",
                    self.lang.to_uppercase(),
                    self.status("Listening", "\u{417}\u{430}\u{43f}\u{438}\u{441}\u{44c}"),
                    secs / 60,
                    secs % 60
                );
                InvalidateRect(hwnd, null(), 0);
            }
            if finished {
                let samples = self.rec.take().unwrap().finish();
                if samples.len() < 1600 {
                    ShowWindow(hwnd, SW_HIDE);
                } else {
                    let (tx, rx) = mpsc::channel();
                    let engine = self.engine.clone();
                    let lang = self.lang;
                    self.waiting = Some(rx);
                    self.show(
                        hwnd,
                        format!("\u{25cc}  {}   |   {}", lang.to_uppercase(), self.status("Recognizing...", "\u{420}\u{430}\u{441}\u{43f}\u{43e}\u{437}\u{43d}\u{430}\u{432}\u{430}\u{43d}\u{438}\u{435}...")),
                    );
                    std::thread::spawn(move || {
                        let _ = tx.send(engine.transcribe(&samples, lang));
                    });
                }
            }
            if !down {
                if let Some(r) = self.waiting.as_ref() {
                    match r.try_recv() {
                        Ok(result) => {
                            self.waiting = None;
                            match result.and_then(|(_, text)| insert(self.target, &text)) {
                                Ok(()) => {
                                    ShowWindow(hwnd, SW_HIDE);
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
            if self.hide_at.is_some_and(|t| Instant::now() > t) {
                ShowWindow(hwnd, SW_HIDE);
                self.hide_at = None;
            }
            self.last_down = down;
        }
    }
}
unsafe extern "system" fn proc(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    let ptr = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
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
            let brush = CreateSolidBrush(0x282421);
            FillRect(dc, &rect, brush);
            DeleteObject(brush);
            SetBkMode(dc, TRANSPARENT as i32);
            SetTextColor(dc, 0xe8e8e8);
            let title = if ptr.is_null() {
                "SMART"
            } else {
                &(*ptr).message
            };
            let s = wide(title);
            DrawTextW(
                dc,
                s.as_ptr(),
                (s.len() - 1) as i32,
                &mut rect,
                DT_CENTER | DT_VCENTER | DT_SINGLELINE | DT_END_ELLIPSIS,
            );
            EndPaint(hwnd, &ps);
            0
        }
        WM_MOUSEACTIVATE => MA_NOACTIVATE as LRESULT,
        WM_DESTROY => {
            KillTimer(hwnd, TICK);
            PostQuitMessage(0);
            0
        }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
pub fn run(engine: Engine) -> Result<(), String> {
    unsafe {
        let instance = GetModuleHandleW(null());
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
        let w = 360;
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
        let mut state = Box::new(State {
            engine,
            last_down: false,
            rec: None,
            target: 0,
            lang: "en",
            started: Instant::now(),
            waiting: None,
            message: "SMART".into(),
            hide_at: None,
        });
        SetWindowLongPtrW(hwnd, GWLP_USERDATA, (&mut *state as *mut State) as isize);
        if SetTimer(hwnd, TICK, 20, None) == 0 {
            DestroyWindow(hwnd);
            return Err("Cannot start hotkey polling".into());
        }
        println!("SMART running. Hold Right Ctrl to dictate; close this console to quit.");
        let mut msg: MSG = zeroed();
        while GetMessageW(&mut msg, 0, 0, 0) > 0 {
            TranslateMessage(&msg);
            DispatchMessageW(&msg);
        }
        Ok(())
    }
}

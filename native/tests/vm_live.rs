#![cfg(windows)]
// This test is intentionally opt-in and only runs on a disposable CI VM.
use std::{fs, path::{Path, PathBuf}, process::{Child, Command}, ptr::null,
    mem::{size_of, zeroed}, thread, time::{Duration, Instant}};
use windows_sys::Win32::{Foundation::*, Media::Audio::*, System::LibraryLoader::*,
    UI::{Input::KeyboardAndMouse::*, WindowsAndMessaging::*}};
use smart_govorilka::parse_wav;
#[path = "../src/microphone.rs"]
mod microphone;
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
fn name(s: &[u16]) -> String { String::from_utf16_lossy(&s[..s.iter().position(|&x| x == 0).unwrap_or(s.len())]) }
unsafe fn pump() {
    let mut m: MSG = zeroed();
    while PeekMessageW(&mut m, 0, 0, 0, PM_REMOVE) != 0 { TranslateMessage(&m); DispatchMessageW(&m); }
}
unsafe fn wait_for(t: Duration, mut f: impl FnMut() -> bool) -> bool {
    let end = Instant::now()+t;
    loop { pump(); if f() { return true; } if Instant::now() >= end { return false; } thread::sleep(Duration::from_millis(15)); }
}
unsafe fn edit_text(hwnd: HWND) -> String {
    let mut b=[0u16;4096]; let n=GetWindowTextW(hwnd,b.as_mut_ptr(),b.len() as i32);
    String::from_utf16_lossy(&b[..n.max(0) as usize])
}
unsafe fn key(hwnd: HWND, vk: u16, up: bool) {
    // All keyboard input only on our own foreground window, except key-up cleanup.
    if !up { assert_eq!(GetForegroundWindow(),hwnd,"test target lost focus"); }
    let i=INPUT { r#type:INPUT_KEYBOARD, Anonymous: INPUT_0 {ki: KEYBDINPUT{wVk:vk,wScan:0,dwFlags:(if up {KEYEVENTF_KEYUP} else {0}) | (if vk==VK_RCONTROL {KEYEVENTF_EXTENDEDKEY} else {0}),time:0,dwExtraInfo:0}}};
    assert_eq!(SendInput(1,&i,size_of::<INPUT>() as i32),1);
}
struct App(Child);
impl Drop for App { fn drop(&mut self) { let _=self.0.kill(); let _=self.0.wait(); } }
struct Window(HWND);
impl Drop for Window { fn drop(&mut self) { unsafe { DestroyWindow(self.0); } } }
unsafe fn devices() -> (u32,u32) {
    let mut capture=None; let mut play=None;
    for id in 0..waveInGetNumDevs() {
        let mut c: WAVEINCAPSW=zeroed();
        if waveInGetDevCapsW(id as usize,&mut c,size_of::<WAVEINCAPSW>() as u32)==0 {
            let arr=c.szPname; let n=name(&arr); eprintln!("input {id}: {n}");
            if n.to_ascii_lowercase().contains("cable output") { capture=Some(id); }
        }
    }
    for id in 0..waveOutGetNumDevs() {
        let mut c: WAVEOUTCAPSW=zeroed();
        if waveOutGetDevCapsW(id as usize,&mut c,size_of::<WAVEOUTCAPSW>() as u32)==0 {
            let arr=c.szPname; let n=name(&arr); eprintln!("output {id}: {n}");
            let nl=n.to_ascii_lowercase(); if (nl.contains("cable input") && !nl.contains("16ch")) || (nl.contains("speakers") && nl.contains("vb-audio")) { play=Some(id); }
        }
    }
    (capture.expect("no VB-CABLE capture endpoint"),play.expect("no VB-CABLE playback endpoint"))
}
unsafe fn play_fixture(device:u32, wav:&Path, gain:f32) {
    let src=parse_wav(&fs::read(wav).unwrap()).unwrap();
    // 48 kHz stereo PCM with lead and tail silence. Through actual WinMM driver.
    let mut pcm=vec![0i16; 48_000];
    for x in src { let v=(x*gain*32767.).clamp(-32767.,32767.) as i16; pcm.extend_from_slice(&[v;6]); }
    pcm.resize(pcm.len()+96_000,0);
    let wave=WAVEFORMATEX {wFormatTag:1,nChannels:2,nSamplesPerSec:48000,nAvgBytesPerSec:192000,nBlockAlign:4,wBitsPerSample:16,cbSize:0};
    let mut h=0;
    assert_eq!(waveOutOpen(&mut h,device,&wave,0,0,0),0,"waveOutOpen failed");
    let mut hdr:WAVEHDR=zeroed(); hdr.lpData=pcm.as_mut_ptr().cast(); hdr.dwBufferLength=(pcm.len()*2) as u32;
    assert_eq!(waveOutPrepareHeader(h,&mut hdr,size_of::<WAVEHDR>() as u32),0);
    assert_eq!(waveOutWrite(h,&mut hdr,size_of::<WAVEHDR>() as u32),0);
    let done=wait_for(Duration::from_secs(30),|| std::ptr::read_volatile(std::ptr::addr_of!(hdr.dwFlags)) & WHDR_DONE != 0);
    waveOutReset(h);
    assert_eq!(waveOutUnprepareHeader(h,&mut hdr,size_of::<WAVEHDR>() as u32),0);
    waveOutClose(h);
    assert!(done,"audio playback timed out");
}
fn report(p:&Path) -> String { fs::read_to_string(p).unwrap_or_default() }
#[test]
#[ignore]
fn live_gui_roundtrip() {
    assert_eq!(std::env::var("SMART_VM_QA").as_deref(),Ok("1"));
    let app=PathBuf::from(std::env::var_os("SMART_VM_EXE").unwrap());
    let ru=PathBuf::from(std::env::var_os("SMART_VM_RU").unwrap());
    let en=PathBuf::from(std::env::var_os("SMART_VM_EN").unwrap());
    let home=PathBuf::from(std::env::var_os("SMART_VM_HOME").unwrap());
    let settings=home.join("SMART-Govorilka-Rust-1.5-Dev"); fs::create_dir_all(&settings).unwrap();
    let diag=settings.join("last-dictation.txt");
    unsafe {
        let (mic,play)=devices();
        let fmt=WAVEFORMATEX {wFormatTag:1,nChannels:2,nSamplesPerSec:48000,nAvgBytesPerSec:192000,nBlockAlign:4,wBitsPerSample:16,cbSize:0};
        let mut oh=0; let oc=waveOutOpen(&mut oh,play,&fmt,0,0,0);
        eprintln!("standalone output open: {oc}");
        if oc==0 {waveOutClose(oh);}
        for device in [mic, u32::MAX] {
            eprintln!("format probe device {device}: {:?}",microphone::probe_formats(device));
            match microphone::Recorder::start(device) {
                Ok(mut r) => {
                    let until=Instant::now()+Duration::from_secs(1);
                    while Instant::now()<until { r.collect(true).unwrap(); thread::sleep(Duration::from_millis(20)); }
                    let samples=r.try_finish().unwrap();
                    eprintln!("standalone mic {device}: {} samples",samples.len());
                }
                Err(e)=>eprintln!("standalone mic {device}: {e}")
            }
        }
        let hwnd=CreateWindowExW(0,wide("EDIT").as_ptr(),wide("").as_ptr(),WS_POPUP|WS_VISIBLE|WS_BORDER|ES_MULTILINE as u32,100,100,600,200,0,0,GetModuleHandleW(null()),null());
        assert_ne!(hwnd,0); let _w=Window(hwnd);
        ShowWindow(hwnd,SW_SHOWNORMAL); SetForegroundWindow(hwnd); SetFocus(hwnd);
        for (binding,vk) in [(5,VK_F7),(0,VK_RCONTROL)] {
            fs::write(settings.join("settings.ini"),format!("hotkey={binding}\ncustom_key={VK_F7}\ncustom_mods=0\nlanguage=0\nmicrophone={mic}\nshow_on_start=0\nalways_pill=1\nbeeps=0\nbackend=0\n")).unwrap();
            let mut child=App(Command::new(&app).env("LOCALAPPDATA",&home).env_remove("SMART_NATIVE_HOME").spawn().unwrap());
            assert!(wait_for(Duration::from_secs(15),|| FindWindowW(wide("SmartGovorilkaOverlay150Dev").as_ptr(),null())!=0),"app did not open");
            SetForegroundWindow(hwnd); SetFocus(hwnd);
            assert!(wait_for(Duration::from_secs(3),||GetForegroundWindow()==hwnd && GetFocus()==hwnd),"cannot focus test edit");
            wait_for(Duration::from_millis(600),||false);
            for (file,layout,lang,expected,gain) in [(&ru,"00000419","ru","Родион",1.0),(&en,"00000409","en","country",1.0),(&ru,"00000419","ru","Родион",0.03)] {
                let hkl=LoadKeyboardLayoutW(wide(layout).as_ptr(),KLF_ACTIVATE);
                assert_ne!(hkl,0,"layout {layout} unavailable");
                ActivateKeyboardLayout(hkl,0);
                assert_eq!(GetKeyboardLayout(0) as usize & 0x3ff, if lang=="ru" {0x19} else {9});
                SetWindowTextW(hwnd,wide("").as_ptr());
                let _=fs::remove_file(&diag);
                key(hwnd,vk,false);
                let started=wait_for(Duration::from_secs(4),||report(&diag).contains("outcome=recording"));
                if !started { key(hwnd,vk,true); panic!("recording did not start: {}",report(&diag)); }
                play_fixture(play,file,gain);
                key(hwnd,vk,true);
                let inserted=wait_for(Duration::from_secs(30),||report(&diag).contains("outcome=recognized_inserted") && edit_text(hwnd).to_lowercase().contains(&expected.to_lowercase()));
                eprintln!("binding={binding}, language={lang}, gain={gain}: {}\nrecognized={}",report(&diag),edit_text(hwnd));
                assert!(inserted,"end-to-end recognition/insertion failed");
                assert!(report(&diag).contains(&format!("language={lang}")));
                wait_for(Duration::from_millis(400),||false);
            }
            // Escape while recording must discard it and never insert text.
            SetWindowTextW(hwnd,wide("").as_ptr());
            let _=fs::remove_file(&diag); key(hwnd,vk,false);
            let started=wait_for(Duration::from_secs(4),||report(&diag).contains("outcome=recording"));
            if !started { key(hwnd,vk,true); panic!("cancel case did not start"); }
            key(hwnd,VK_ESCAPE,false);
            // Ctrl+Esc is a Windows system shortcut (Start menu), so target_changed
            // is also a correct safe cancellation for the default Ctrl binding.
            let cancelled=wait_for(Duration::from_secs(3),|| {
                let r=report(&diag);
                r.contains("outcome=escape_cancelled") || (binding==0 && r.contains("outcome=target_changed"))
            });
            key(hwnd,VK_ESCAPE,true); key(hwnd,vk,true);
            wait_for(Duration::from_millis(400),||false);
            eprintln!("cancel binding {binding}: {}",report(&diag));
            assert!(cancelled,"cancel did not report a safe outcome: {}",report(&diag));
            assert!(edit_text(hwnd).is_empty(),"cancel inserted text");
            println!("binding {binding}: cancellation passed");
            child.0.kill().unwrap(); child.0.wait().unwrap();
            assert!(wait_for(Duration::from_secs(5),||FindWindowW(wide("SmartGovorilkaOverlay150Dev").as_ptr(),null())==0));
        }
    }
}

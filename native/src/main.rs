#![cfg_attr(windows, windows_subsystem = "windows")]
use smart_govorilka::Engine;
use std::path::PathBuf;
#[cfg(windows)]
mod config;
#[cfg(windows)]
mod desktop;
#[cfg(windows)]
mod history;
#[cfg(windows)]
mod profiles;
#[cfg(windows)]
mod target_app;
fn run() -> Result<(), String> {
    let base = std::env::var_os("SMART_NATIVE_HOME")
        .map(PathBuf::from)
        .unwrap_or(
            std::env::current_exe()
                .map_err(|e| e.to_string())?
                .parent()
                .ok_or("Missing app directory")?
                .to_path_buf(),
        );
    let engine = Engine::from_base(&base);
    #[cfg(windows)]
    {
        desktop::run(engine, &base, std::env::args().any(|a| a == "--self-test"))
    }
    #[cfg(not(windows))]
    {
        Err("Desktop client requires Windows".into())
    }
}
fn main() {
    if let Err(e) = run() {
        #[cfg(windows)]
        {
            let msg: Vec<u16> = e.encode_utf16().chain(Some(0)).collect();
            let title: Vec<u16> = "SMART".encode_utf16().chain(Some(0)).collect();
            if !std::env::args().any(|a| a == "--self-test") {
                unsafe {
                    windows_sys::Win32::UI::WindowsAndMessaging::MessageBoxW(
                        0,
                        msg.as_ptr(),
                        title.as_ptr(),
                        windows_sys::Win32::UI::WindowsAndMessaging::MB_ICONERROR,
                    );
                }
            }
        }
        eprintln!("{e}");
        std::process::exit(1)
    }
}

use smart_govorilka::{parse_wav, Engine};
use std::path::PathBuf;
#[cfg(windows)]
mod desktop;
fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next().unwrap_or_default();
    let base = std::env::var_os("SMART_NATIVE_HOME")
        .map(PathBuf::from)
        .unwrap_or_else(|| {
            std::env::current_exe()
                .unwrap()
                .parent()
                .unwrap()
                .to_path_buf()
        });
    let engine = Engine::from_base(&base);
    if first == "--transcribe" {
        let path = args
            .next()
            .ok_or("Usage: smart-govorilka --transcribe FILE.wav [language]")?;
        let language = args
            .next()
            .unwrap_or("auto".into())
            .into_string()
            .map_err(|_| "Invalid language")?;
        let audio = parse_wav(&std::fs::read(path).map_err(|e| e.to_string())?)?;
        let (lang, text) = engine.transcribe(&audio, &language)?;
        println!("{lang}\n{text}");
        return Ok(());
    }
    if first == "--help" {
        println!("SMART native 1.5.0 development preview\nHold Right Ctrl to dictate; release to insert.\n--transcribe FILE.wav [en|ru|uk|auto]\nSMART_NATIVE_HOME sets the asset root.");
        return Ok(());
    }
    if !first.is_empty() {
        return Err("Unknown argument; try --help".into());
    }
    #[cfg(windows)]
    {
        desktop::run(engine)
    }
    #[cfg(not(windows))]
    {
        Err("Desktop client requires Windows".into())
    }
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1)
    }
}

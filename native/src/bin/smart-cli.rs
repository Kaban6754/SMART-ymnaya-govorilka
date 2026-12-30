use smart_govorilka::{parse_wav, Engine};
use std::path::PathBuf;
fn run() -> Result<(), String> {
    let mut args = std::env::args_os().skip(1);
    let first = args.next().unwrap_or_default();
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
    if first == "--transcribe" {
        let path = args
            .next()
            .ok_or("Usage: SMART-cli --transcribe FILE.wav [language]")?;
        let lang = args
            .next()
            .unwrap_or("auto".into())
            .into_string()
            .map_err(|_| "Invalid language")?;
        let audio = parse_wav(&std::fs::read(path).map_err(|e| e.to_string())?)?;
        let (lang, text) = engine.transcribe(&audio, &lang)?;
        println!("{lang}\n{text}");
        return Ok(());
    }
    if first == "--help" || first.is_empty() {
        println!("SMART 1.5.0 DEV Rust CLI\n--transcribe FILE.wav [en|ru|uk|auto]\nSMART_NATIVE_HOME sets the asset root. Run SMART.exe for the desktop UI.");
        return Ok(());
    }
    Err("Unknown argument; try --help".into())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{e}");
        std::process::exit(1);
    }
}

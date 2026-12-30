// Standalone adapter for Telegram TinyASR; stdout protocol: language then text.
// Build against the pinned upstream, not linked to the Python application.
use std::{env, fs, path::Path};
fn run() -> Result<(), String> {
    let a: Vec<String> = env::args().skip(1).collect();
    if a.len() == 1 && a[0] == "--version" {
        println!("smart-tinyasr protocol=1 upstream-api={}", tinyasr::version());
        return Ok(());
    }
    if a.len() != 5 {
        return Err("Usage: smart_tinyasr MODEL VAD LID LANGUAGE AUDIO_F32".into());
    }
    let bytes = fs::read(&a[4]).map_err(|e| e.to_string())?;
    if bytes.len() % 4 != 0 { return Err("Invalid float32 audio".into()); }
    let audio: Vec<f32> = bytes.chunks_exact(4).map(|p| f32::from_le_bytes(p.try_into().unwrap())).collect();
    if audio.iter().any(|v| !v.is_finite()) { return Err("Non-finite audio".into()); }
    let mut m = tinyasr::Models::load_file(&a[0], &a[1]).map_err(str::to_string)?;
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(1).min(4);
    m.set_threads(threads);
    let lang = match a[3].as_str() {
        "ru" | "en" | "uk" => a[3].clone(),
        "ru_en" | "auto" | "auto_all" => {
            let mut lid = tinyasr::lid::Model::from_file(Path::new(&a[2])).map_err(str::to_string)?;
            lid.set_threads(threads);
            // Audio has already been trimmed by SMART's VAD.
            let choices = if a[3] == "ru_en" { vec!["en", "ru"] } else { vec!["en", "ru", "uk"] };
            lid.detect(&audio, &choices).ok_or("Language detection failed")?.0
        },
        _ => return Err(format!("Unsupported language for TinyASR: {}", a[3])),
    };
    let mut t = tinyasr::Transcription::new(&m, &lang, tinyasr::DEFAULT_BEAM)?;
    t.push(&audio);
    t.finish();
    let mut text = String::new();
    for piece in t {
        for word in piece {
            if !word.join && !text.is_empty() { text.push(' '); }
            text.push_str(&word.text);
        }
    }
    println!("{}\n{}", lang, text.trim());
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{}", e);
        std::process::exit(1);
    }
}

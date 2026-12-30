// Standalone adapter for Telegram TinyASR; stdout protocol: language then text.
// Build against the pinned upstream, not linked to the desktop application.
use std::{env, fs, path::Path};
const MAX_SAMPLES: usize = 16_000 * 600;

fn run() -> Result<(), String> {
    let a: Vec<_> = env::args_os().skip(1).collect();
    if a.len() == 1 && a[0] == "--version" {
        println!(
            "smart-tinyasr protocol=1 upstream-api={}",
            tinyasr::version()
        );
        return Ok(());
    }
    if a.len() != 5 {
        return Err("Usage: smart_tinyasr MODEL VAD LID LANGUAGE AUDIO_F32".into());
    }
    let mode = a[3].to_str().ok_or("Invalid language encoding")?;
    if !matches!(mode, "ru" | "en" | "uk" | "ru_en" | "auto" | "auto_all") {
        return Err(format!("Unsupported language for TinyASR: {mode}"));
    }
    let audio_path = Path::new(&a[4]);
    let size = fs::metadata(audio_path)
        .map_err(|e| format!("Audio: {e}"))?
        .len();
    if size == 0 || size % 4 != 0 || size > (MAX_SAMPLES * 4) as u64 {
        return Err("Invalid float32 audio size (maximum 10 minutes)".into());
    }
    let bytes = fs::read(audio_path).map_err(|e| format!("Audio: {e}"))?;
    if bytes.len() as u64 != size {
        return Err("Audio changed while reading".into());
    }
    let audio: Vec<f32> = bytes
        .chunks_exact(4)
        .map(|p| f32::from_le_bytes(p.try_into().unwrap()))
        .collect();
    if audio.iter().any(|v| !v.is_finite() || v.abs() > 1.) {
        return Err("Invalid audio sample (expected finite value from -1 to 1)".into());
    }
    let threads = std::thread::available_parallelism()
        .map(|n| n.get())
        .unwrap_or(1)
        .min(4);
    let lang = match mode {
        "ru" | "en" | "uk" => mode.to_string(),
        _ => {
            let mut lid = tinyasr::lid::Model::from_file(Path::new(&a[2]))
                .map_err(|e| format!("TinyLID: {e}"))?;
            lid.set_threads(threads);
            let vad = fs::read(&a[1]).map_err(|e| format!("VAD: {e}"))?;
            lid.set_vad(&vad).map_err(|e| format!("TinyLID VAD: {e}"))?;
            let choices = if mode == "ru_en" {
                vec!["en", "ru"]
            } else {
                vec!["en", "ru", "uk"]
            };
            let Some((detected, _)) = lid.detect(&audio, &choices) else {
                // No speech detected: present an empty transcript, not a fatal error.
                println!("ru\n");
                return Ok(());
            };
            detected
        }
    };
    let mut m = tinyasr::Models::load_file(Path::new(&a[0]), Path::new(&a[1]))
        .map_err(|e| format!("TinyASR models: {e}"))?;
    m.set_threads(threads);
    let mut t = tinyasr::Transcription::new(&m, &lang, tinyasr::DEFAULT_BEAM)?;
    t.push(&audio);
    t.finish();
    let mut text = String::new();
    for piece in t {
        for word in piece {
            if !word.join && !text.is_empty() {
                text.push(' ');
            }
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

// Standalone adapter for Telegram TinyASR; stdout protocol: language then text.
// Protocol 2 also supports a single local parent over framed stdin/stdout pipes.
// No listener, temporary audio, or transcription logs are required by the worker.
use std::{
    env, fs,
    io::{self, Read, Write},
    path::{Path, PathBuf},
};
const MAX_SAMPLES: usize = 16_000 * 600;
const MAX_RESPONSE: usize = 2 * 1024 * 1024;
const MODES: [&str; 6] = ["ru", "en", "uk", "ru_en", "auto", "auto_all"];

struct Recognizer {
    models: tinyasr::Models,
    lid: Option<tinyasr::lid::Model>,
    vad_path: PathBuf,
    lid_path: PathBuf,
    threads: usize,
}
impl Recognizer {
    fn open(model: &Path, vad: &Path, lid: &Path) -> Result<Self, String> {
        let threads = std::thread::available_parallelism()
            .map(|n| n.get())
            .unwrap_or(1)
            .min(4);
        let mut models =
            tinyasr::Models::load_file(model, vad).map_err(|e| format!("TinyASR models: {e}"))?;
        models.set_threads(threads);
        Ok(Self {
            models,
            lid: None,
            vad_path: vad.into(),
            lid_path: lid.into(),
            threads,
        })
    }
    fn recognize(&mut self, audio: &[f32], mode: &str) -> Result<String, String> {
        if !MODES.contains(&mode) {
            return Err("Unsupported language".into());
        }
        if audio.is_empty()
            || audio.len() > MAX_SAMPLES
            || audio.iter().any(|v| !v.is_finite() || v.abs() > 1.)
        {
            return Err("Invalid audio samples".into());
        }
        let lang = match mode {
            "ru" | "en" | "uk" => mode.to_string(),
            _ => {
                if self.lid.is_none() {
                    let mut lid = tinyasr::lid::Model::from_file(&self.lid_path)
                        .map_err(|e| format!("TinyLID: {e}"))?;
                    lid.set_threads(self.threads);
                    let vad = fs::read(&self.vad_path).map_err(|e| format!("VAD: {e}"))?;
                    lid.set_vad(&vad).map_err(|e| format!("TinyLID VAD: {e}"))?;
                    self.lid = Some(lid);
                }
                let choices: &[&str] = if mode == "ru_en" {
                    &["en", "ru"]
                } else {
                    &["en", "ru", "uk"]
                };
                let Some((detected, _)) = self.lid.as_ref().unwrap().detect(audio, choices) else {
                    return Ok("ru\n".into());
                };
                detected
            }
        };
        // Construct a completely new transcription per phrase: do not carry
        // decoder, VAD, or text buffers across requests.
        let mut t = tinyasr::Transcription::new(&self.models, &lang, tinyasr::DEFAULT_BEAM)?;
        t.push(audio);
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
        Ok(format!("{}\n{}", lang, text.trim()))
    }
}

fn decode(bytes: &[u8]) -> Result<Vec<f32>, String> {
    if bytes.is_empty() || bytes.len() % 4 != 0 || bytes.len() > MAX_SAMPLES * 4 {
        return Err("Invalid float32 audio size (maximum 10 minutes)".into());
    }
    Ok(bytes
        .chunks_exact(4)
        .map(|p| f32::from_le_bytes(p.try_into().unwrap()))
        .collect())
}

fn worker(model: &Path, vad: &Path, lid: &Path) -> Result<(), String> {
    let mut recognizer = Recognizer::open(model, vad, lid)?;
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    output
        .write_all(b"SMA2")
        .and_then(|_| output.flush())
        .map_err(|e| e.to_string())?;
    loop {
        // EOF on the first byte means the parent closed; truncated frames fail
        // closed instead of blocking for a new request or reusing old samples.
        let mut header = [0u8; 5];
        if input.read(&mut header[..1]).map_err(|e| e.to_string())? == 0 {
            return Ok(());
        }
        input
            .read_exact(&mut header[1..])
            .map_err(|e| e.to_string())?;
        let count = u32::from_le_bytes(header[..4].try_into().unwrap()) as usize;
        let mode = MODES.get(header[4] as usize).ok_or("Invalid worker mode")?;
        if count == 0 || count > MAX_SAMPLES {
            return Err("Invalid worker sample count".into());
        }
        let mut bytes = vec![0u8; count * 4];
        input.read_exact(&mut bytes).map_err(|e| e.to_string())?;
        let audio = decode(&bytes)?;
        drop(bytes);
        let result = recognizer.recognize(&audio, mode);
        drop(audio);
        let (mut status, mut text) = match result {
            Ok(t) => (b'O', t),
            Err(e) => (b'E', e),
        };
        if text.len() + 1 > MAX_RESPONSE {
            status = b'E';
            text = "Oversized recognition response".into();
        }
        output
            .write_all(&((text.len() + 1) as u32).to_le_bytes())
            .and_then(|_| output.write_all(&[status]))
            .and_then(|_| output.write_all(text.as_bytes()))
            .and_then(|_| output.flush())
            .map_err(|e| e.to_string())?;
    }
}

fn run() -> Result<(), String> {
    let a: Vec<_> = env::args_os().skip(1).collect();
    if a.len() == 1 && a[0] == "--version" {
        println!(
            "smart-tinyasr protocol=2 upstream-api={}",
            tinyasr::version()
        );
        return Ok(());
    }
    if a.len() == 4 && a[0] == "--worker" {
        return worker(Path::new(&a[1]), Path::new(&a[2]), Path::new(&a[3]));
    }
    if a.len() != 5 {
        return Err("Usage: smart_tinyasr MODEL VAD LID LANGUAGE AUDIO_F32".into());
    }
    let mode = a[3].to_str().ok_or("Invalid language encoding")?;
    if !MODES.contains(&mode) {
        return Err(format!("Unsupported language for TinyASR: {mode}"));
    }
    let size = fs::metadata(&a[4])
        .map_err(|e| format!("Audio: {e}"))?
        .len();
    if size == 0 || size % 4 != 0 || size > (MAX_SAMPLES * 4) as u64 {
        return Err("Invalid float32 audio size (maximum 10 minutes)".into());
    }
    let bytes = fs::read(&a[4]).map_err(|e| format!("Audio: {e}"))?;
    if bytes.len() as u64 != size {
        return Err("Audio changed while reading".into());
    }
    let audio = decode(&bytes)?;
    println!(
        "{}",
        Recognizer::open(Path::new(&a[0]), Path::new(&a[1]), Path::new(&a[2]))?
            .recognize(&audio, mode)?
    );
    Ok(())
}
fn main() {
    if let Err(e) = run() {
        eprintln!("{}", e);
        std::process::exit(1);
    }
}

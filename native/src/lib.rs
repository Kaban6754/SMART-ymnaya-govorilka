mod persistent;
pub mod whisper;

use std::{
    fs,
    io::{BufWriter, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, AtomicU64, Ordering},
        Arc, Mutex, TryLockError,
    },
    thread,
    time::{Duration, Instant, SystemTime, UNIX_EPOCH},
};

const MAX_SAMPLES: usize = 16_000 * 600;
const MIN_SPEECH_SAMPLES: usize = 3_200;
const MODEL_FILES: [&str; 3] = ["en-ru-uk.tzf", "silero_vad.onnx", "tinylid.bin"];
const MAX_RESPONSE: u64 = 2 * 1024 * 1024;

/// Cancellation owns no process globally. Each worker tests its own flag and
/// kills/waits only the child it spawned. Clones refer to the same attempt.
#[derive(Clone, Debug, Default)]
pub struct CancellationToken(Arc<AtomicBool>);
impl CancellationToken {
    pub fn cancel(&self) {
        self.0.store(true, Ordering::Release);
    }
    pub fn is_cancelled(&self) -> bool {
        self.0.load(Ordering::Acquire)
    }
    pub(crate) fn check(&self) -> Result<(), String> {
        if self.is_cancelled() {
            Err("Recognition cancelled".into())
        } else {
            Ok(())
        }
    }
}

/// Prepare captured speech without changing the system microphone gain.
/// Silence is tested on short AC-energy windows, not the whole recording: a
/// quiet phrase with pauses may otherwise disappear. A bounded, clip-safe
/// gain restores a usable level for the model's own voice activity detector.
fn prepare_speech(samples: &[f32]) -> Option<Vec<f32>> {
    if samples.len() < MIN_SPEECH_SAMPLES {
        return None;
    }
    let mean = samples
        .iter()
        .map(|&x| x.clamp(-1., 1.) as f64)
        .sum::<f64>()
        / samples.len() as f64;
    let centered: Vec<f32> = samples
        .iter()
        .map(|&x| (x.clamp(-1., 1.) as f64 - mean) as f32)
        .collect();
    let mut active_frames = 0;
    let mut max_rms = 0.0f64;
    // 20ms windows, requiring at least 60ms above the input noise floor.
    // Isolated clicks or DC bias must not be interpreted as speech.
    for frame in centered.chunks(320) {
        if frame.len() < 160 {
            continue;
        }
        let local_mean = frame.iter().map(|&x| x as f64).sum::<f64>() / frame.len() as f64;
        let rms = (frame
            .iter()
            .map(|&x| (x as f64 - local_mean).powi(2))
            .sum::<f64>()
            / frame.len() as f64)
            .sqrt();
        if rms >= 0.00015 {
            active_frames += 1;
            max_rms = max_rms.max(rms);
        }
    }
    if active_frames < 3 {
        return None;
    }
    let peak = centered.iter().fold(0.0f32, |p, &x| p.max(x.abs()));
    // Never attenuate normal quiet-to-loud dynamics except to prevent clipping.
    let gain = (0.075 / max_rms).clamp(1.0, 64.0).min(1.0 / peak as f64) as f32;
    Some(
        centered
            .into_iter()
            .map(|x| (x * gain).clamp(-1.0, 1.0))
            .collect(),
    )
}

pub fn language_from_layout(layout: usize) -> &'static str {
    match layout & 0x3ff {
        0x19 => "ru",
        0x22 => "uk",
        _ => "en",
    }
}

pub fn parse_wav(b: &[u8]) -> Result<Vec<f32>, String> {
    if b.len() < 12 || &b[..4] != b"RIFF" || &b[8..12] != b"WAVE" {
        return Err("Not a RIFF WAV".into());
    }
    let declared_end = (u32::from_le_bytes(b[4..8].try_into().unwrap()) as usize)
        .checked_add(8)
        .ok_or("Invalid RIFF size")?;
    if declared_end > b.len() || declared_end < 12 {
        return Err("Truncated RIFF WAV".into());
    }
    let b = &b[..declared_end];
    let mut i = 12;
    let (mut fmt, mut data) = (None, None);
    while i + 8 <= b.len() {
        let n = u32::from_le_bytes(b[i + 4..i + 8].try_into().unwrap()) as usize;
        let end = i
            .checked_add(8)
            .and_then(|v| v.checked_add(n))
            .ok_or("Invalid chunk size")?;
        if end > b.len() {
            return Err("Truncated WAV chunk".into());
        }
        match &b[i..i + 4] {
            b"fmt " if fmt.is_none() => fmt = Some(&b[i + 8..end]),
            b"data" if data.is_none() => data = Some(&b[i + 8..end]),
            _ => {}
        }
        i = end.checked_add(n & 1).ok_or("Invalid WAV padding")?;
        if i > b.len() {
            return Err("Truncated WAV padding".into());
        }
    }
    if i != b.len() {
        return Err("Incomplete WAV chunk header".into());
    }
    let f = fmt.ok_or("Missing format")?;
    let d = data.ok_or("Missing audio")?;
    if f.len() < 16 {
        return Err("Invalid WAV format".into());
    }
    let mut kind = u16::from_le_bytes(f[..2].try_into().unwrap());
    let channels = u16::from_le_bytes(f[2..4].try_into().unwrap()) as usize;
    let rate = u32::from_le_bytes(f[4..8].try_into().unwrap()) as usize;
    let align = u16::from_le_bytes(f[12..14].try_into().unwrap()) as usize;
    let bits = u16::from_le_bytes(f[14..16].try_into().unwrap()) as usize;
    // Windows WAVE_FORMAT_EXTENSIBLE with PCM/IEEE_FLOAT subtype GUID.
    if kind == 0xfffe {
        if f.len() < 40
            || u16::from_le_bytes(f[16..18].try_into().unwrap()) < 22
            || f[26..40] != [0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b, 0x71]
        {
            return Err("Unsupported WAV extensible format".into());
        }
        kind = u16::from_le_bytes(f[24..26].try_into().unwrap());
    }
    if channels == 0
        || channels > 32
        || !(1000..=384000).contains(&rate)
        || !matches!((kind, bits), (1, 8 | 16 | 24 | 32) | (3, 32))
    {
        return Err("WAV must contain PCM8/16/24/32 or float32".into());
    }
    let frame = channels * (bits / 8);
    if align != frame || d.len() % frame != 0 {
        return Err("Incomplete WAV frame".into());
    }
    let frames = d.len() / frame;
    let samples = frames as u128 * 16_000 / rate as u128;
    if samples == 0 {
        return Err("Empty WAV audio".into());
    }
    if samples > MAX_SAMPLES as u128 {
        return Err("Audio must be at most ten minutes".into());
    }
    let sample = |s: &[u8]| match (kind, bits) {
        (1, 8) => (s[0] as f32 - 128.) / 128.,
        (1, 16) => i16::from_le_bytes(s.try_into().unwrap()) as f32 / 32768.,
        (1, 24) => (i32::from_le_bytes([0, s[0], s[1], s[2]]) >> 8) as f32 / 8388608.,
        (1, 32) => i32::from_le_bytes(s.try_into().unwrap()) as f32 / 2147483648.,
        (3, 32) => f32::from_le_bytes(s.try_into().unwrap()),
        _ => unreachable!(),
    };
    let mut mono = Vec::with_capacity(frames);
    for p in d.chunks_exact(frame) {
        let mut sum = 0.0f64;
        for s in p.chunks_exact(bits / 8) {
            let v = sample(s);
            if !v.is_finite() {
                return Err("Invalid WAV sample".into());
            }
            sum += v.clamp(-1., 1.) as f64;
        }
        mono.push((sum / channels as f64) as f32);
    }
    if rate == 16_000 {
        return Ok(mono);
    }
    // Linear resampling; primary microphone path records natively at 16 kHz.
    Ok((0..samples as usize)
        .map(|j| {
            let x = j as f64 * rate as f64 / 16000.;
            let k = x as usize;
            let t = (x - k as f64) as f32;
            mono[k.min(mono.len() - 1)] * (1. - t) + mono[(k + 1).min(mono.len() - 1)] * t
        })
        .collect())
}

#[derive(Clone)]
pub struct Engine {
    pub runtime: PathBuf,
    pub models: PathBuf,
    worker: Arc<Mutex<Option<persistent::Worker>>>,
}
impl Engine {
    pub fn from_base(base: &Path) -> Self {
        Self {
            runtime: base.join("tinyasr_runtime/smart_tinyasr.exe"),
            models: base.join("models"),
            worker: Arc::new(Mutex::new(None)),
        }
    }

    /// Missing or empty assets. Checking the paths does not launch a process.
    pub fn missing_assets(&self) -> Vec<PathBuf> {
        std::iter::once(self.runtime.clone())
            .chain(MODEL_FILES.iter().map(|name| self.models.join(name)))
            .filter(|p| !p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0))
            .collect()
    }

    /// Warm recognition using a private local subprocess. If an old runtime
    /// lacks the worker protocol or crashes, retain the tested cold path.
    /// A cancelled request never falls back, writes text, or reuses its worker.
    pub fn transcribe_cached_cancelable(
        &self,
        samples: &[f32],
        language: &str,
        cancel: &CancellationToken,
    ) -> Result<(String, String), String> {
        cancel.check()?;
        if !matches!(language, "ru" | "en" | "uk" | "auto" | "auto_all" | "ru_en")
            || samples.is_empty()
            || samples.len() > MAX_SAMPLES
            || samples.iter().any(|v| !v.is_finite())
        {
            return self.transcribe_cancelable(samples, language, cancel);
        }
        let Some(prepared) = prepare_speech(samples) else {
            return self.transcribe_cancelable(samples, language, cancel);
        };
        if !self.missing_assets().is_empty() {
            return self.transcribe_cancelable(samples, language, cancel);
        }
        let mut slot = loop {
            cancel.check()?;
            match self.worker.try_lock() {
                Ok(g) => break g,
                Err(TryLockError::WouldBlock) => thread::sleep(Duration::from_millis(20)),
                Err(TryLockError::Poisoned(_)) => {
                    return self.transcribe_cancelable(samples, language, cancel)
                }
            }
        };
        let result = (|| {
            if slot.is_none() {
                *slot = Some(persistent::Worker::start(self, cancel)?);
            }
            slot.as_ref().unwrap().recognize(prepared, language, cancel)
        })();
        if result.is_err() {
            *slot = None;
        }
        drop(slot);
        if let Ok(result) = result {
            cancel.check()?;
            return Ok(result);
        }
        cancel.check()?;
        self.transcribe_cancelable(samples, language, cancel)
    }

    pub fn transcribe(&self, samples: &[f32], language: &str) -> Result<(String, String), String> {
        self.transcribe_cancelable(samples, language, &CancellationToken::default())
    }

    pub fn transcribe_cancelable(
        &self,
        samples: &[f32],
        language: &str,
        cancel: &CancellationToken,
    ) -> Result<(String, String), String> {
        cancel.check()?;
        if !matches!(language, "ru" | "en" | "uk" | "auto" | "auto_all" | "ru_en") {
            return Err("Unsupported language".into());
        }
        if samples.is_empty() || samples.iter().any(|v| !v.is_finite()) {
            return Err("Empty/invalid audio".into());
        }
        if samples.len() > MAX_SAMPLES {
            return Err("Audio must be at most ten minutes".into());
        }
        let Some(samples) = prepare_speech(samples) else {
            return Ok((
                if matches!(language, "ru" | "en" | "uk") {
                    language.into()
                } else {
                    String::new()
                },
                String::new(),
            ));
        };
        cancel.check()?;
        let missing = self.missing_assets();
        if !missing.is_empty() {
            return Err(format!(
                "Missing TinyASR assets: {}",
                missing
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let guard = TempDir::create()?;
        let audio_path = guard.0.join("audio.f32");
        let out_path = guard.0.join("stdout.txt");
        let err_path = guard.0.join("stderr.txt");
        let mut file = BufWriter::with_capacity(
            64 * 1024,
            fs::File::create(&audio_path).map_err(|e| e.to_string())?,
        );
        for values in samples.chunks(16_384) {
            cancel.check()?;
            let bytes: Vec<u8> = values
                .iter()
                .flat_map(|x| x.clamp(-1., 1.).to_le_bytes())
                .collect();
            file.write_all(&bytes).map_err(|e| e.to_string())?;
        }
        file.flush().map_err(|e| e.to_string())?;
        drop(file);
        let mut cmd = Command::new(&self.runtime);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.arg(self.models.join(MODEL_FILES[0]))
            .arg(self.models.join(MODEL_FILES[1]))
            .arg(self.models.join(MODEL_FILES[2]))
            .arg(language)
            .arg(&audio_path)
            .stdin(Stdio::null())
            .stdout(Stdio::from(
                fs::File::create(&out_path).map_err(|e| e.to_string())?,
            ))
            .stderr(Stdio::from(
                fs::File::create(&err_path).map_err(|e| e.to_string())?,
            ));
        let timeout = Duration::from_secs(30 + samples.len() as u64 / 16000 * 2);
        let status = run_with_timeout_cancelable(cmd, timeout, cancel)?;
        cancel.check()?;
        if !status.success() {
            return Err(format!(
                "TinyASR ({}): {}",
                status,
                String::from_utf8_lossy(&read_response(&err_path)?)
            ));
        }
        parse_response(&read_response(&out_path)?, language)
    }
}

fn read_response(path: &Path) -> Result<Vec<u8>, String> {
    let mut bytes = vec![];
    fs::File::open(path)
        .map_err(|e| e.to_string())?
        .take(MAX_RESPONSE + 1)
        .read_to_end(&mut bytes)
        .map_err(|e| e.to_string())?;
    if bytes.len() as u64 > MAX_RESPONSE {
        return Err("Oversized TinyASR response".into());
    }
    Ok(bytes)
}

fn parse_response(bytes: &[u8], requested: &str) -> Result<(String, String), String> {
    let result = std::str::from_utf8(bytes).map_err(|e| e.to_string())?;
    let (lang, text) = result.split_once('\n').ok_or("Invalid TinyASR response")?;
    let lang = lang.trim();
    if !matches!(lang, "ru" | "en" | "uk")
        || (matches!(requested, "ru" | "en" | "uk") && requested != lang)
        || (requested == "ru_en" && lang == "uk")
    {
        return Err("Invalid language returned by TinyASR".into());
    }
    Ok((lang.into(), text.trim().into()))
}

#[cfg(test)]
fn run_with_timeout(cmd: Command, timeout: Duration) -> Result<std::process::ExitStatus, String> {
    run_with_timeout_cancelable(cmd, timeout, &CancellationToken::default())
}
fn run_with_timeout_cancelable(
    mut cmd: Command,
    timeout: Duration,
    cancel: &CancellationToken,
) -> Result<std::process::ExitStatus, String> {
    cancel.check()?;
    let mut child = cmd
        .spawn()
        .map_err(|e| format!("TinyASR runtime unavailable: {e}"))?;
    drop(cmd); // Release parent output handles before removing the temporary directory.
    let start = Instant::now();
    loop {
        if cancel.is_cancelled() {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Recognition cancelled".into());
        }
        match child.try_wait() {
            Ok(Some(status)) => return Ok(status),
            Ok(None) if start.elapsed() < timeout => thread::sleep(Duration::from_millis(20)),
            result => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(match result {
                    Err(e) => format!("TinyASR process error: {e}"),
                    _ => format!("TinyASR timed out after {} sec", timeout.as_secs_f32()),
                });
            }
        }
    }
}

struct TempDir(PathBuf);
impl TempDir {
    fn create() -> Result<Self, String> {
        static NEXT: AtomicU64 = AtomicU64::new(0);
        let root = std::env::temp_dir();
        for _ in 0..10 {
            let path = root.join(format!(
                "smart-rust-{}-{}-{}",
                std::process::id(),
                SystemTime::now()
                    .duration_since(UNIX_EPOCH)
                    .unwrap_or_default()
                    .as_nanos(),
                NEXT.fetch_add(1, Ordering::Relaxed)
            ));
            match fs::create_dir(&path) {
                Ok(()) => return Ok(TempDir(path)),
                Err(e) if e.kind() == std::io::ErrorKind::AlreadyExists => continue,
                Err(e) => return Err(e.to_string()),
            }
        }
        Err("Could not create temporary audio directory".into())
    }
}
impl Drop for TempDir {
    fn drop(&mut self) {
        // Only the three files created by this process; never recurse into unknown paths.
        for name in [
            "audio.f32",
            "audio.wav",
            "stdout.txt",
            "stderr.txt",
            "result.txt",
        ] {
            let _ = fs::remove_file(self.0.join(name));
        }
        let _ = fs::remove_dir(&self.0);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn wav(kind: u16, channels: u16, rate: u32, bits: u16, data: &[u8]) -> Vec<u8> {
        let frame = channels * (bits / 8);
        let mut b = b"RIFF".to_vec();
        b.extend_from_slice(&(36 + data.len() as u32 + (data.len() as u32 & 1)).to_le_bytes());
        b.extend_from_slice(b"WAVEfmt ");
        b.extend_from_slice(&16u32.to_le_bytes());
        b.extend_from_slice(&kind.to_le_bytes());
        b.extend_from_slice(&channels.to_le_bytes());
        b.extend_from_slice(&rate.to_le_bytes());
        b.extend_from_slice(&(rate * frame as u32).to_le_bytes());
        b.extend_from_slice(&frame.to_le_bytes());
        b.extend_from_slice(&bits.to_le_bytes());
        b.extend_from_slice(b"data");
        b.extend_from_slice(&(data.len() as u32).to_le_bytes());
        b.extend_from_slice(data);
        if data.len() & 1 == 1 {
            b.push(0);
        }
        b
    }
    #[test]
    fn layouts() {
        assert_eq!(language_from_layout(0x04190419), "ru");
        assert_eq!(language_from_layout(0x04090409), "en");
        assert_eq!(language_from_layout(0x04220422), "uk");
    }
    #[test]
    fn malformed() {
        assert!(parse_wav(b"RIFF").is_err());
        let mut b = wav(1, 2, 16000, 16, &[0, 0]);
        assert!(parse_wav(&b).is_err());
        b.pop();
        assert!(parse_wav(&b).is_err());
    }
    #[test]
    fn pcm_resampling() {
        assert_eq!(
            parse_wav(&wav(1, 1, 8000, 16, &[0, 0, 0, 64])).unwrap(),
            vec![0., 0.25, 0.5, 0.5]
        );
    }
    #[test]
    fn stereo_and_pcm_formats() {
        assert_eq!(
            parse_wav(&wav(1, 2, 16000, 16, &[0, 0, 0, 64])).unwrap(),
            vec![0.25]
        );
        assert_eq!(
            parse_wav(&wav(1, 1, 16000, 8, &[128, 192, 0])).unwrap(),
            vec![0., 0.5, -1.]
        );
        assert_eq!(
            parse_wav(&wav(1, 1, 16000, 24, &[0, 0, 64, 0, 0, 128])).unwrap(),
            vec![0.5, -1.]
        );
        assert_eq!(
            parse_wav(&wav(1, 1, 16000, 32, &[0, 0, 0, 64])).unwrap(),
            vec![0.5]
        );
    }
    #[test]
    fn float_sanitize() {
        assert!(parse_wav(&wav(3, 1, 16000, 32, &f32::NAN.to_le_bytes())).is_err());
        assert_eq!(
            parse_wav(&wav(3, 1, 16000, 32, &2.0f32.to_le_bytes())).unwrap(),
            vec![1.]
        );
    }
    #[test]
    fn readiness_and_silence() {
        let dir = TempDir::create().unwrap();
        let engine = Engine::from_base(&dir.0);
        assert_eq!(engine.missing_assets().len(), 4);
        assert_eq!(
            engine.transcribe(&vec![0.; 3200], "ru").unwrap(),
            ("ru".into(), "".into())
        );
        assert!(engine
            .transcribe(&vec![0.1, -0.1].repeat(1600), "ru")
            .unwrap_err()
            .contains("Missing TinyASR assets"));
        assert!(engine.transcribe(&[f32::NAN], "ru").is_err());
        assert!(engine.transcribe(&[], "ru").is_err());
        assert!(engine.transcribe(&[0.], "de").is_err());
    }
    #[test]
    fn quiet_speech_preprocessing_with_pauses() {
        let voiced: Vec<f32> = (0..6400).map(|i| (i as f32 * 0.19).sin() * 0.001).collect();
        let mut audio = vec![0.0; 32000];
        audio.extend_from_slice(&voiced);
        audio.extend_from_slice(&vec![0.0; 32000]);
        let prepared = prepare_speech(&audio).unwrap();
        assert_eq!(prepared.len(), audio.len());
        let peak = prepared.iter().fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(peak > 0.05 && peak <= 1.0);
    }
    #[test]
    fn speech_preprocessing_silence_dc_and_click() {
        assert!(prepare_speech(&vec![0.0; 6400]).is_none());
        assert!(prepare_speech(&vec![0.01; 6400]).is_none());
        let mut click = vec![0.0; 6400];
        click[1234] = 0.99;
        assert!(prepare_speech(&click).is_none());
    }
    #[test]
    fn speech_preprocessing_preserves_normal_levels() {
        let normal: Vec<f32> = (0..6400).map(|i| (i as f32 * 0.19).sin() * 0.7).collect();
        let peak = prepare_speech(&normal)
            .unwrap()
            .iter()
            .fold(0.0f32, |m, x| m.max(x.abs()));
        assert!(peak > 0.69 && peak < 0.71);
    }
    #[test]
    fn responses() {
        assert_eq!(
            parse_response("ru\r\nПривет мир!\r\n".as_bytes(), "ru").unwrap(),
            ("ru".into(), "Привет мир!".into())
        );
        assert!(parse_response(b"en\nHello", "ru").is_err());
        assert!(parse_response(b"uk\nHello", "ru_en").is_err());
        assert!(parse_response(b"invalid", "auto").is_err());
    }
    #[test]
    #[ignore]
    fn timeout_child_fixture() {
        std::thread::sleep(Duration::from_secs(20));
    }
    #[test]
    fn timeout_kills_child() {
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args(["--ignored", "--exact", "tests::timeout_child_fixture"])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let start = Instant::now();
        assert!(run_with_timeout(cmd, Duration::from_millis(100))
            .unwrap_err()
            .contains("timed out"));
        assert!(start.elapsed() < Duration::from_secs(5));
    }
    #[test]
    fn precancel_stops_before_spawn() {
        let c = CancellationToken::default();
        c.cancel();
        let cmd = Command::new("this-executable-does-not-exist-smart-test");
        assert_eq!(
            run_with_timeout_cancelable(cmd, Duration::from_secs(3), &c).unwrap_err(),
            "Recognition cancelled"
        );
    }
    #[test]
    fn cancellation_terminates_only_spawned_child() {
        let mut cmd = Command::new(std::env::current_exe().unwrap());
        cmd.args(["--ignored", "--exact", "tests::timeout_child_fixture"])
            .stdout(Stdio::null())
            .stderr(Stdio::null());
        let c = CancellationToken::default();
        let other = c.clone();
        let trigger = std::thread::spawn(move || {
            std::thread::sleep(Duration::from_millis(100));
            other.cancel();
        });
        let start = Instant::now();
        let err = run_with_timeout_cancelable(cmd, Duration::from_secs(30), &c).unwrap_err();
        trigger.join().unwrap();
        assert_eq!(err, "Recognition cancelled");
        assert!(start.elapsed() < Duration::from_secs(5));
        assert!(!CancellationToken::default().is_cancelled()); // separate next job
    }
    #[test]
    fn wav_extensible_pcm() {
        let mut b = wav(0xfffe, 2, 16000, 16, &[0, 0, 0, 64]);
        let riff_size = (b.len() + 24 - 8) as u32;
        b[4..8].copy_from_slice(&riff_size.to_le_bytes());
        b[16..20].copy_from_slice(&40u32.to_le_bytes());
        let ext: [u8; 24] = [
            22, 0, 16, 0, 3, 0, 0, 0, 1, 0, 0, 0, 0, 0, 0x10, 0, 0x80, 0, 0, 0xaa, 0, 0x38, 0x9b,
            0x71,
        ];
        b.splice(36..36, ext);
        assert_eq!(parse_wav(&b).unwrap(), vec![0.25]);
    }
    // Benchmark the exact desktop cached entry point with real speech, and
    // assert that fallback did not mask a failed worker or stale recognition.
    #[test]
    #[ignore]
    fn persistent_public_speech() {
        let base = std::env::var_os("SMART_TEST_ASSETS").expect("SMART_TEST_ASSETS");
        let engine = Engine::from_base(Path::new(&base));
        let en =
            parse_wav(&fs::read(std::env::var_os("SMART_TEST_EN_WAV").unwrap()).unwrap()).unwrap();
        let ru =
            parse_wav(&fs::read(std::env::var_os("SMART_TEST_RU_WAV").unwrap()).unwrap()).unwrap();
        let quiet: Vec<_> = ru.iter().map(|x| x * 0.01).collect();
        let token = CancellationToken::default();
        let mut previous_pid = None;
        let mut warm = Vec::new();
        let mut cold = Vec::new();
        for (i, (audio, lang, expected)) in [
            (&en, "en", "country"),
            (&ru, "ru_en", "Родион"),
            (&quiet, "ru_en", "Родион"),
            (&en, "en", "country"),
            (&ru, "ru_en", "Родион"),
        ]
        .into_iter()
        .enumerate()
        {
            let start = Instant::now();
            let baseline = engine.transcribe(audio, lang).unwrap();
            let cold_time = start.elapsed();
            let start = Instant::now();
            let actual = engine
                .transcribe_cached_cancelable(audio, lang, &token)
                .unwrap();
            let cached_time = start.elapsed();
            assert_eq!(actual, baseline, "cold/warm output mismatch");
            assert!(actual.1.to_lowercase().contains(&expected.to_lowercase()));
            let pid = engine
                .worker
                .lock()
                .unwrap()
                .as_ref()
                .expect("fallback masked worker failure")
                .id();
            if let Some(previous) = previous_pid {
                assert_eq!(pid, previous, "worker was not reused");
                cold.push(cold_time);
                warm.push(cached_time);
            }
            previous_pid = Some(pid);
            println!(
                "worker case {i} ({lang}): cold={:.3}s, cached={:.3}s",
                cold_time.as_secs_f64(),
                cached_time.as_secs_f64()
            );
        }
        let median = |times: &mut Vec<Duration>| {
            times.sort_unstable();
            (times[times.len() / 2 - 1] + times[times.len() / 2]).as_secs_f64() / 2.0
        };
        println!(
            "warm median {:.3}s; cold median {:.3}s",
            median(&mut warm),
            median(&mut cold)
        );
        // Simulate abnormal worker termination, require successful cold fallback,
        // then require a fresh warm process and the correct next phrase.
        engine
            .worker
            .lock()
            .unwrap()
            .as_mut()
            .unwrap()
            .crash_for_test();
        let recovered = engine
            .transcribe_cached_cancelable(&en, "en", &token)
            .unwrap();
        assert!(recovered.1.contains("country"));
        assert!(engine.worker.lock().unwrap().is_none());
        let next = engine
            .transcribe_cached_cancelable(&ru, "ru", &token)
            .unwrap();
        assert!(next.1.contains("Родион"));
        assert!(engine.worker.lock().unwrap().is_some());
        // Force cancellation while the reused process is receiving/recognizing.
        let long = en.repeat(8);
        let cancel = CancellationToken::default();
        let trigger = cancel.clone();
        let timer = thread::spawn(move || {
            thread::sleep(Duration::from_millis(30));
            trigger.cancel();
        });
        let start = Instant::now();
        let error = engine
            .transcribe_cached_cancelable(&long, "en", &cancel)
            .unwrap_err();
        timer.join().unwrap();
        assert_eq!(error, "Recognition cancelled");
        assert!(start.elapsed() < Duration::from_secs(5));
        // Cancellation may happen during preprocessing before touching the
        // worker; in all cases the next result must be the new phrase only.
        let next = engine
            .transcribe_cached_cancelable(&ru, "ru", &token)
            .unwrap();
        assert!(next.1.contains("Родион"));
        assert!(engine.worker.lock().unwrap().is_some());
        assert_eq!(
            engine
                .transcribe_cached_cancelable(&vec![0.0; 6400], "ru", &token)
                .unwrap(),
            ("ru".into(), "".into())
        );
    }
    // Run explicitly against the pinned model files and public speech samples.
    #[test]
    #[ignore]
    fn public_speech_samples() {
        let base = std::env::var_os("SMART_TEST_ASSETS").expect("SMART_TEST_ASSETS");
        let engine = Engine::from_base(Path::new(&base));
        assert!(engine.missing_assets().is_empty());
        for (env, fixed, expected) in [
            ("SMART_TEST_EN_WAV", "en", "country"),
            ("SMART_TEST_RU_WAV", "ru", "Родион"),
        ] {
            let path = std::env::var_os(env).expect(env);
            let audio = parse_wav(&fs::read(path).unwrap()).unwrap();
            for mode in [fixed, "ru_en"] {
                let t = Instant::now();
                let (lang, text) = engine.transcribe(&audio, mode).unwrap();
                println!(
                    "{fixed}/{mode}: {:.2}s ({:.2}s audio) [{lang}] {text}",
                    t.elapsed().as_secs_f32(),
                    audio.len() as f32 / 16000.
                );
                assert_eq!(lang, fixed);
                assert!(text.contains(expected));
                let quiet: Vec<_> = audio.iter().map(|x| x * 0.01).collect();
                let (quiet_lang, quiet_text) = engine.transcribe(&quiet, mode).unwrap();
                println!("quiet {fixed}/{mode}: [{quiet_lang}] {quiet_text}");
                assert_eq!(quiet_lang, fixed);
                assert!(quiet_text.to_lowercase().contains(&expected.to_lowercase()));
            }
        }
    }
}

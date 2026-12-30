use std::{
    fs, io,
    path::{Path, PathBuf},
    process::Command,
};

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
            b"fmt " => fmt = Some(&b[i + 8..end]),
            b"data" => data = Some(&b[i + 8..end]),
            _ => {}
        }
        i = end + (n & 1);
    }
    let f = fmt.ok_or("Missing format")?;
    let d = data.ok_or("Missing audio")?;
    if f.len() < 16 {
        return Err("Invalid WAV format".into());
    }
    let kind = u16::from_le_bytes(f[..2].try_into().unwrap());
    let channels = u16::from_le_bytes(f[2..4].try_into().unwrap()) as usize;
    let rate = u32::from_le_bytes(f[4..8].try_into().unwrap()) as usize;
    let bits = u16::from_le_bytes(f[14..16].try_into().unwrap()) as usize;
    if channels == 0 || rate == 0 || !matches!((kind, bits), (1, 16) | (3, 32)) {
        return Err("WAV must contain PCM16 or float32".into());
    }
    let frame = channels * (bits / 8);
    if d.len() % frame != 0 {
        return Err("Incomplete WAV frame".into());
    }
    let mono = d
        .chunks_exact(frame)
        .map(|p| {
            p.chunks_exact(bits / 8)
                .map(|s| {
                    if kind == 1 {
                        i16::from_le_bytes(s.try_into().unwrap()) as f32 / 32768.0
                    } else {
                        f32::from_le_bytes(s.try_into().unwrap())
                    }
                })
                .sum::<f32>()
                / channels as f32
        })
        .collect::<Vec<_>>();
    if mono.is_empty() || mono.iter().any(|v| !v.is_finite()) {
        return Err("Empty or invalid WAV audio".into());
    }
    // Linear resampling; primary microphone path records natively at 16 kHz.
    let samples = (mono.len() as u128 * 16000 / rate as u128) as usize;
    if samples > 16_000 * 600 {
        return Err("Audio must be at most ten minutes".into());
    }
    Ok((0..samples)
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
}
impl Engine {
    pub fn from_base(base: &Path) -> Self {
        Self {
            runtime: base.join("tinyasr_runtime/smart_tinyasr.exe"),
            models: base.join("models"),
        }
    }
    pub fn transcribe(&self, samples: &[f32], language: &str) -> Result<(String, String), String> {
        if !matches!(language, "ru" | "en" | "uk" | "auto" | "auto_all" | "ru_en") {
            return Err("Unsupported language".into());
        }
        if samples.is_empty() || samples.iter().any(|v| !v.is_finite()) {
            return Err("Empty/invalid audio".into());
        }
        let mut path = std::env::temp_dir();
        path.push(format!(
            "smart-rust-{}-{}.f32",
            std::process::id(),
            std::time::SystemTime::now()
                .duration_since(std::time::UNIX_EPOCH)
                .unwrap_or_default()
                .as_nanos()
        ));
        let mut file = fs::OpenOptions::new()
            .create_new(true)
            .write(true)
            .open(&path)
            .map_err(|e| e.to_string())?;
        let guard = Temp(path.clone());
        use io::Write;
        for v in samples {
            file.write_all(&v.to_le_bytes())
                .map_err(|e| e.to_string())?;
        }
        drop(file);
        let mut cmd = Command::new(&self.runtime);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        let output = cmd
            .arg(self.models.join("en-ru-uk.tzf"))
            .arg(self.models.join("silero_vad.onnx"))
            .arg(self.models.join("tinylid.bin"))
            .arg(language)
            .arg(&guard.0)
            .output()
            .map_err(|e| format!("TinyASR runtime unavailable: {e}"))?;
        if !output.status.success() {
            return Err(format!(
                "TinyASR: {}",
                String::from_utf8_lossy(&output.stderr)
            ));
        }
        let result = String::from_utf8(output.stdout).map_err(|e| e.to_string())?;
        let (lang, text) = result.split_once('\n').ok_or("Invalid TinyASR response")?;
        if !matches!(lang.trim(), "ru" | "en" | "uk") {
            return Err("Invalid language returned by TinyASR".into());
        }
        Ok((lang.trim().into(), text.trim().into()))
    }
}
struct Temp(PathBuf);
impl Drop for Temp {
    fn drop(&mut self) {
        let _ = fs::remove_file(&self.0);
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn layouts() {
        assert_eq!(language_from_layout(0x04190419), "ru");
        assert_eq!(language_from_layout(0x04090409), "en");
        assert_eq!(language_from_layout(0x04220422), "uk");
    }
    #[test]
    fn malformed() {
        assert!(parse_wav(b"RIFF").is_err());
    }
    #[test]
    fn pcm_resampling() {
        let mut b=b"RIFF\x28\x00\x00\x00WAVEfmt \x10\x00\x00\x00\x01\x00\x01\x00\x40\x1f\x00\x00\x80\x3e\x00\x00\x02\x00\x10\x00data\x04\x00\x00\x00".to_vec();
        b.extend_from_slice(&0i16.to_le_bytes());
        b.extend_from_slice(&16384i16.to_le_bytes());
        assert_eq!(parse_wav(&b).unwrap(), vec![0., 0.25, 0.5, 0.5]);
    }
}

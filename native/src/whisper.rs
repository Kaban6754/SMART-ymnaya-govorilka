//! Optional, separately installed Whisper.cpp local backend. Not CUDA.
use super::{
    prepare_speech, read_response, run_with_timeout_cancelable, CancellationToken, TempDir,
    MAX_SAMPLES,
};
use std::{
    fs,
    io::{BufWriter, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    time::Duration,
};

/// Pinned, independently installed Windows Vulkan CLI archive.
pub const RUNTIME_URL: &str = "https://github.com/lemonade-sdk/whisper.cpp-rocm/releases/download/v1.8.4/whisper-v1.8.4-windows-vulkan-x64.zip";
pub const RUNTIME_SHA256: &str = "e0d20a0f92e31b98adc0faf71172efc810b701e6391a9d858ca045bff26f77cd";
pub const MODEL_URL_BASE: &str = "https://huggingface.co/ggerganov/whisper.cpp/resolve/main";
/// Known upstream quantizations; only large-v3-turbo has been exercised in this client.
pub const MODELS: &[(&str, &str, &str)] = &[
    (
        "base",
        "ggml-base-q5_1.bin",
        "a3733eda680ef76256db5fc5dd9de8629e62c5e7",
    ),
    (
        "small",
        "ggml-small-q5_1.bin",
        "6fe57ddcfdd1c6b07cdcc73aaf620810ce5fc771",
    ),
    (
        "medium",
        "ggml-medium-q5_0.bin",
        "7718d4c1ec62ca96998f058114db98236937490e",
    ),
    (
        "large-v3-turbo",
        "ggml-large-v3-turbo-q5_0.bin",
        "e050f7970618a659205450ad97eb95a18d69c9ee",
    ),
];
const RUNTIME_FILES: &[&str] = &[
    "whisper-cli.exe",
    "whisper.dll",
    "ggml.dll",
    "ggml-base.dll",
    "ggml-cpu.dll",
    "ggml-vulkan.dll",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum WhisperDevice {
    Auto,
    Vulkan,
    Cpu,
}

#[derive(Clone, Debug)]
pub struct WhisperResult {
    pub language: String,
    pub text: String,
    /// The actual processing device, not the requested preference.
    pub backend: &'static str,
}

#[derive(Clone, Debug)]
pub struct WhisperEngine {
    runtime: PathBuf,
    model: PathBuf,
    device: WhisperDevice,
    prompt: String,
}

impl WhisperEngine {
    pub fn from_base(base: &Path, model: &str, device: WhisperDevice) -> Result<Self, String> {
        let (_, filename, _) = MODELS
            .iter()
            .find(|(name, _, _)| *name == model)
            .ok_or("Unsupported Whisper model")?;
        Ok(Self {
            runtime: base.join("vulkan_runtime"),
            model: base.join("models/vulkan").join(filename),
            device,
            prompt: String::new(),
        })
    }

    pub fn with_prompt(mut self, prompt: &str) -> Self {
        self.prompt = prompt
            .chars()
            .filter(|c| !c.is_control())
            .take(256)
            .collect();
        self
    }

    pub fn missing_assets(&self) -> Vec<PathBuf> {
        RUNTIME_FILES
            .iter()
            .map(|name| self.runtime.join(name))
            .chain(std::iter::once(self.model.clone()))
            .filter(|p| !p.metadata().is_ok_and(|m| m.is_file() && m.len() > 0))
            .collect()
    }

    pub fn transcribe(&self, samples: &[f32], language: &str) -> Result<WhisperResult, String> {
        self.transcribe_cancelable(samples, language, &CancellationToken::default())
    }
    pub fn transcribe_cancelable(
        &self,
        samples: &[f32],
        language: &str,
        cancel: &CancellationToken,
    ) -> Result<WhisperResult, String> {
        cancel.check()?;
        if samples.is_empty() || samples.iter().any(|v| !v.is_finite()) {
            return Err("Empty/invalid audio".into());
        }
        if samples.len() > MAX_SAMPLES {
            return Err("Audio must be at most ten minutes".into());
        }
        let fixed = |l: &str| l.len() == 2 && l.bytes().all(|c| c.is_ascii_lowercase());
        if !matches!(language, "auto" | "auto_all" | "ru_en") && !fixed(language) {
            return Err("Unsupported Whisper language".into());
        }
        let Some(samples) = prepare_speech(samples) else {
            return Ok(WhisperResult {
                language: if fixed(language) {
                    language.into()
                } else {
                    String::new()
                },
                text: String::new(),
                backend: "none",
            });
        };
        cancel.check()?;
        let missing = self.missing_assets();
        if !missing.is_empty() {
            return Err(format!(
                "Missing optional Whisper assets: {}",
                missing
                    .iter()
                    .map(|p| p.display().to_string())
                    .collect::<Vec<_>>()
                    .join(", ")
            ));
        }
        let guard = TempDir::create()?;
        let audio_path = guard.0.join("audio.wav");
        write_wav(&audio_path, &samples)?;
        let mode = if fixed(language) { language } else { "auto" };
        let mut result = match self.device {
            WhisperDevice::Cpu => self.infer(&guard, mode, false, samples.len(), cancel),
            WhisperDevice::Auto | WhisperDevice::Vulkan => {
                match self.infer(&guard, mode, true, samples.len(), cancel) {
                    Ok(r) => Ok(r),
                    Err(gpu) => {
                        cancel.check()?;
                        self.infer(&guard, mode, false, samples.len(), cancel)
                            .map_err(|cpu| format!("Vulkan: {gpu}; CPU: {cpu}"))
                    }
                }
            }
        }?;
        cancel.check()?;
        if language == "ru_en" && !matches!(result.language.as_str(), "ru" | "en") {
            result = self.infer(
                &guard,
                "ru",
                result.backend == "Vulkan",
                samples.len(),
                cancel,
            )?;
        }
        Ok(result)
    }

    fn infer(
        &self,
        guard: &TempDir,
        mode: &str,
        gpu: bool,
        n: usize,
        cancel: &CancellationToken,
    ) -> Result<WhisperResult, String> {
        cancel.check()?;
        let cli = self.runtime.join("whisper-cli.exe");
        let out = guard.0.join("stdout.txt");
        let err = guard.0.join("stderr.txt");
        let prefix = guard.0.join("result");
        let text_path = prefix.with_extension("txt");
        let _ = fs::remove_file(&text_path); // Do not mistake a previous attempt for success.
        let mut command = Command::new(cli);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            command.creation_flags(0x08000000);
        }
        command
            .arg("-m")
            .arg(&self.model)
            .arg("-f")
            .arg(guard.0.join("audio.wav"))
            .args(["-l", mode, "-t", "4", "-bs", "3", "-nt", "-otxt", "-sns"])
            .arg("-of")
            .arg(prefix)
            .stdin(Stdio::null())
            .stdout(Stdio::from(
                fs::File::create(out).map_err(|e| e.to_string())?,
            ))
            .stderr(Stdio::from(
                fs::File::create(&err).map_err(|e| e.to_string())?,
            ));
        if !self.prompt.trim().is_empty() {
            command.arg("--prompt").arg(&self.prompt);
        }
        if gpu {
            command.args(["-dev", "0"]);
        } else {
            command.arg("-ng");
        }
        let status = run_with_timeout_cancelable(
            command,
            Duration::from_secs(60 + n as u64 / 16000 * 4),
            cancel,
        )?;
        cancel.check()?;
        let log = read_response(&err)?;
        let log = String::from_utf8_lossy(&log);
        if !status.success() {
            return Err(format!("Whisper ({status}): {log}"));
        }
        if gpu && !vulkan_confirmed(&log) {
            return Err("Whisper did not confirm Vulkan activation".into());
        }
        let language = if mode == "auto" {
            detected_language(&log).ok_or("Whisper did not report detected language")?
        } else {
            mode
        };
        let raw_text = read_response(&text_path)?;
        let text = std::str::from_utf8(&raw_text)
            .map_err(|e| e.to_string())?
            .split_whitespace()
            .collect::<Vec<_>>()
            .join(" ");
        Ok(WhisperResult {
            language: language.into(),
            text,
            backend: if gpu { "Vulkan" } else { "CPU" },
        })
    }
}
fn vulkan_confirmed(log: &str) -> bool {
    log.lines().any(|line| {
        let line = line.to_ascii_lowercase();
        line.contains("using vulkan") && line.contains(" backend")
    })
}
fn detected_language(log: &str) -> Option<&str> {
    log.lines()
        .filter_map(|line| {
            line.split_once("auto-detected language:")
                .map(|(_, x)| x.trim())
        })
        .filter_map(|x| x.split_whitespace().next())
        .find(|s| s.len() == 2 && s.bytes().all(|b| b.is_ascii_lowercase()))
}
fn write_wav(path: &Path, samples: &[f32]) -> Result<(), String> {
    let count = (samples.len() * 2) as u32;
    let mut file = BufWriter::with_capacity(
        64 * 1024,
        fs::File::create(path).map_err(|e| e.to_string())?,
    );
    let mut header = b"RIFF".to_vec();
    header.extend_from_slice(&(36 + count).to_le_bytes());
    header
        .extend_from_slice(b"WAVEfmt \x10\0\0\0\x01\0\x01\0\x80\x3e\0\0\0\x7d\0\0\x02\0\x10\0data");
    header.extend_from_slice(&count.to_le_bytes());
    file.write_all(&header).map_err(|e| e.to_string())?;
    for chunk in samples.chunks(16384) {
        // Convert f32 to PCM16 explicitly; do not write floating-point bit patterns.
        let bytes: Vec<u8> = chunk
            .iter()
            .flat_map(|x| ((x.clamp(-1., 1.) * 32767.).round() as i16).to_le_bytes())
            .collect();
        file.write_all(&bytes).map_err(|e| e.to_string())?;
    }
    file.flush().map_err(|e| e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn parsing() {
        assert!(vulkan_confirmed(
            "whisper_backend_init_gpu: using Vulkan0 backend"
        ));
        assert!(!vulkan_confirmed("ggml_vulkan: Found 1 Vulkan devices"));
        assert_eq!(
            detected_language("whisper_full_with_state: auto-detected language: en (p = 0.96)"),
            Some("en")
        );
    }
    #[test]
    fn wave_encoding() {
        let dir = TempDir::create().unwrap();
        let path = dir.0.join("audio.wav");
        write_wav(&path, &[0., 0.5, -1.]).unwrap();
        let wave = crate::parse_wav(&fs::read(path).unwrap()).unwrap();
        assert_eq!(&wave[..2], &[0., 0.5]);
        assert!((wave[2] + 1.).abs() < 0.0001);
    }
    #[test]
    #[ignore]
    fn public_whisper_sample() {
        let base = std::env::var_os("SMART_TEST_WHISPER_BASE").expect("SMART_TEST_WHISPER_BASE");
        let audio =
            crate::parse_wav(&fs::read(std::env::var_os("SMART_TEST_EN_WAV").unwrap()).unwrap())
                .unwrap();
        for device in [WhisperDevice::Vulkan, WhisperDevice::Cpu] {
            let engine =
                WhisperEngine::from_base(Path::new(&base), "large-v3-turbo", device).unwrap();
            assert!(engine.missing_assets().is_empty());
            let start = std::time::Instant::now();
            let r = engine.transcribe(&audio, "ru_en").unwrap();
            println!(
                "{device:?} {:.2}s {:?}: {}",
                start.elapsed().as_secs_f32(),
                r.backend,
                r.text
            );
            assert_eq!(r.language, "en");
            assert!(r.text.contains("country"));
            assert_eq!(
                r.backend,
                if device == WhisperDevice::Vulkan {
                    "Vulkan"
                } else {
                    "CPU"
                }
            );
        }
    }
}

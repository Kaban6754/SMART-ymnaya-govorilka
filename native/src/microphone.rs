//! WinMM microphone capture; output is bounded 16 kHz mono float32.
use std::{
    mem::{size_of, zeroed},
    ptr::{addr_of, read_volatile},
};
use windows_sys::Win32::Media::Audio::*;

const TARGET_RATE: u32 = 16_000;
const MAX_SAMPLES: usize = TARGET_RATE as usize * 120;
const BUFFER_COUNT: usize = 8;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct Format {
    rate: u32,
    channels: u16,
}

const FORMATS: [Format; 5] = [
    Format {
        rate: 16000,
        channels: 1,
    },
    Format {
        rate: 48000,
        channels: 1,
    },
    Format {
        rate: 44100,
        channels: 1,
    },
    Format {
        rate: 48000,
        channels: 2,
    },
    Format {
        rate: 44100,
        channels: 2,
    },
];

impl Format {
    fn wave(self) -> WAVEFORMATEX {
        let align = self.channels * 2;
        WAVEFORMATEX {
            wFormatTag: 1,
            nChannels: self.channels,
            nSamplesPerSec: self.rate,
            nAvgBytesPerSec: self.rate * align as u32,
            nBlockAlign: align,
            wBitsPerSample: 16,
            cbSize: 0,
        }
    }
    fn buffer_samples(self) -> usize {
        self.rate as usize / 10 * self.channels as usize
    }
}

/// Finite streaming box-filter resampler. Rational phase survives buffer boundaries.
struct Downsample {
    rate: u32,
    filled: u32,
    sum: f64,
}

impl Downsample {
    fn new(rate: u32) -> Self {
        Self {
            rate,
            filled: 0,
            sum: 0.,
        }
    }
    fn push(&mut self, pcm: &[i16], channels: u16, output: &mut Vec<f32>) -> f32 {
        let mut peak = 0f32;
        for frame in pcm.chunks_exact(channels as usize) {
            if output.len() >= MAX_SAMPLES {
                break;
            }
            let mono = frame.iter().map(|&v| v as f64 / 32768.).sum::<f64>() / channels as f64;
            peak = peak.max(mono.abs() as f32);
            let mut left = TARGET_RATE;
            while left != 0 && output.len() < MAX_SAMPLES {
                let part = left.min(self.rate - self.filled);
                self.sum += mono * part as f64;
                self.filled += part;
                left -= part;
                if self.filled == self.rate {
                    output.push((self.sum / self.rate as f64) as f32);
                    self.filled = 0;
                    self.sum = 0.;
                }
            }
        }
        peak
    }
}

struct Buffer {
    samples: Box<[i16]>,
    header: Box<WAVEHDR>,
    prepared: bool,
    queued: bool,
}

pub(crate) struct Recorder {
    handle: HWAVEIN,
    buffers: Vec<Buffer>,
    samples: Vec<f32>,
    next: usize,
    format: Format,
    resample: Downsample,
    pub peak: f32,
    pub level: f32,
}

fn select_format<T>(mut open: impl FnMut(Format) -> Result<T, u32>) -> Result<(Format, T), String> {
    let mut failures = Vec::new();
    for format in FORMATS {
        match open(format) {
            Ok(value) => return Ok((format, value)),
            Err(code) => failures.push(format!(
                "{} Hz / {}ch: {}",
                format.rate, format.channels, code
            )),
        }
    }
    Err(format!("Microphone unavailable ({})", failures.join("; ")))
}

impl Recorder {
    pub(crate) fn start(device: u32) -> Result<Self, String> {
        unsafe {
            let (format, handle) = select_format(|format| {
                let mut handle = 0;
                let wave = format.wave();
                let result = waveInOpen(&mut handle, device, &wave, 0, 0, 0);
                if result == 0 {
                    Ok(handle)
                } else {
                    Err(result)
                }
            })?;
            let mut rec = Self {
                handle,
                buffers: Vec::with_capacity(BUFFER_COUNT),
                samples: Vec::new(),
                next: 0,
                format,
                resample: Downsample::new(format.rate),
                peak: 0.,
                level: 0.,
            };
            for _ in 0..BUFFER_COUNT {
                let mut b = Buffer {
                    samples: vec![0; format.buffer_samples()].into_boxed_slice(),
                    header: Box::new(zeroed()),
                    prepared: false,
                    queued: false,
                };
                b.header.lpData = b.samples.as_mut_ptr().cast();
                b.header.dwBufferLength = (b.samples.len() * 2) as u32;
                // Keep both allocations stable from prepare until successful unprepare.
                rec.buffers.push(b);
                let b = rec.buffers.last_mut().unwrap();
                let result =
                    waveInPrepareHeader(handle, &mut *b.header, size_of::<WAVEHDR>() as u32);
                if result != 0 {
                    return Err(format!("Microphone prepare failed ({result})"));
                }
                b.prepared = true;
                let result = waveInAddBuffer(handle, &mut *b.header, size_of::<WAVEHDR>() as u32);
                if result != 0 {
                    return Err(format!("Microphone queue failed ({result})"));
                }
                b.queued = true;
            }
            let result = waveInStart(handle);
            if result != 0 {
                return Err(format!("Cannot start microphone ({result})"));
            }
            Ok(rec)
        }
    }

    /// Collect completed FIFO buffers; do not skip a not-yet-completed head or reread old buffers.
    pub(crate) fn collect(&mut self, again: bool) -> Result<(), String> {
        unsafe {
            self.peak = 0.;
            self.level *= 0.9; // 20ms UI ticks, 100ms audio buffers: do not flash zero between packets.
            for _ in 0..self.buffers.len() {
                let b = &mut self.buffers[self.next];
                if !b.queued || read_volatile(addr_of!(b.header.dwFlags)) & WHDR_DONE == 0 {
                    break;
                }
                let n = (read_volatile(addr_of!(b.header.dwBytesRecorded)) as usize / 2)
                    .min(b.samples.len());
                b.queued = false;
                let old_len = self.samples.len();
                let peak =
                    self.resample
                        .push(&b.samples[..n], self.format.channels, &mut self.samples);
                self.peak = self.peak.max(peak);
                let new_samples = &self.samples[old_len..];
                if !new_samples.is_empty() {
                    let rms = (new_samples.iter().map(|&x| x * x).sum::<f32>()
                        / new_samples.len() as f32)
                        .sqrt();
                    self.level = self.level.max((rms * 8.5).min(1.0));
                }
                if again && self.samples.len() < MAX_SAMPLES {
                    b.header.dwBytesRecorded = 0;
                    let result =
                        waveInAddBuffer(self.handle, &mut *b.header, size_of::<WAVEHDR>() as u32);
                    if result != 0 {
                        return Err(format!("Microphone requeue failed ({result})"));
                    }
                    b.queued = true;
                }
                self.next = (self.next + 1) % self.buffers.len();
            }
            Ok(())
        }
    }

    pub(crate) fn try_finish(mut self) -> Result<Vec<f32>, String> {
        let result = unsafe { waveInReset(self.handle) };
        if result != 0 {
            return Err(format!("Microphone stop failed ({result})"));
        }
        self.collect(false)?;
        Ok(std::mem::take(&mut self.samples))
    }

    pub(crate) fn finish(self) -> Vec<f32> {
        self.try_finish().unwrap_or_default()
    }
}

impl Drop for Recorder {
    fn drop(&mut self) {
        unsafe {
            let _ = waveInReset(self.handle);
            // Do not free buffers still owned by the driver if cleanup fails.
            for mut b in self.buffers.drain(..) {
                if b.prepared {
                    let result = waveInUnprepareHeader(
                        self.handle,
                        &mut *b.header,
                        size_of::<WAVEHDR>() as u32,
                    );
                    if result != 0 {
                        std::mem::forget(b);
                    }
                }
            }
            let _ = waveInClose(self.handle);
        }
    }
}

/// A format query only, not a microphone recording.
pub(crate) fn probe_formats(device: u32) -> Vec<(u32, u16)> {
    FORMATS
        .iter()
        .filter_map(|&f| {
            let wave = f.wave();
            let result =
                unsafe { waveInOpen(std::ptr::null_mut(), device, &wave, 0, 0, WAVE_FORMAT_QUERY) };
            (result == 0).then_some((f.rate, f.channels))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fallback_order() {
        let mut calls = Vec::new();
        let (f, value) = select_format(|f| {
            calls.push(f);
            if f.rate == 44100 && f.channels == 2 {
                Ok(7)
            } else {
                Err(1)
            }
        })
        .unwrap();
        assert_eq!(calls, FORMATS);
        assert_eq!(f, FORMATS[4]);
        assert_eq!(value, 7);
    }
    #[test]
    fn exact_48k_and_fifo_stereo() {
        let mut d = Downsample::new(48000);
        let mut out = vec![];
        d.push(&[0, 0, 16384, 16384], 2, &mut out);
        assert!(out.is_empty());
        d.push(&[32767, 32767], 2, &mut out);
        assert_eq!(out.len(), 1);
        assert!((out[0] - 0.5).abs() < 0.00005);
    }
    #[test]
    fn exact_44100_duration_across_chunks() {
        let mut d = Downsample::new(44100);
        let mut out = vec![];
        let pcm = vec![8192; 44100];
        for chunk in pcm.chunks(137) {
            d.push(chunk, 1, &mut out);
        }
        assert_eq!(out.len(), 16000);
        assert!(out.iter().all(|&x| x == 0.25));
    }
    #[test]
    fn identity_and_cap() {
        let mut d = Downsample::new(16000);
        let mut out = vec![0.; MAX_SAMPLES - 1];
        d.push(&[16384, 0], 1, &mut out);
        assert_eq!(out.len(), MAX_SAMPLES);
        assert_eq!(out.last(), Some(&0.5));
    }
}

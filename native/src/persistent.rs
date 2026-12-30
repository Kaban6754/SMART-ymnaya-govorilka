//! One isolated local TinyASR process; no network, no disk audio or text.
use super::{parse_response, CancellationToken, Engine, MAX_RESPONSE, MAX_SAMPLES, MODEL_FILES};
use std::{
    io::{Read, Write},
    process::{Child, Command, Stdio},
    sync::mpsc::{self, Receiver, RecvTimeoutError, Sender},
    thread,
    time::{Duration, Instant},
};

const MODES: [&str; 6] = ["ru", "en", "uk", "ru_en", "auto", "auto_all"];
const POLL: Duration = Duration::from_millis(20);
struct Job {
    samples: Vec<f32>,
    mode: u8,
}
pub(crate) struct Worker {
    child: Child,
    requests: Sender<Job>,
    responses: Receiver<Result<Vec<u8>, String>>,
}
impl Worker {
    #[cfg(test)]
    pub(crate) fn id(&self) -> u32 {
        self.child.id()
    }
    #[cfg(test)]
    pub(crate) fn crash_for_test(&mut self) {
        self.child.kill().unwrap();
        self.child.wait().unwrap();
    }
    pub(crate) fn start(engine: &Engine, cancel: &CancellationToken) -> Result<Self, String> {
        cancel.check()?;
        let mut cmd = Command::new(&engine.runtime);
        #[cfg(windows)]
        {
            use std::os::windows::process::CommandExt;
            cmd.creation_flags(0x08000000);
        }
        cmd.arg("--worker")
            .args(MODEL_FILES.iter().map(|f| engine.models.join(f)))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::null());
        let mut child = cmd
            .spawn()
            .map_err(|e| format!("TinyASR worker unavailable: {e}"))?;
        let mut input = child.stdin.take().expect("piped stdin");
        let mut output = child.stdout.take().expect("piped stdout");
        let (requests, jobs) = mpsc::channel::<Job>();
        let (tx, responses) = mpsc::channel();
        // Blocking I/O is isolated from the calling thread. Cancellation kills
        // the owned child, closing the pipes even if it is stuck mid-request.
        let launched = thread::Builder::new()
            .name("smart-tinyasr-pipe".into())
            .spawn(move || {
                let handshake = (|| -> Result<Vec<u8>, String> {
                    let mut header = [0u8; 4];
                    output
                        .read_exact(&mut header)
                        .map_err(|e| format!("TinyASR worker handshake: {e}"))?;
                    if &header != b"SMA2" {
                        return Err("Unsupported TinyASR worker protocol".into());
                    }
                    Ok(Vec::new())
                })();
                let ok = handshake.is_ok();
                if tx.send(handshake).is_err() || !ok {
                    return;
                }
                for job in jobs {
                    let response = (|| -> Result<Vec<u8>, String> {
                        input
                            .write_all(&(job.samples.len() as u32).to_le_bytes())
                            .map_err(|e| e.to_string())?;
                        input.write_all(&[job.mode]).map_err(|e| e.to_string())?;
                        for block in job.samples.chunks(16384) {
                            let bytes: Vec<u8> =
                                block.iter().flat_map(|x| x.to_le_bytes()).collect();
                            input.write_all(&bytes).map_err(|e| e.to_string())?;
                        }
                        input.flush().map_err(|e| e.to_string())?;
                        drop(job.samples);
                        let mut size = [0u8; 4];
                        output.read_exact(&mut size).map_err(|e| e.to_string())?;
                        let size = u32::from_le_bytes(size) as usize;
                        if size == 0 || size > MAX_RESPONSE as usize {
                            return Err("Invalid TinyASR worker response length".into());
                        }
                        let mut body = vec![0; size];
                        output.read_exact(&mut body).map_err(|e| e.to_string())?;
                        Ok(body)
                    })();
                    let ok = response.is_ok();
                    if tx.send(response).is_err() || !ok {
                        break;
                    }
                }
            });
        if let Err(e) = launched {
            let _ = child.kill();
            let _ = child.wait();
            return Err(e.to_string());
        }
        let worker = Self {
            child,
            requests,
            responses,
        };
        worker.wait(Duration::from_secs(30), cancel)?;
        Ok(worker)
    }
    fn wait(&self, timeout: Duration, cancel: &CancellationToken) -> Result<Vec<u8>, String> {
        let start = Instant::now();
        loop {
            cancel.check()?;
            if start.elapsed() >= timeout {
                return Err("TinyASR worker timed out".into());
            }
            match self.responses.recv_timeout(POLL) {
                Ok(r) => {
                    cancel.check()?;
                    return r;
                }
                Err(RecvTimeoutError::Timeout) => continue,
                Err(RecvTimeoutError::Disconnected) => {
                    return Err("TinyASR worker disconnected".into())
                }
            }
        }
    }
    pub(crate) fn recognize(
        &self,
        samples: Vec<f32>,
        language: &str,
        cancel: &CancellationToken,
    ) -> Result<(String, String), String> {
        cancel.check()?;
        if samples.is_empty() || samples.len() > MAX_SAMPLES {
            return Err("Invalid worker sample count".into());
        }
        let mode = MODES
            .iter()
            .position(|&s| s == language)
            .ok_or("Unsupported language")? as u8;
        let timeout = Duration::from_secs(30 + samples.len() as u64 / 16000 * 2);
        self.requests
            .send(Job { samples, mode })
            .map_err(|_| "TinyASR worker disconnected".to_string())?;
        let body = self.wait(timeout, cancel)?;
        match body.split_first() {
            Some((&b'O', bytes)) => parse_response(bytes, language),
            Some((&b'E', _)) => Err("TinyASR worker recognition failed".into()),
            _ => Err("Invalid TinyASR worker response".into()),
        }
    }
}
impl Drop for Worker {
    fn drop(&mut self) {
        // Always terminate/reap only our own subprocess. A failed/cancelled
        // request can never produce text for a later request.
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

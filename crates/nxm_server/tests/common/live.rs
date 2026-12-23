//! `LiveSession`: runs the real `nxm_server` binary over stdio with stdin open.
//!
//! Moved here from `tests/common/mod.rs` per the closed decision for task 13.

use std::io::{BufRead, BufReader, Write};
use std::path::{Path, PathBuf};
use std::process::{Child, ChildStdin, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use serde_json::Value;

use super::log_path;

/// Upper bound for one whole session; a server that does not exit fails the test.
const SESSION_TIMEOUT: Duration = Duration::from_secs(20);

/// What a closed [`LiveSession`] produced: exit status, every stdout line,
/// stderr and how long the exit took after stdin was closed.
pub struct Shutdown {
    pub status: ExitStatus,
    pub stdout_lines: Vec<String>,
    pub stderr: Vec<u8>,
    pub elapsed: Duration,
}

/// A running server process with stdin still open; stdout is read on a
/// channel by a dedicated thread.
pub struct LiveSession {
    child: Child,
    stdin: ChildStdin,
    stdout_rx: mpsc::Receiver<String>,
    reader: JoinHandle<()>,
    home: PathBuf,
    pid: u32,
    received: Vec<String>,
}

impl LiveSession {
    /// Starts the binary with `home` as its home directory (`HOME`) and stdin open.
    pub fn start(home: &Path) -> Result<Self, Box<dyn std::error::Error>> {
        let mut child = Command::new(env!("CARGO_BIN_EXE_nxm_server"))
            .env("HOME", home)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        let pid = child.id();
        let stdin = child.stdin.take().ok_or("no stdin")?;
        let stdout = child.stdout.take().ok_or("no stdout")?;
        let (tx, rx) = mpsc::channel();
        let reader = std::thread::spawn(move || {
            for line in BufReader::new(stdout).lines() {
                match line {
                    Ok(line) => {
                        if tx.send(line).is_err() {
                            break;
                        }
                    }
                    Err(_) => break,
                }
            }
        });
        Ok(Self {
            child,
            stdin,
            stdout_rx: rx,
            reader,
            home: home.to_path_buf(),
            pid,
            received: Vec::new(),
        })
    }

    /// Returns the process ID of the child.
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Tries to reap the child process without blocking.
    pub fn try_wait(&mut self) -> Option<ExitStatus> {
        self.child.try_wait().ok().flatten()
    }

    /// Sends one JSON-RPC line to the server.
    pub fn send(&mut self, line: &str) -> Result<(), Box<dyn std::error::Error>> {
        self.stdin.write_all(line.as_bytes())?;
        self.stdin.write_all(b"\n")?;
        self.stdin.flush()?;
        Ok(())
    }

    /// Waits (up to 5 s) for the response with the given request `id`.
    pub fn response(&mut self, id: u64) -> Result<Value, Box<dyn std::error::Error>> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let remaining = deadline.saturating_duration_since(Instant::now());
            if remaining.is_zero() {
                return Err(format!("no response with id {id} within 5s").into());
            }
            let line = match self.stdout_rx.recv_timeout(remaining) {
                Ok(line) => line,
                Err(mpsc::RecvTimeoutError::Timeout) => {
                    return Err(format!("no response with id {id} within 5s").into());
                }
                Err(mpsc::RecvTimeoutError::Disconnected) => {
                    return Err("server closed stdout before responding".into());
                }
            };
            self.received.push(line.clone());
            let value: Value = serde_json::from_str(&line)?;
            if value.get("id").and_then(Value::as_u64) == Some(id) {
                return Ok(value);
            }
        }
    }

    /// Reads the log file as it is now.
    pub fn read_log(&self) -> Result<String, Box<dyn std::error::Error>> {
        Ok(std::fs::read_to_string(log_path(&self.home))?)
    }

    /// Polls the log file every 50 ms (up to 5 s) until it contains `needle`.
    pub fn wait_log(&self, needle: &str) -> Result<(), Box<dyn std::error::Error>> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let log = std::fs::read_to_string(log_path(&self.home)).unwrap_or_default();
            if log.contains(needle) {
                return Ok(());
            }
            if Instant::now() >= deadline {
                return Err(format!("log lacks {needle:?} after 5s; log:\n{log}").into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Closes stdin and waits for the exit (up to 20 s, then `kill -9`).
    pub fn shutdown(self) -> Result<Shutdown, Box<dyn std::error::Error>> {
        drop(self.stdin); // end of file for the server
        let started = Instant::now();
        let pid = self.pid;
        let child = self.child;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(child.wait_with_output());
        });
        let output = match rx.recv_timeout(SESSION_TIMEOUT) {
            Ok(output) => output?,
            Err(_) => {
                let _ = Command::new("kill").arg("-9").arg(pid.to_string()).status();
                return Err("server did not exit after stdin was closed".into());
            }
        };
        let elapsed = started.elapsed();
        let _ = self.reader.join();
        let mut stdout_lines = self.received;
        while let Ok(line) = self.stdout_rx.try_recv() {
            stdout_lines.push(line);
        }
        Ok(Shutdown {
            status: output.status,
            stdout_lines,
            stderr: output.stderr,
            elapsed,
        })
    }
}

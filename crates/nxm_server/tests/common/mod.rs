//! Runs the real `nxm_server` binary over stdio and collects what it prints.
#![allow(dead_code)] // each test file uses a different subset of these helpers

use std::collections::HashMap;
use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::Duration;

use serde_json::Value;

pub mod auth;
pub mod http;
pub mod jwt;

pub type TestResult = Result<(), Box<dyn std::error::Error>>;

/// Upper bound for one whole session; a server that does not exit fails the test.
const SESSION_TIMEOUT: Duration = Duration::from_secs(20);

/// Per-request metadata of a modern (2026-07-28) client.
pub fn modern_meta() -> Value {
    serde_json::json!({
        "io.modelcontextprotocol/protocolVersion": "2026-07-28",
        "io.modelcontextprotocol/clientInfo": { "name": "test-client", "version": "0.0.0" },
        "io.modelcontextprotocol/clientCapabilities": {},
    })
}

/// One modern JSON-RPC request line: `_meta` is added to `params`.
pub fn modern(id: u64, method: &str, mut params: Value) -> String {
    params["_meta"] = modern_meta();
    serde_json::json!({ "jsonrpc": "2.0", "id": id, "method": method, "params": params })
        .to_string()
}

/// A modern `tools/call` of `echo`.
pub fn echo(id: u64, message: &str) -> String {
    modern(
        id,
        "tools/call",
        serde_json::json!({ "name": "echo", "arguments": { "message": message } }),
    )
}

/// What the server printed during one session, plus its exit status.
pub struct Session {
    pub status: ExitStatus,
    pub stdout_lines: Vec<String>,
    pub stderr: Vec<u8>,
    responses: HashMap<u64, Value>,
}

impl Session {
    /// The response with the given request id.
    pub fn response(&self, id: u64) -> Result<&Value, String> {
        self.responses
            .get(&id)
            .ok_or_else(|| format!("no response with id {id}; stdout: {:?}", self.stdout_lines))
    }

    /// `result` of a successful response.
    pub fn result(&self, id: u64) -> Result<&Value, String> {
        self.response(id)?
            .get("result")
            .ok_or_else(|| format!("response {id} has no result"))
    }
}

/// Starts the binary with `home` as its home directory (`HOME`), writes
/// `lines` to stdin, closes stdin and waits for exit.
///
/// The child process never sees the developer's real home: every test passes
/// a temporary directory, so the binary never writes to the real `~/.nxm`.
pub fn run_session(lines: &[String], home: &Path) -> Result<Session, Box<dyn std::error::Error>> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_nxm_server"))
        .env("HOME", home)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()?;
    let pid = child.id();
    let mut stdin = child.stdin.take().ok_or("no stdin")?;
    let input: String = lines.iter().map(|l| format!("{l}\n")).collect();
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let written = stdin.write_all(input.as_bytes());
        drop(stdin); // end of file for the server
        let _ = tx.send((written, child.wait_with_output()));
    });
    let (written, output) = match rx.recv_timeout(SESSION_TIMEOUT) {
        Ok(done) => done,
        Err(_) => {
            let _ = Command::new("kill").arg("-9").arg(pid.to_string()).status();
            return Err("server did not exit after stdin was closed".into());
        }
    };
    written?;
    let output = output?;
    let stdout = String::from_utf8(output.stdout)?;
    let stdout_lines: Vec<String> = stdout.lines().map(str::to_owned).collect();
    let mut responses = HashMap::new();
    for line in &stdout_lines {
        let value: Value = serde_json::from_str(line)?;
        if let Some(id) = value.get("id").and_then(Value::as_u64) {
            responses.insert(id, value);
        }
    }
    Ok(Session {
        status: output.status,
        stdout_lines,
        stderr: output.stderr,
        responses,
    })
}

/// Path of the product log file inside a test home.
pub fn log_path(home: &Path) -> PathBuf {
    home.join(".nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log")
}

/// Writes a complete configuration with the given `logging.level` and
/// `http.bind` into `<home>/.nxm/config/nxm-mcpservers-std.toml` (mode `0600`).
/// Includes `nxm_sec = false` so that HTTP tests can run without OAuth.
pub fn write_config_with_bind(home: &Path, level: &str, bind: &str) -> std::io::Result<()> {
    let dir = home.join(".nxm").join("config");
    std::fs::create_dir_all(&dir)?;
    let contents = format!(
        "nxm_sec = false\n\n\
         [server]\nname = \"nxm-mcpservers-std\"\n\n\
         [workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\n\n\
         [http]\nbind = \"{bind}\"\n\n\
         [logging]\nlevel = \"{level}\"\n"
    );
    std::fs::write(dir.join("nxm-mcpservers-std.toml"), contents)
}

/// Writes a complete configuration with the given `logging.level` (default bind).
/// Does NOT include `nxm_sec = false`; used for stdio tests that test nxm_sec behavior.
pub fn write_config(home: &Path, level: &str) -> std::io::Result<()> {
    let dir = home.join(".nxm").join("config");
    std::fs::create_dir_all(&dir)?;
    let contents = format!(
        "[server]\nname = \"nxm-mcpservers-std\"\n\n\
         [workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\n\n\
         [http]\nbind = \"127.0.0.1:8080\"\n\n\
         [logging]\nlevel = \"{level}\"\n"
    );
    std::fs::write(dir.join("nxm-mcpservers-std.toml"), contents)
}

pub mod live;
#[allow(unused_imports)]
pub use live::*;

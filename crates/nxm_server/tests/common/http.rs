//! Manual HTTP/1.1 client and live-process helpers for the HTTP transport tests.
//!
//! No extra dependency: a `std` `TcpStream` is enough for the requests the tests
//! make (one request per connection, `Connection: close`).

use std::io::{Read, Write};
use std::net::SocketAddr;
use std::path::PathBuf;
use std::process::{Child, Command, ExitStatus, Stdio};
use std::sync::mpsc;
use std::time::{Duration, Instant};

use super::log_path;

/// One HTTP response.
#[derive(Debug)]
pub struct HttpResponse {
    /// Status code from the status line (e.g. 200).
    pub status: u16,
    /// Response headers with lower-cased names.
    pub headers: Vec<(String, String)>,
    /// Body bytes (everything after the header block).
    pub body: Vec<u8>,
}

impl HttpResponse {
    /// First header with the given (lower-cased) name.
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(header, _)| header == name)
            .map(|(_, value)| value.as_str())
    }

    /// `content-type` of the response, if present.
    pub fn content_type(&self) -> Option<&str> {
        self.header("content-type")
    }

    /// Body parsed as JSON.
    pub fn json(&self) -> Result<serde_json::Value, Box<dyn std::error::Error>> {
        Ok(serde_json::from_slice(&self.body)?)
    }

    /// Body parsed as a string.
    pub fn text(&self) -> Result<&str, Box<dyn std::error::Error>> {
        Ok(std::str::from_utf8(&self.body)?)
    }

    /// Parses a raw HTTP response into an `HttpResponse`.
    pub fn parse(raw: &[u8]) -> Result<HttpResponse, Box<dyn std::error::Error>> {
        parse_response(raw)
    }
}

/// Parses one raw HTTP response into status, headers and body.
fn parse_response(raw: &[u8]) -> Result<HttpResponse, Box<dyn std::error::Error>> {
    let text = std::str::from_utf8(raw)?;
    let (head, body) = text
        .split_once("\r\n\r\n")
        .ok_or("no header terminator in response")?;
    let mut lines = head.lines();
    let status_line = lines.next().ok_or("empty status line")?;
    let mut parts = status_line.split_whitespace();
    let _version = parts.next().ok_or("missing protocol version")?;
    let status: u16 = parts.next().ok_or("missing status code")?.parse()?;
    let mut headers = Vec::new();
    for line in lines {
        if let Some((name, value)) = line.split_once(':') {
            headers.push((name.trim().to_ascii_lowercase(), value.trim().to_owned()));
        }
    }
    Ok(HttpResponse {
        status,
        headers,
        body: body.as_bytes().to_vec(),
    })
}

/// Sends one HTTP request over a raw TCP connection, `Connection: close`.
///
/// Writes everything in one go, ignoring write errors; reads to end of stream
/// whatever arrives, even if reading fails halfway (a 413 response may be
/// queued while the big body is still rejected).
pub fn request(
    addr: SocketAddr,
    method: &str,
    path: &str,
    headers: &[(String, String)],
    body: &[u8],
) -> Result<HttpResponse, Box<dyn std::error::Error>> {
    let mut stream = std::net::TcpStream::connect(addr)?;
    let _ = stream.set_read_timeout(Some(Duration::from_secs(10)));
    let mut request = format!(
        "{method} {path} HTTP/1.1\r\nConnection: close\r\nContent-Length: {}\r\n",
        body.len()
    );
    for (name, value) in headers {
        request.push_str(&format!("{name}: {value}\r\n"));
    }
    request.push_str("\r\n");
    // Write errors are ignored: the server may reject the request body and
    // close the connection while the client is still writing.
    let _ = stream
        .write_all(request.as_bytes())
        .and_then(|_| stream.write_all(body));
    let mut raw = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&chunk[..n]),
            // The response may end mid-read (413, reset): keep what we have.
            Err(_) => break,
        }
    }
    parse_response(&raw)
}

/// Headers of a modern (2026-07-28) HTTP request: host, content type, accept,
/// protocol version, `Mcp-Method` and (for `tools/call`) `Mcp-Name`.
pub fn modern_headers(host: &str, method: &str, name: Option<&str>) -> Vec<(String, String)> {
    let mut headers = vec![
        ("Host".to_owned(), host.to_owned()),
        ("Content-Type".to_owned(), "application/json".to_owned()),
        (
            "Accept".to_owned(),
            "application/json, text/event-stream".to_owned(),
        ),
        ("MCP-Protocol-Version".to_owned(), "2026-07-28".to_owned()),
        ("Mcp-Method".to_owned(), method.to_owned()),
    ];
    if let Some(name) = name {
        headers.push(("Mcp-Name".to_owned(), name.to_owned()));
    }
    headers
}

/// What a closed [`HttpChild`] produced.
#[derive(Debug)]
pub struct FinalOutput {
    pub status: ExitStatus,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

/// A running server process started by a test, with stdin nulled.
///
/// A child still owned on drop (a failed assertion before [`HttpChild::finish`]
/// or [`HttpChild::wait_exit`]) is killed and reaped: an HTTP server never
/// exits by itself, so without this every failing test would leave it running.
pub struct HttpChild {
    child: Option<Child>,
    pid: u32,
    home: PathBuf,
}

impl Drop for HttpChild {
    fn drop(&mut self) {
        if let Some(mut child) = self.child.take() {
            let _ = child.kill();
            let _ = child.wait();
        }
    }
}

impl HttpChild {
    /// Returns the process ID of the child.
    pub fn pid(&self) -> u32 {
        self.pid
    }

    /// Starts the real binary with `home` as its home directory (`HOME`) and
    /// the given arguments, with stdin nulled.
    pub fn spawn(
        home: &std::path::Path,
        args: &[&str],
    ) -> Result<Self, Box<dyn std::error::Error>> {
        let child = Command::new(env!("CARGO_BIN_EXE_nxm_server"))
            .env("HOME", home)
            .args(args)
            .stdin(Stdio::null())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .spawn()?;
        Ok(Self {
            pid: child.id(),
            child: Some(child),
            home: home.to_path_buf(),
        })
    }

    /// Waits (up to 5 s) for the `listening addr=...` line in the log file and
    /// returns the address it carries. If it never appears the child is killed
    /// when `self` is dropped.
    pub fn addr(&mut self) -> Result<SocketAddr, Box<dyn std::error::Error>> {
        let deadline = Instant::now() + Duration::from_secs(5);
        loop {
            let log = std::fs::read_to_string(log_path(&self.home)).unwrap_or_default();
            for line in log.lines() {
                if let Some(pos) = line.find("listening addr=") {
                    let token = &line[pos + "listening addr=".len()..];
                    let addr = token.split([' ', '\t']).next().unwrap_or_default();
                    if let Ok(addr) = addr.parse::<SocketAddr>() {
                        return Ok(addr);
                    }
                }
            }
            if Instant::now() >= deadline {
                return Err(format!("no listening addr line within 5s; log:\n{log}").into());
            }
            std::thread::sleep(Duration::from_millis(50));
        }
    }

    /// Kills the child first if `kill` is set, waits for it (up to 20 s) and
    /// returns what it produced. The stdio/error tests pass `false`: the child
    /// exits by itself (stdin nulled) and exiting on its own is what they assert.
    pub fn finish(mut self, kill: bool) -> Result<FinalOutput, Box<dyn std::error::Error>> {
        if kill && let Some(child) = self.child.as_mut() {
            let _ = child.kill();
        }
        self.collect(Duration::from_secs(20))
    }

    /// Waits for the child to exit without killing it first, up to `timeout`.
    /// Returns the output if the child exits within the timeout; otherwise the
    /// child is killed and an error is returned.
    pub fn wait_exit(
        mut self,
        timeout: Duration,
    ) -> Result<FinalOutput, Box<dyn std::error::Error>> {
        self.collect(timeout)
    }

    /// Waits up to `timeout` for the exit; on timeout kills the child by pid,
    /// because the `Child` has moved to the waiting thread.
    fn collect(&mut self, timeout: Duration) -> Result<FinalOutput, Box<dyn std::error::Error>> {
        let child = self.child.take().ok_or("child already collected")?;
        let (tx, rx) = mpsc::channel();
        std::thread::spawn(move || {
            let _ = tx.send(child.wait_with_output());
        });
        match rx.recv_timeout(timeout) {
            Ok(Ok(output)) => Ok(FinalOutput {
                status: output.status,
                stdout: output.stdout,
                stderr: output.stderr,
            }),
            Ok(Err(e)) => Err(e.into()),
            Err(_) => {
                let _ = Command::new("kill")
                    .arg("-9")
                    .arg(self.pid.to_string())
                    .status();
                Err("server did not exit in time".into())
            }
        }
    }
}

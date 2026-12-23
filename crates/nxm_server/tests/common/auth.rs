//! OAuth test support: a JWKS stub server and the configuration files.

use std::io::{Read, Write};
use std::net::{SocketAddr, TcpListener, TcpStream};
use std::path::Path;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::thread::JoinHandle;
use std::time::Duration;

use super::jwt::{AUDIENCE, ISSUER, SCOPE};

/// Path of the Protected Resource Metadata for [`AUDIENCE`].
pub const METADATA_PATH: &str = "/.well-known/oauth-protected-resource/mcp";
/// URL of the Protected Resource Metadata for [`AUDIENCE`].
pub const METADATA_URL: &str = "https://mcp.example.com/.well-known/oauth-protected-resource/mcp";

/// A loopback HTTP server that answers every request with `200` and a fixed
/// JSON body, and counts the requests. The body can be replaced at runtime
/// with [`JwksStub::set_body`] (simulated key rotation). Stopped and joined on drop.
pub struct JwksStub {
    addr: SocketAddr,
    hits: Arc<AtomicUsize>,
    stop: Arc<AtomicBool>,
    body: Arc<Mutex<String>>,
    thread: Option<JoinHandle<()>>,
}

impl JwksStub {
    /// Starts serving `body` on `127.0.0.1:<free port>`.
    pub fn start(body: String) -> Result<Self, Box<dyn std::error::Error>> {
        let listener = TcpListener::bind("127.0.0.1:0")?;
        let addr = listener.local_addr()?;
        let hits = Arc::new(AtomicUsize::new(0));
        let stop = Arc::new(AtomicBool::new(false));
        let body = Arc::new(Mutex::new(body));
        let (thread_hits, thread_stop, thread_body) =
            (Arc::clone(&hits), Arc::clone(&stop), Arc::clone(&body));
        let thread = std::thread::spawn(move || {
            for stream in listener.incoming() {
                if thread_stop.load(Ordering::SeqCst) {
                    break;
                }
                if let Ok(stream) = stream {
                    thread_hits.fetch_add(1, Ordering::SeqCst);
                    let body = thread_body
                        .lock()
                        .unwrap_or_else(|e| e.into_inner())
                        .clone();
                    answer(stream, &body);
                }
            }
        });
        Ok(Self {
            addr,
            hits,
            stop,
            body,
            thread: Some(thread),
        })
    }

    /// The URL to write as `jwks_url`.
    pub fn url(&self) -> String {
        format!("http://{}/keys", self.addr)
    }

    /// Requests received so far.
    pub fn hits(&self) -> usize {
        self.hits.load(Ordering::SeqCst)
    }
    /// Replaces the served body, simulating a key rotation on the server.
    pub fn set_body(&self, body: String) {
        *self.body.lock().unwrap_or_else(|e| e.into_inner()) = body;
    }
}

impl Drop for JwksStub {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::SeqCst);
        // Wake the blocking `accept`; the thread sees `stop` and ends.
        let _ = TcpStream::connect_timeout(&self.addr, Duration::from_secs(1));
        if let Some(thread) = self.thread.take() {
            let _ = thread.join();
        }
    }
}

/// Reads the request head (bounded) and writes one complete response.
fn answer(mut stream: TcpStream, body: &str) {
    let _ = stream.set_read_timeout(Some(Duration::from_secs(2)));
    let mut head = Vec::new();
    let mut chunk = [0u8; 1024];
    while !head.windows(4).any(|w| w == b"\r\n\r\n") && head.len() < 16 * 1024 {
        match stream.read(&mut chunk) {
            Ok(0) | Err(_) => break,
            Ok(n) => head.extend_from_slice(&chunk[..n]),
        }
    }
    let response = format!(
        "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: {}\r\nconnection: close\r\n\r\n{body}",
        body.len()
    );
    let _ = stream.write_all(response.as_bytes());
}

/// A `jwks_url` on a loopback port where nothing listens.
pub fn closed_port_url() -> Result<String, Box<dyn std::error::Error>> {
    let port = TcpListener::bind("127.0.0.1:0")?.local_addr()?.port();
    Ok(format!("http://127.0.0.1:{port}/keys"))
}

fn write(home: &Path, contents: &str) -> std::io::Result<()> {
    let dir = home.join(".nxm").join("config");
    std::fs::create_dir_all(&dir)?;
    std::fs::write(dir.join("nxm-mcpservers-std.toml"), contents)
}

const BASE: &str = "[server]\nname = \"nxm-mcpservers-std\"\n\n\
                    [workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\n\n\
                    [http]\nbind = \"127.0.0.1:0\"\n\n";

/// Configuration with the default `nxm_sec` (security on) and no `[auth]`.
pub fn write_default_http_config(home: &Path) -> std::io::Result<()> {
    write(home, &format!("{BASE}[logging]\nlevel = \"info\"\n"))
}

/// Complete `[auth]` pointing at `jwks_url`; `nxm_sec = false` is written only
/// when `security` is false.
pub fn write_auth_config(
    home: &Path,
    security: bool,
    jwks_url: &str,
    level: &str,
) -> std::io::Result<()> {
    let flag = if security { "" } else { "nxm_sec = false\n\n" };
    write(
        home,
        &format!(
            "{flag}{BASE}[logging]\nlevel = \"{level}\"\n\n\
             [auth]\nissuer = \"{ISSUER}\"\naudience = \"{AUDIENCE}\"\n\
             jwks_url = \"{jwks_url}\"\nrequired_scopes = [\"{SCOPE}\"]\n"
        ),
    )
}

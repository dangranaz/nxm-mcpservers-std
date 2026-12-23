//! R2: HTTP with a half-open connection (only half headers sent), SIGTERM -> exit 0
//! within SHUTDOWN_GRACE + 3s.

mod common;

use common::http::{HttpChild, modern_headers};
use common::{TestResult, log_path, write_config_with_bind};
use nxm_server::SHUTDOWN_GRACE as GRACE;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::process::Command;
use std::time::{Duration, Instant};

const TOTAL_TIMEOUT: Duration = Duration::from_secs(5); // GRACE + 3s

#[test]
fn http_sigterm_with_half_open_connection_exits_zero() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config_with_bind(home.path(), "info", "127.0.0.1:0")?;

    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;

    // Open a TCP connection and send only partial HTTP headers (no \r\n\r\n)
    let mut stream = TcpStream::connect(addr)?;
    stream.set_read_timeout(Some(Duration::from_secs(10)))?;
    // Send only the request line and one header, no terminating \r\n\r\n
    stream.write_all(b"POST /mcp HTTP/1.1\r\nHost: localhost\r\n")?;
    stream.flush()?;

    // Give the server a moment to process the partial request
    std::thread::sleep(Duration::from_millis(100));

    // Send SIGTERM
    let started = Instant::now();
    let pid = child.pid();
    let _ = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status();

    // R3: while the shutdown is still pending (the half-open connection keeps it
    // open), a new connection gets no response: refused outright, or accepted and
    // then closed with 0 bytes. A server that keeps accepting would answer 200.
    let log_deadline = Instant::now() + Duration::from_secs(1);
    loop {
        let log = std::fs::read_to_string(log_path(home.path()))?;
        if log.contains("shutdown signal received") {
            break;
        }
        if Instant::now() >= log_deadline {
            return Err("shutdown signal line never appeared in the log".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    // Give the accept loop a moment to drop the listener after the signal.
    std::thread::sleep(Duration::from_millis(100));
    // Connection refused is fine too: the listener is gone. If the connection is
    // accepted, send a complete discover: a server that keeps accepting would
    // answer 200, so the response must be empty (0 bytes) either way.
    if let Ok(mut stream) = TcpStream::connect(addr) {
        stream.set_read_timeout(Some(Duration::from_secs(2)))?;
        let host = addr.to_string();
        let body = common::modern(1, "server/discover", serde_json::json!({}));
        let headers = modern_headers(&host, "server/discover", None);
        let mut req = format!("POST /mcp HTTP/1.1\r\nContent-Length: {}\r\n", body.len());
        for (name, value) in &headers {
            req.push_str(&format!("{name}: {value}\r\n"));
        }
        req.push_str("\r\n");
        stream.write_all(req.as_bytes())?;
        stream.write_all(body.as_bytes())?;
        stream.flush()?;
        let mut raw = Vec::new();
        let mut chunk = [0u8; 8192];
        loop {
            match stream.read(&mut chunk) {
                Ok(0) => break,
                Ok(n) => raw.extend_from_slice(&chunk[..n]),
                // Timeout/reset while waiting: still no response.
                Err(_) => break,
            }
        }
        assert!(
            raw.is_empty(),
            "new connection got a response during shutdown: {raw:?}"
        );
    }

    // Wait for exit with timeout (GRACE + 3s)
    let output = child.wait_exit(TOTAL_TIMEOUT)?;
    let elapsed = started.elapsed();

    assert_eq!(
        output.status.code(),
        Some(0),
        "exit code should be 0, got {:?}: {:?}",
        output.status.code(),
        output
    );
    assert!(
        elapsed <= TOTAL_TIMEOUT,
        "shutdown took too long: {:?} (max {:?})",
        elapsed,
        TOTAL_TIMEOUT
    );
    assert!(
        elapsed >= GRACE,
        "shutdown should wait at least GRACE: {:?}",
        elapsed
    );

    // Check log for shutdown signal line
    let log = std::fs::read_to_string(log_path(home.path()))?;
    assert!(
        log.contains("shutdown signal received signal=SIGTERM"),
        "log should contain shutdown signal line: {log}"
    );

    Ok(())
}

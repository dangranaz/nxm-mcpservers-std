//! R2: slow body → 408 after at least REQUEST_TIMEOUT and before REQUEST_TIMEOUT + 3 s,
//! with both security headers; then connection closed.
//! R3: after 408 log contains WARN nxm_server::http: request timed out and does not contain
//! the sent body ("jsonrpc"). Normal requests unchanged (existing HTTP tests pass).

mod common;

use common::http::{HttpChild, HttpResponse, modern_headers, request};
use common::{TestResult, log_path, write_config_with_bind};
use nxm_server::REQUEST_TIMEOUT;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

#[test]
fn http_request_timeout_slow_body() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config_with_bind(home.path(), "info", "127.0.0.1:0")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;
    let host = addr.to_string();

    // Build a request with complete headers (Content-Length: 100) but only send 10 bytes of body
    // No Connection: close — the server must close the connection after the 408.
    let body = b"jsonrpc: slow body";
    let request_headers = format!(
        "POST /mcp HTTP/1.1\r\n\
         Host: {host}\r\n\
         Content-Type: application/json\r\n\
         Accept: application/json, text/event-stream\r\n\
         MCP-Protocol-Version: 2026-07-28\r\n\
         Mcp-Method: server/discover\r\n\
         Content-Length: 100\r\n\
         \r\n"
    );

    let mut stream = TcpStream::connect(addr)?;
    // Set read timeout to REQUEST_TIMEOUT + 5s to ensure we can read the 408 response
    stream.set_read_timeout(Some(REQUEST_TIMEOUT + Duration::from_secs(5)))?;

    // Write complete headers
    stream.write_all(request_headers.as_bytes())?;
    // Write only 10 bytes of body (less than Content-Length)
    stream.write_all(&body[..10])?;

    // Measure when we get the first byte of response
    let start = Instant::now();
    let mut raw = Vec::new();
    let mut chunk = [0u8; 8192];

    // Read until the server closes the connection (Ok(0)).
    // Any read error is a test failure — we want to assert the server closes cleanly.
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break, // server closed the connection
            Ok(n) => {
                raw.extend_from_slice(&chunk[..n]);
            }
            Err(e) => {
                return Err(format!("read error before server closed connection: {e}").into());
            }
        }
    }
    let elapsed = start.elapsed();

    let response = HttpResponse::parse(&raw)?;

    // Check status is 408
    assert_eq!(response.status, 408, "expected 408, got {:?}", response);

    // Check timing: at least REQUEST_TIMEOUT, before REQUEST_TIMEOUT + 3s
    assert!(
        elapsed >= REQUEST_TIMEOUT,
        "408 arrived too early: {:?} < {:?}",
        elapsed,
        REQUEST_TIMEOUT
    );
    assert!(
        elapsed < REQUEST_TIMEOUT + Duration::from_secs(3),
        "408 arrived too late: {:?} >= {:?}",
        elapsed,
        REQUEST_TIMEOUT + Duration::from_secs(3)
    );

    // Check security headers on 408
    assert_eq!(
        response.header("x-content-type-options"),
        Some("nosniff"),
        "missing x-content-type-options on 408: {response:?}"
    );
    assert_eq!(
        response.header("cache-control"),
        Some("no-store"),
        "missing cache-control on 408: {response:?}"
    );

    // Connection closed by server verified by the loop above breaking on Ok(0)

    // Check log contains WARN "request timed out" without the body content
    let log = std::fs::read_to_string(log_path(home.path()))?;
    assert!(
        log.contains("WARN nxm_server::http: request timed out"),
        "log missing WARN request timed out:\n{log}"
    );
    assert!(!log.contains("jsonrpc"), "log contains sent body:\n{log}");
    // The timeout line carries no fields: no URI, method or headers of the request.
    let line = log
        .lines()
        .find(|l| l.contains("request timed out"))
        .ok_or("no timeout line")?;
    assert!(
        line.ends_with("WARN nxm_server::http: request timed out"),
        "timeout line must carry no request data: {line}"
    );
    assert!(
        !log.contains("/mcp"),
        "log contains the request URI:\n{log}"
    );

    let _ = child.finish(true)?;
    Ok(())
}

#[test]
fn http_normal_requests_still_work() -> TestResult {
    // This test ensures normal requests still work (existing HTTP tests pass)
    let home = tempfile::tempdir()?;
    write_config_with_bind(home.path(), "info", "127.0.0.1:0")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;
    let host = addr.to_string();
    let body = common::modern(1, "server/discover", serde_json::json!({}));

    let headers = modern_headers(&host, "server/discover", None);
    let response = request(addr, "POST", "/mcp", &headers, body.as_bytes())?;
    assert_eq!(response.status, 200, "{:?}", response);
    assert_eq!(response.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(response.header("cache-control"), Some("no-store"));

    let _ = child.finish(true)?;
    Ok(())
}

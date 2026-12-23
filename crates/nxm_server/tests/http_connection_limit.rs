//! R2: with `MAX_CONNECTIONS` connections occupied, one more connection is
//! closed within 1 s without a response and the log has
//! `WARN nxm_server::http: connection limit reached`; after the occupied
//! connections are closed, a discover answers `200` within 2 s.

mod common;

use common::http::{HttpChild, modern_headers, request};
use common::{TestResult, log_path, write_config_with_bind};
use nxm_server::MAX_CONNECTIONS;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

#[test]
fn http_connection_limit_reached() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config_with_bind(home.path(), "info", "127.0.0.1:0")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;
    let host = addr.to_string();

    // Occupy every permit: each connection sends only the request line, so the
    // server keeps waiting for the rest of the headers and holds the permit.
    let mut occupied = Vec::new();
    for _ in 0..MAX_CONNECTIONS {
        let mut stream = TcpStream::connect(addr)?;
        stream.set_read_timeout(Some(Duration::from_secs(10)))?;
        stream.write_all(format!("POST /mcp HTTP/1.1\r\nHost: {host}\r\n").as_bytes())?;
        stream.flush()?;
        occupied.push(stream);
    }

    // One more connection: closed within 1 s, without any response.
    let mut extra = TcpStream::connect(addr)?;
    extra.set_read_timeout(Some(Duration::from_secs(2)))?;
    let start = Instant::now();
    let mut raw = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match extra.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&chunk[..n]),
            Err(e) => return Err(format!("limit connection not closed in time: {e}").into()),
        }
    }
    let elapsed = start.elapsed();
    assert!(
        raw.is_empty(),
        "connection beyond the limit got a response: {raw:?}"
    );
    assert!(
        elapsed < Duration::from_secs(1),
        "connection beyond the limit closed too late: {elapsed:?}"
    );

    let log = std::fs::read_to_string(log_path(home.path()))?;
    assert!(
        log.contains("WARN nxm_server::http: connection limit reached"),
        "log missing the connection limit warning:\n{log}"
    );

    // Free the permits ourselves (do not wait for the header timeout) and check
    // that a discover answers 200 within 2 s.
    drop(occupied);
    let body = common::modern(1, "server/discover", serde_json::json!({}));
    let headers = modern_headers(&host, "server/discover", None);
    let deadline = Instant::now() + Duration::from_secs(2);
    let mut response = None;
    while Instant::now() < deadline {
        if let Ok(r) = request(addr, "POST", "/mcp", &headers, body.as_bytes()) {
            response = Some(r);
            break;
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    let response = response.ok_or("no discover response within 2 s after freeing the permits")?;
    assert_eq!(response.status, 200, "{response:?}");

    let _ = child.finish(true)?;
    Ok(())
}

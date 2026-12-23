//! R1: a connection that sends only half of the headers, and a connection that
//! sends nothing at all, are closed by the server (0 bytes read, no response)
//! after at least `HEADER_READ_TIMEOUT` and before `HEADER_READ_TIMEOUT + 3 s`.

mod common;

use common::http::HttpChild;
use common::{TestResult, write_config_with_bind};
use nxm_server::HEADER_READ_TIMEOUT;
use std::io::{Read, Write};
use std::net::TcpStream;
use std::time::{Duration, Instant};

/// Reads until the server closes the connection; any read error (e.g. the read
/// timeout expiring because the server never closes) fails the test.
fn read_until_close(
    stream: &mut TcpStream,
    start: Instant,
) -> Result<(Vec<u8>, Duration), Box<dyn std::error::Error>> {
    let mut raw = Vec::new();
    let mut chunk = [0u8; 8192];
    loop {
        match stream.read(&mut chunk) {
            Ok(0) => break,
            Ok(n) => raw.extend_from_slice(&chunk[..n]),
            Err(e) => return Err(format!("read error before the server closed: {e}").into()),
        }
    }
    Ok((raw, start.elapsed()))
}

/// The server closed the connection with no response, inside the time window.
fn assert_closed_in_window(raw: &[u8], elapsed: Duration) -> TestResult {
    assert!(
        raw.is_empty(),
        "server sent a response instead of closing: {raw:?}"
    );
    assert!(
        elapsed >= HEADER_READ_TIMEOUT,
        "closed too early: {elapsed:?} < {HEADER_READ_TIMEOUT:?}"
    );
    assert!(
        elapsed < HEADER_READ_TIMEOUT + Duration::from_secs(3),
        "closed too late: {elapsed:?} >= {:?}",
        HEADER_READ_TIMEOUT + Duration::from_secs(3)
    );
    Ok(())
}

#[test]
fn http_half_headers_closed_after_header_timeout() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config_with_bind(home.path(), "info", "127.0.0.1:0")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;

    let mut stream = TcpStream::connect(addr)?;
    stream.set_read_timeout(Some(HEADER_READ_TIMEOUT + Duration::from_secs(5)))?;
    // Only the request line and one header, no terminating \r\n\r\n.
    stream.write_all(b"POST /mcp HTTP/1.1\r\nHost: localhost\r\n")?;
    stream.flush()?;
    let start = Instant::now();
    let (raw, elapsed) = read_until_close(&mut stream, start)?;
    assert_closed_in_window(&raw, elapsed)?;

    let _ = child.finish(true)?;
    Ok(())
}

#[test]
fn http_silent_connection_closed_after_header_timeout() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config_with_bind(home.path(), "info", "127.0.0.1:0")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;

    let mut stream = TcpStream::connect(addr)?;
    stream.set_read_timeout(Some(HEADER_READ_TIMEOUT + Duration::from_secs(5)))?;
    // Nothing is sent at all.
    let start = Instant::now();
    let (raw, elapsed) = read_until_close(&mut stream, start)?;
    assert_closed_in_window(&raw, elapsed)?;

    let _ = child.finish(true)?;
    Ok(())
}

//! R2: hostile `Origin` and `Host` are rejected, loopback origin/host are served.

mod common;

use common::http::{HttpChild, request};
use common::{TestResult, write_config_with_bind};

#[test]
fn http_rejects_hostile_origin_and_host() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config_with_bind(home.path(), "info", "127.0.0.1:0")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;
    let host = addr.to_string();
    let body = common::modern(1, "server/discover", serde_json::json!({}));

    // Hostile Origin: rejected.
    let headers = vec![
        ("Host".to_owned(), host.clone()),
        ("Content-Type".to_owned(), "application/json".to_owned()),
        (
            "Accept".to_owned(),
            "application/json, text/event-stream".to_owned(),
        ),
        ("MCP-Protocol-Version".to_owned(), "2026-07-28".to_owned()),
        ("Mcp-Method".to_owned(), "server/discover".to_owned()),
        ("Origin".to_owned(), "http://evil.example".to_owned()),
    ];
    let response = request(addr, "POST", "/mcp", &headers, body.as_bytes())?;
    assert_eq!(response.status, 403, "{:?}", response);

    // Loopback Origin: served.
    let headers = vec![
        ("Host".to_owned(), host.clone()),
        ("Content-Type".to_owned(), "application/json".to_owned()),
        (
            "Accept".to_owned(),
            "application/json, text/event-stream".to_owned(),
        ),
        ("MCP-Protocol-Version".to_owned(), "2026-07-28".to_owned()),
        ("Mcp-Method".to_owned(), "server/discover".to_owned()),
        ("Origin".to_owned(), "http://localhost:3000".to_owned()),
    ];
    let response = request(addr, "POST", "/mcp", &headers, body.as_bytes())?;
    assert_eq!(response.status, 200, "{:?}", response);

    // Hostile Host: rejected.
    let headers = vec![
        ("Host".to_owned(), "evil.example".to_owned()),
        ("Content-Type".to_owned(), "application/json".to_owned()),
        (
            "Accept".to_owned(),
            "application/json, text/event-stream".to_owned(),
        ),
        ("MCP-Protocol-Version".to_owned(), "2026-07-28".to_owned()),
        ("Mcp-Method".to_owned(), "server/discover".to_owned()),
    ];
    let response = request(addr, "POST", "/mcp", &headers, body.as_bytes())?;
    assert_eq!(response.status, 403, "{:?}", response);

    let _ = child.finish(true)?;
    Ok(())
}

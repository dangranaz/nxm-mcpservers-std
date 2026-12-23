//! R3: body over the limit gets 413; GET /mcp gets 405; POST /altro gets 404.

mod common;

use common::http::{HttpChild, request};
use common::{TestResult, write_config_with_bind};
use nxm_server::MAX_HTTP_BODY_BYTES;

#[test]
fn http_enforces_body_limit_and_routes() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config_with_bind(home.path(), "info", "127.0.0.1:0")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;
    let host = addr.to_string();
    let body = common::modern(1, "server/discover", serde_json::json!({}));

    let headers = vec![
        ("Host".to_owned(), host.clone()),
        ("Content-Type".to_owned(), "application/json".to_owned()),
        (
            "Accept".to_owned(),
            "application/json, text/event-stream".to_owned(),
        ),
        ("MCP-Protocol-Version".to_owned(), "2026-07-28".to_owned()),
        ("Mcp-Method".to_owned(), "server/discover".to_owned()),
    ];

    // Body one byte over the limit: 413.
    let oversized = vec![b'x'; MAX_HTTP_BODY_BYTES + 1];
    let response = request(addr, "POST", "/mcp", &headers, &oversized)?;
    assert_eq!(response.status, 413, "{:?}", response);

    // GET /mcp: 405.
    let response = request(addr, "GET", "/mcp", &headers, b"")?;
    assert_eq!(response.status, 405, "{:?}", response);

    // POST /altro: 404.
    let response = request(addr, "POST", "/altro", &headers, body.as_bytes())?;
    assert_eq!(response.status, 404, "{:?}", response);

    let _ = child.finish(true)?;
    Ok(())
}

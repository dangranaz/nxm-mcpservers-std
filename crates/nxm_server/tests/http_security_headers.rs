//! R1: x-content-type-options: nosniff and cache-control: no-store on
//! 200 discover, 403 hostile Origin, 404 POST /altro, 405 GET /mcp, 413 body over limit.

mod common;

use common::http::{HttpChild, modern_headers, request};
use common::{TestResult, write_config_with_bind};
use nxm_server::MAX_HTTP_BODY_BYTES;

#[test]
fn http_security_headers_on_all_responses() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config_with_bind(home.path(), "info", "127.0.0.1:0")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;
    let host = addr.to_string();
    let body = common::modern(1, "server/discover", serde_json::json!({}));

    // Helper to check both security headers are present
    let check_headers = |response: &common::http::HttpResponse, context: &str| {
        assert_eq!(
            response.header("x-content-type-options"),
            Some("nosniff"),
            "{context}: missing x-content-type-options: {response:?}"
        );
        assert_eq!(
            response.header("cache-control"),
            Some("no-store"),
            "{context}: missing cache-control: {response:?}"
        );
    };

    // 200 discover
    let headers = modern_headers(&host, "server/discover", None);
    let response = request(addr, "POST", "/mcp", &headers, body.as_bytes())?;
    assert_eq!(response.status, 200, "{:?}", response);
    check_headers(&response, "200 discover");

    // 403 hostile Origin
    let mut headers = modern_headers(&host, "server/discover", None);
    headers.push(("Origin".to_owned(), "http://evil.example".to_owned()));
    let response = request(addr, "POST", "/mcp", &headers, body.as_bytes())?;
    assert_eq!(response.status, 403, "{:?}", response);
    check_headers(&response, "403 hostile Origin");

    // 404 POST /altro
    let headers = modern_headers(&host, "server/discover", None);
    let response = request(addr, "POST", "/altro", &headers, body.as_bytes())?;
    assert_eq!(response.status, 404, "{:?}", response);
    check_headers(&response, "404 POST /altro");

    // 405 GET /mcp
    let headers = modern_headers(&host, "server/discover", None);
    let response = request(addr, "GET", "/mcp", &headers, b"")?;
    assert_eq!(response.status, 405, "{:?}", response);
    check_headers(&response, "405 GET /mcp");

    // 413 body over limit
    let oversized = vec![b'x'; MAX_HTTP_BODY_BYTES + 1];
    let headers = modern_headers(&host, "server/discover", None);
    let response = request(addr, "POST", "/mcp", &headers, &oversized)?;
    assert_eq!(response.status, 413, "{:?}", response);
    check_headers(&response, "413 body over limit");

    let _ = child.finish(true)?;
    Ok(())
}

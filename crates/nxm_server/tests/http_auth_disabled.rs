//! R4: with `nxm_sec = false` the HTTP transport ignores `[auth]`: no JWKS
//! download, no token check, no metadata route.

mod common;

use common::auth::{JwksStub, METADATA_PATH, write_auth_config};
use common::http::{HttpChild, modern_headers, request};
use common::{TestResult, modern};
use serde_json::json;

#[test]
fn security_off_skips_jwks_token_and_metadata() -> TestResult {
    let home = tempfile::tempdir()?;
    // Not a JWKS at all: the server must start because it never asks for it.
    let stub = JwksStub::start("not json".to_owned())?;
    write_auth_config(home.path(), false, &stub.url(), "info")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;
    let host = addr.to_string();

    let body = modern(1, "server/discover", json!({}));
    let headers = modern_headers(&host, "server/discover", None);
    let response = request(addr, "POST", "/mcp", &headers, body.as_bytes())?;
    assert_eq!(response.status, 200, "{response:?}");
    assert!(response.header("www-authenticate").is_none());

    let headers = vec![("Host".to_owned(), host)];
    let response = request(addr, "GET", METADATA_PATH, &headers, b"")?;
    assert_eq!(response.status, 404, "{response:?}");

    assert_eq!(stub.hits(), 0, "the JWKS was requested with security off");
    child.finish(true)?;
    Ok(())
}

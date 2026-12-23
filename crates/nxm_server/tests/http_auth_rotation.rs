//! R5: on the HTTP transport, a token with an unknown `kid` triggers exactly
//! one JWKS re-download (the server uses the 60 s constant), and a `kid` that
//! stays unknown within the interval is rejected without a new download.

mod common;

use std::net::SocketAddr;

use common::TestResult;
use common::auth::{JwksStub, METADATA_URL, write_auth_config};
use common::http::{HttpChild, HttpResponse, modern_headers, request};
use common::jwt::{
    KID2, SCOPE, claims, jwks_json, jwks_json_two_keys, sign, sign_with_other_key_and_kid,
};
use common::{log_path, modern};
use serde_json::json;

/// A `kid` that is never published: within the 60 s interval it must not
/// trigger a new download.
const KID_UNKNOWN: &str = "rsa9";

/// `POST /mcp` with a modern `server/discover` and the given `Authorization`.
fn discover(
    addr: SocketAddr,
    authorization: &str,
) -> Result<HttpResponse, Box<dyn std::error::Error>> {
    let mut headers = modern_headers(&addr.to_string(), "server/discover", None);
    headers.push(("Authorization".to_owned(), authorization.to_owned()));
    let body = modern(1, "server/discover", json!({}));
    let response = request(addr, "POST", "/mcp", &headers, body.as_bytes())?;
    assert_eq!(
        response.header("x-content-type-options"),
        Some("nosniff"),
        "{response:?}"
    );
    assert_eq!(
        response.header("cache-control"),
        Some("no-store"),
        "{response:?}"
    );
    Ok(response)
}

#[test]
fn unknown_kid_triggers_exactly_one_refresh() -> TestResult {
    let home = tempfile::tempdir()?;
    // Startup JWKS: rsa1 only.
    let stub = JwksStub::start(jwks_json()?)?;
    write_auth_config(home.path(), true, &stub.url(), "info")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;

    // Known key: 200, and the only request so far is the startup download.
    let token = sign(&claims(SCOPE)?)?;
    let response = discover(addr, &format!("Bearer {token}"))?;
    assert_eq!(response.status, 200, "{response:?}");
    assert_eq!(stub.hits(), 1, "the startup JWKS download");

    // Simulated rotation: the stub now also publishes rsa2.
    stub.set_body(jwks_json_two_keys()?);

    // A token signed with rsa2 → one refresh, then 200.
    let rotated = sign_with_other_key_and_kid(&claims(SCOPE)?, KID2)?;
    let response = discover(addr, &format!("Bearer {rotated}"))?;
    assert_eq!(response.status, 200, "{response:?}");
    assert!(response.json()?["result"]["supportedVersions"].is_array());
    assert_eq!(
        stub.hits(),
        2,
        "the unknown kid must trigger exactly one download"
    );

    let log = std::fs::read_to_string(log_path(home.path()))?;
    assert!(
        log.contains("INFO nxm_auth::jwks: JWKS refreshed"),
        "no refresh logged:\n{log}"
    );

    // A kid that stays unknown within the 60 s interval: 401, no new download.
    let foreign = sign_with_other_key_and_kid(&claims(SCOPE)?, KID_UNKNOWN)?;
    let response = discover(addr, &format!("Bearer {foreign}"))?;
    assert_eq!(response.status, 401, "{response:?}");
    let invalid = format!(r#"Bearer error="invalid_token", resource_metadata="{METADATA_URL}""#);
    assert_eq!(
        response.header("www-authenticate"),
        Some(invalid.as_str()),
        "{response:?}"
    );
    assert_eq!(
        stub.hits(),
        2,
        "within the interval there must be no new download"
    );

    child.finish(true)?;
    Ok(())
}

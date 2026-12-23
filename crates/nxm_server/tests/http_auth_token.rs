//! R3: with security on, `/mcp` needs a valid bearer token. Every rejection
//! carries the exact `WWW-Authenticate` challenge of MCP 2026-07-28, and no
//! token reaches the log, even at `trace`.

mod common;

use std::net::SocketAddr;

use common::auth::{JwksStub, METADATA_URL, write_auth_config};
use common::http::{HttpChild, HttpResponse, modern_headers, request};
use common::jwt::{SCOPE, claims, now, sign, sign_with_other_key};
use common::{TestResult, log_path, modern};
use serde_json::json;

/// `POST /mcp` with a modern `server/discover` and the given `Authorization`.
fn discover(
    addr: SocketAddr,
    authorization: Option<&str>,
) -> Result<HttpResponse, Box<dyn std::error::Error>> {
    let mut headers = modern_headers(&addr.to_string(), "server/discover", None);
    if let Some(value) = authorization {
        headers.push(("Authorization".to_owned(), value.to_owned()));
    }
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

/// Expects `status` and exactly `challenge` as `WWW-Authenticate`.
fn assert_rejected(response: &HttpResponse, status: u16, challenge: &str) {
    assert_eq!(response.status, status, "{response:?}");
    assert_eq!(
        response.header("www-authenticate"),
        Some(challenge),
        "{response:?}"
    );
}

#[test]
fn valid_token_reaches_the_mcp_server() -> TestResult {
    let home = tempfile::tempdir()?;
    let stub = JwksStub::start(common::jwt::jwks_json()?)?;
    write_auth_config(home.path(), true, &stub.url(), "info")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;

    let token = sign(&claims(SCOPE)?)?;
    let response = discover(addr, Some(&format!("Bearer {token}")))?;
    assert_eq!(response.status, 200, "{response:?}");
    assert!(response.header("www-authenticate").is_none());
    assert!(response.json()?["result"]["supportedVersions"].is_array());
    child.finish(true)?;
    Ok(())
}

#[test]
fn rejections_carry_exact_challenges_and_no_token_is_logged() -> TestResult {
    let home = tempfile::tempdir()?;
    let stub = JwksStub::start(common::jwt::jwks_json()?)?;
    write_auth_config(home.path(), true, &stub.url(), "trace")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;

    let missing = format!(r#"Bearer resource_metadata="{METADATA_URL}", scope="{SCOPE}""#);
    let malformed =
        format!(r#"Bearer error="invalid_request", resource_metadata="{METADATA_URL}""#);
    let invalid = format!(r#"Bearer error="invalid_token", resource_metadata="{METADATA_URL}""#);
    let scope = format!(
        r#"Bearer error="insufficient_scope", scope="{SCOPE}", resource_metadata="{METADATA_URL}""#
    );

    assert_rejected(&discover(addr, None)?, 401, &missing);
    assert_rejected(&discover(addr, Some("Basic abc"))?, 401, &missing);
    assert_rejected(&discover(addr, Some("Bearer a,b"))?, 400, &malformed);

    let mut expired = claims(SCOPE)?;
    expired["exp"] = json!(now()? - 120);
    let mut foreign = claims(SCOPE)?;
    foreign["aud"] = json!("https://other.example.com/mcp");
    let tokens = [
        "abc.def.ghi".to_owned(),
        sign(&expired)?,
        sign(&foreign)?,
        sign_with_other_key(&claims(SCOPE)?)?,
    ];
    for token in &tokens {
        assert_rejected(
            &discover(addr, Some(&format!("Bearer {token}")))?,
            401,
            &invalid,
        );
    }
    let other_scope = sign(&claims("other")?)?;
    assert_rejected(
        &discover(addr, Some(&format!("Bearer {other_scope}")))?,
        403,
        &scope,
    );

    child.finish(true)?;
    let log = std::fs::read_to_string(log_path(home.path()))?;
    assert!(
        log.contains("request rejected"),
        "no rejection was logged:\n{log}"
    );
    assert!(
        !log.contains("Bearer "),
        "an Authorization value is in the log:\n{log}"
    );
    for token in tokens.iter().chain([&other_scope]) {
        let signature = token.rsplit('.').next().unwrap_or(token);
        assert!(!log.contains(signature), "a token is in the log:\n{log}");
    }
    Ok(())
}

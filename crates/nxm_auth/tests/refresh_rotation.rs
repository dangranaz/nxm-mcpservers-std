//! Rotation tests (R1, R2): a token with an unknown `kid` triggers exactly one
//! JWKS re-download; known keys and non-`UnknownKey` errors never touch the
//! network. The initial set is in memory with the RSA key only; the stub
//! publishes the full `jwks()` (the "rotation" adds `ec1`).

mod common;

use std::time::Duration;

use common::stub::{StubResponse, StubServer};
use common::{TEST_AUDIENCE, TEST_ISSUER, claims_valid, jwks, jwks_rsa_only, sign_es, sign_rs};
use nxm_auth::{AuthError, InvalidReason, JwksFetcher, RefreshingValidator, ValidatorSettings};
use serde_json::json;

/// Test minimum interval between downloads (CONTEXT decision: 300 ms).
const MIN_INTERVAL: Duration = Duration::from_millis(300);

/// Any wait in these tests is bounded (HANDOFF: no unbounded waits).
const WAIT: Duration = Duration::from_secs(5);

fn settings() -> ValidatorSettings {
    ValidatorSettings {
        issuer: TEST_ISSUER.to_string(),
        audience: TEST_AUDIENCE.to_string(),
        required_scopes: vec!["mcp:tools".to_string()],
    }
}

fn unix_now() -> Result<u64, Box<dyn std::error::Error>> {
    Ok(std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs())
}

#[tokio::test(flavor = "multi_thread")]
async fn known_kid_and_expired_token_never_fetch() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = StubServer::new().await?;
    server.respond(
        "/keys",
        StubResponse::ok_json(&serde_json::to_string(&jwks()?)?),
    );
    server.start();

    let validator = RefreshingValidator::new(
        settings(),
        &jwks_rsa_only()?,
        JwksFetcher::new(&server.url("/keys"))?,
        MIN_INTERVAL,
    )?;

    // R1: known kid → Ok, zero requests.
    let token = sign_rs(&claims_valid()?)?;
    let access = tokio::time::timeout(WAIT, validator.validate(&token))
        .await
        .map_err(|_| "validate timed out")??;
    assert_eq!(access.scopes, vec!["mcp:tools".to_string()]);
    assert_eq!(
        server.request_count("/keys"),
        0,
        "a known kid must not download the JWKS"
    );

    // R1: expired token with a known kid → Expired, zero requests (no refresh
    // for anything but UnknownKey).
    let mut claims = claims_valid()?;
    claims["exp"] = json!(unix_now()? - 120);
    let expired = sign_rs(&claims)?;
    let result = tokio::time::timeout(WAIT, validator.validate(&expired))
        .await
        .map_err(|_| "validate timed out")?;
    match result {
        Err(AuthError::InvalidToken(InvalidReason::Expired)) => {}
        other => unreachable!("expired with a known kid must be Expired, got: {other:?}"),
    }
    assert_eq!(
        server.request_count("/keys"),
        0,
        "an expired token must not download the JWKS"
    );

    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn unknown_kid_downloads_once_then_validates() -> Result<(), Box<dyn std::error::Error>> {
    // Initial set: rsa1 only. The stub publishes rsa1 + ec1 ("rotation").
    let mut server = StubServer::new().await?;
    server.respond(
        "/keys",
        StubResponse::ok_json(&serde_json::to_string(&jwks()?)?),
    );
    server.start();

    let validator = RefreshingValidator::new(
        settings(),
        &jwks_rsa_only()?,
        JwksFetcher::new(&server.url("/keys"))?,
        MIN_INTERVAL,
    )?;

    // R2: ES256 (ec1, not in the initial set) → one request and Ok.
    let token = sign_es(&claims_valid()?)?;
    let access = tokio::time::timeout(WAIT, validator.validate(&token))
        .await
        .map_err(|_| "validate timed out")??;
    assert_eq!(access.scopes, vec!["mcp:tools".to_string()]);
    assert_eq!(
        server.request_count("/keys"),
        1,
        "an unknown kid must download the JWKS exactly once"
    );

    // R2: a second ES256 right after → Ok with no further requests.
    let token2 = sign_es(&claims_valid()?)?;
    let access2 = tokio::time::timeout(WAIT, validator.validate(&token2))
        .await
        .map_err(|_| "validate timed out")??;
    assert_eq!(access2.scopes, vec!["mcp:tools".to_string()]);
    assert_eq!(
        server.request_count("/keys"),
        1,
        "the rotated key must not download the JWKS again"
    );

    server.stop().await;
    Ok(())
}

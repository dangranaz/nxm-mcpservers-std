//! Refresh-limit tests (R3, R4): the minimum interval between downloads, one
//! shared download for concurrent requests, and keys kept when the refresh
//! fails (fetch error or unusable JWKS).

mod common;

use std::sync::Arc;
use std::time::Duration;

use common::stub::{StubResponse, StubServer};
use common::{TEST_AUDIENCE, TEST_ISSUER, claims_valid, jwks, jwks_rsa_only, sign_es, sign_rs};
use nxm_auth::{AuthError, InvalidReason, JwksFetcher, RefreshingValidator, ValidatorSettings};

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

fn is_unknown_key(result: &Result<nxm_auth::AccessToken, AuthError>) -> bool {
    matches!(
        result,
        Err(AuthError::InvalidToken(InvalidReason::UnknownKey))
    )
}

#[tokio::test(flavor = "multi_thread")]
async fn min_interval_limits_downloads() -> Result<(), Box<dyn std::error::Error>> {
    // The stub publishes only rsa1 (no ec1): the rotation never succeeds.
    let mut server = StubServer::new().await?;
    server.respond(
        "/keys",
        StubResponse::ok_json(&serde_json::to_string(&jwks_rsa_only()?)?),
    );
    server.start();

    let validator = RefreshingValidator::new(
        settings(),
        &jwks_rsa_only()?,
        JwksFetcher::new(&server.url("/keys"))?,
        MIN_INTERVAL,
    )?;

    // First unknown kid: one download, still UnknownKey (the set did not change).
    let token = sign_es(&claims_valid()?)?;
    let result = tokio::time::timeout(WAIT, validator.validate(&token))
        .await
        .map_err(|_| "validate timed out")?;
    assert!(
        is_unknown_key(&result),
        "an ES256 token must stay UnknownKey, got: {result:?}"
    );
    assert_eq!(server.request_count("/keys"), 1);

    // Right after (within MIN_INTERVAL): no new download.
    let token2 = sign_es(&claims_valid()?)?;
    let result2 = tokio::time::timeout(WAIT, validator.validate(&token2))
        .await
        .map_err(|_| "validate timed out")?;
    assert!(is_unknown_key(&result2));
    assert_eq!(
        server.request_count("/keys"),
        1,
        "within the minimum interval there must be no new download"
    );

    // After 400 ms (> 300 ms): a new download is allowed.
    tokio::time::sleep(Duration::from_millis(400)).await;
    let token3 = sign_es(&claims_valid()?)?;
    let result3 = tokio::time::timeout(WAIT, validator.validate(&token3))
        .await
        .map_err(|_| "validate timed out")?;
    assert!(is_unknown_key(&result3));
    assert_eq!(
        server.request_count("/keys"),
        2,
        "after the minimum interval a new download must be allowed"
    );

    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn concurrent_unknown_kids_share_one_download() -> Result<(), Box<dyn std::error::Error>> {
    // The stub publishes the full JWKS: the rotation succeeds for everyone.
    let mut server = StubServer::new().await?;
    server.respond(
        "/keys",
        StubResponse::ok_json(&serde_json::to_string(&jwks()?)?),
    );
    server.start();

    let validator = Arc::new(RefreshingValidator::new(
        settings(),
        &jwks_rsa_only()?,
        JwksFetcher::new(&server.url("/keys"))?,
        MIN_INTERVAL,
    )?);

    let token = sign_es(&claims_valid()?)?;
    let mut tasks = tokio::task::JoinSet::new();
    for _ in 0..10 {
        let validator = Arc::clone(&validator);
        let token = token.clone();
        tasks.spawn(async move { tokio::time::timeout(WAIT, validator.validate(&token)).await });
    }
    let mut oks = 0;
    while let Some(joined) = tasks.join_next().await {
        // Each task's future is a bounded `validate`; `join_next` therefore
        // cannot hang. Unwrap: JoinError, then the timeout, then the result.
        let timed = joined.map_err(|e| format!("task failed: {e}"))?;
        let result = timed.map_err(|_| "validate timed out")?;
        assert!(result.is_ok(), "every concurrent validation must succeed");
        oks += 1;
    }
    assert_eq!(oks, 10);
    assert_eq!(
        server.request_count("/keys"),
        1,
        "concurrent requests must share a single download"
    );

    server.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn failed_refresh_keeps_current_keys() -> Result<(), Box<dyn std::error::Error>> {
    // Phase 1: the stub answers 500 (the fetch fails).
    let mut server = StubServer::new().await?;
    server.respond("/keys", StubResponse::internal_error());
    server.start();

    let validator = RefreshingValidator::new(
        settings(),
        &jwks_rsa_only()?,
        JwksFetcher::new(&server.url("/keys"))?,
        MIN_INTERVAL,
    )?;

    // The known RSA key works.
    let rs = sign_rs(&claims_valid()?)?;
    assert!(
        tokio::time::timeout(WAIT, validator.validate(&rs))
            .await
            .map_err(|_| "validate timed out")?
            .is_ok()
    );

    // ES256 → refresh fails (500) → still UnknownKey.
    let es = sign_es(&claims_valid()?)?;
    let result = tokio::time::timeout(WAIT, validator.validate(&es))
        .await
        .map_err(|_| "validate timed out")?;
    assert!(
        is_unknown_key(&result),
        "after a failed refresh the ES256 token must stay UnknownKey, got: {result:?}"
    );
    assert_eq!(server.request_count("/keys"), 1);

    // The known RSA key still works after the failed refresh.
    assert!(
        tokio::time::timeout(WAIT, validator.validate(&rs))
            .await
            .map_err(|_| "validate timed out")?
            .is_ok()
    );

    server.stop().await;

    // Phase 2: the stub answers `{"keys":[]}`: the download succeeds but
    // `TokenValidator::new` fails, so the current set must NOT be replaced.
    let mut server2 = StubServer::new().await?;
    server2.respond("/keys", StubResponse::ok_json(r#"{"keys":[]}"#));
    server2.start();

    let validator2 = RefreshingValidator::new(
        settings(),
        &jwks_rsa_only()?,
        JwksFetcher::new(&server2.url("/keys"))?,
        MIN_INTERVAL,
    )?;

    let rs2 = sign_rs(&claims_valid()?)?;
    assert!(
        tokio::time::timeout(WAIT, validator2.validate(&rs2))
            .await
            .map_err(|_| "validate timed out")?
            .is_ok()
    );

    let es2 = sign_es(&claims_valid()?)?;
    let result2 = tokio::time::timeout(WAIT, validator2.validate(&es2))
        .await
        .map_err(|_| "validate timed out")?;
    assert!(
        is_unknown_key(&result2),
        "an unusable JWKS must not replace the current keys, got: {result2:?}"
    );
    assert_eq!(server2.request_count("/keys"), 1);

    // The known RSA key still works after the unusable-JWKS refresh.
    assert!(
        tokio::time::timeout(WAIT, validator2.validate(&rs2))
            .await
            .map_err(|_| "validate timed out")?
            .is_ok()
    );

    server2.stop().await;
    Ok(())
}

#[tokio::test(flavor = "multi_thread")]
async fn failed_refresh_is_rate_limited() -> Result<(), Box<dyn std::error::Error>> {
    // A failing authorization server must not be hit on every request: a failed
    // download counts for the minimum interval like a successful one.
    let mut server = StubServer::new().await?;
    server.respond("/keys", StubResponse::internal_error());
    server.start();

    let validator = RefreshingValidator::new(
        settings(),
        &jwks_rsa_only()?,
        JwksFetcher::new(&server.url("/keys"))?,
        MIN_INTERVAL,
    )?;

    for _ in 0..3 {
        let token = sign_es(&claims_valid()?)?;
        let result = tokio::time::timeout(WAIT, validator.validate(&token))
            .await
            .map_err(|_| "validate timed out")?;
        assert!(is_unknown_key(&result), "got: {result:?}");
    }
    assert_eq!(
        server.request_count("/keys"),
        1,
        "a failed refresh must start the minimum interval too"
    );

    server.stop().await;
    Ok(())
}

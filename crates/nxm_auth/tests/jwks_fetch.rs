//! Tests for JwksFetcher::fetch (R2 and R3).
//!
//! /ok → JwkSet usable by TokenValidator; /badjson, {"foo":1} → InvalidJwks;
//! 404 → Status(404); 500 → Status(500); porta chiusa → Unavailable.
//! /redirect → Status(302) e il secondo server riceve 0 richieste.

use nxm_auth::{FetchError, JwksFetcher, TokenValidator, ValidatorSettings};

mod common;

#[tokio::test]
async fn fetch_ok_returns_usable_jwks() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = common::stub::StubServer::new().await?;
    let jwks = common::jwks()?;
    let jwks_json = serde_json::to_string(&jwks)?;
    server.respond("/ok", common::stub::StubResponse::ok_json(&jwks_json));
    server.start();

    let fetcher = JwksFetcher::new(&server.url("/ok"))?;
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    let jwks = result?;
    let settings = ValidatorSettings {
        issuer: "https://as.example.com".to_string(),
        audience: "https://mcp.example.com/mcp".to_string(),
        required_scopes: vec!["mcp:tools".to_string()],
    };
    let validator = TokenValidator::new(settings, &jwks)?;
    let token = common::sign_rs(&common::claims_valid()?)?;
    let access = validator.validate(&token)?;
    assert_eq!(access.scopes, vec!["mcp:tools".to_string()]);

    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn fetch_badjson_returns_invalid_jwks() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = common::stub::StubServer::new().await?;
    server.respond(
        "/badjson",
        common::stub::StubResponse::ok_json("{not valid json"),
    );
    server.start();

    let fetcher = JwksFetcher::new(&server.url("/badjson"))?;
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    assert!(matches!(result, Err(FetchError::InvalidJwks)));

    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn fetch_json_not_jwks_returns_invalid_jwks() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = common::stub::StubServer::new().await?;
    server.respond(
        "/notjwks",
        common::stub::StubResponse::ok_json(r#"{"foo":1}"#),
    );
    server.start();

    let fetcher = JwksFetcher::new(&server.url("/notjwks"))?;
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    assert!(matches!(result, Err(FetchError::InvalidJwks)));

    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn fetch_404_returns_status() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = common::stub::StubServer::new().await?;
    server.respond("/404", common::stub::StubResponse::not_found());
    server.start();

    let fetcher = JwksFetcher::new(&server.url("/404"))?;
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    assert!(matches!(result, Err(FetchError::Status(404))));

    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn fetch_500_returns_status() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = common::stub::StubServer::new().await?;
    server.respond("/500", common::stub::StubResponse::internal_error());
    server.start();

    let fetcher = JwksFetcher::new(&server.url("/500"))?;
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    assert!(matches!(result, Err(FetchError::Status(500))));

    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn fetch_closed_port_returns_unavailable() -> Result<(), Box<dyn std::error::Error>> {
    let fetcher = JwksFetcher::new("http://127.0.0.1:1")?;
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    assert!(matches!(result, Err(FetchError::Unavailable)));

    Ok(())
}

#[tokio::test]
async fn fetch_redirect_returns_status_and_second_server_uncontacted()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = common::stub::StubServer::new().await?;
    let mut second = common::stub::SecondServer::new().await?;
    second.start();

    let redirect_url = second.base_url();
    server.respond(
        "/redirect",
        common::stub::StubResponse::redirect(&redirect_url),
    );
    server.start();

    let fetcher = JwksFetcher::new(&server.url("/redirect"))?;
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    assert!(matches!(result, Err(FetchError::Status(302))));
    assert_eq!(second.request_count(), 0);

    server.stop().await;
    second.stop().await;
    Ok(())
}

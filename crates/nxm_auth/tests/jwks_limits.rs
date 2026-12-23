//! Tests for JwksFetcher limits (R4).
//!
//! content-length: 100000 → TooLarge; 100 000 byte senza content-length → TooLarge;
//! exactly JWKS_MAX_BYTES → accettato (con e senza content-length); risposta lenta → Timeout;
//! header 200 con content-length ma corpo mai inviato → Timeout.

use nxm_auth::{FetchError, JwksFetcher};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;

#[tokio::test]
async fn content_length_over_limit_returns_too_large() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = common::stub::StubServer::new().await?;
    server.respond("/large", common::stub::StubResponse::large_body(100_000));
    server.start();

    let fetcher = JwksFetcher::new(&server.url("/large"))?;
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    assert!(matches!(result, Err(FetchError::TooLarge)));

    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn body_over_limit_without_content_length_returns_too_large()
-> Result<(), Box<dyn std::error::Error>> {
    let mut server = common::stub::StubServer::new().await?;
    server.respond(
        "/large-nolength",
        common::stub::StubResponse::large_body_no_length(100_000),
    );
    server.start();

    let fetcher = JwksFetcher::new(&server.url("/large-nolength"))?;
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    assert!(matches!(result, Err(FetchError::TooLarge)));

    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn body_within_limit_is_accepted() -> Result<(), Box<dyn std::error::Error>> {
    let mut server = common::stub::StubServer::new().await?;
    let jwks = common::jwks()?;
    let jwks_json = serde_json::to_string(&jwks)?;
    assert!(jwks_json.len() < nxm_auth::JWKS_MAX_BYTES);
    server.respond("/ok", common::stub::StubResponse::ok_json(&jwks_json));
    server.start();

    let fetcher = JwksFetcher::new(&server.url("/ok"))?;
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    assert!(result.is_ok());

    server.stop().await;
    Ok(())
}

/// Builds a valid JWKS JSON document padded with an extra `padding` field
/// so the serialized body is exactly `nxm_auth::JWKS_MAX_BYTES` bytes.
fn exact_limit_jwks_body() -> Result<String, Box<dyn std::error::Error>> {
    let jwks = common::jwks()?;
    let jwks_json = serde_json::to_string(&jwks)?;
    let prefix = jwks_json
        .strip_suffix('}')
        .ok_or("unexpected JWKS JSON shape")?;
    // '{"keys":[...]' + ',"padding":""' + '}'
    let empty = format!("{},\"padding\":\"\"}}", prefix);
    let pad = nxm_auth::JWKS_MAX_BYTES
        .checked_sub(empty.len())
        .ok_or("base JWKS exceeds JWKS_MAX_BYTES")?;
    let body = format!("{},\"padding\":\"{}\"}}", prefix, "a".repeat(pad));
    assert_eq!(body.len(), nxm_auth::JWKS_MAX_BYTES);
    Ok(body)
}

#[tokio::test]
async fn body_exactly_at_limit_with_content_length_is_accepted()
-> Result<(), Box<dyn std::error::Error>> {
    let body = exact_limit_jwks_body()?;
    let mut server = common::stub::StubServer::new().await?;
    server.respond("/exact", common::stub::StubResponse::ok_json(&body));
    server.start();

    let fetcher = JwksFetcher::new(&server.url("/exact"))?;
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    assert!(result.is_ok());

    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn body_exactly_at_limit_without_content_length_is_accepted()
-> Result<(), Box<dyn std::error::Error>> {
    let body = exact_limit_jwks_body()?;
    let mut server = common::stub::StubServer::new().await?;
    server.respond(
        "/exact-nolength",
        common::stub::StubResponse::ok_json_no_length(&body),
    );
    server.start();

    let fetcher = JwksFetcher::new(&server.url("/exact-nolength"))?;
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    assert!(result.is_ok());

    server.stop().await;
    Ok(())
}

#[tokio::test]
async fn headers_then_no_body_returns_timeout() -> Result<(), Box<dyn std::error::Error>> {
    // Server sends 200 headers with content-length, then never sends the body.
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;

    let handle = tokio::spawn(async move {
        if let Ok((mut socket, _)) = listener.accept().await {
            let mut buf = vec![0u8; 4096];
            let _ = tokio::time::timeout(std::time::Duration::from_secs(2), socket.read(&mut buf))
                .await;
            let response = "HTTP/1.1 200 OK\r\ncontent-type: application/json\r\ncontent-length: 100\r\nconnection: close\r\n\r\n";
            let _ = socket.write_all(response.as_bytes()).await;
            let _ = socket.flush().await;
            // Never send the body; keep the connection open.
            std::future::pending::<()>().await;
        }
    });

    let url = format!("http://{}/jwks", addr);
    let fetcher = JwksFetcher::new(&url)?;

    let start = std::time::Instant::now();
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    let elapsed = start.elapsed();
    assert!(matches!(result, Err(FetchError::Timeout)));
    // Il timeout deve avvenire entro JWKS_TIMEOUT + 2 s
    assert!(elapsed < nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(2));

    handle.abort();
    Ok(())
}

#[tokio::test]
async fn slow_response_returns_timeout() -> Result<(), Box<dyn std::error::Error>> {
    // Server che accetta connessioni ma non risponde mai → timeout.
    let listener = TcpListener::bind("127.0.0.1:0").await?;
    let addr = listener.local_addr()?;

    let handle = tokio::spawn(async move {
        if let Ok((socket, _)) = listener.accept().await {
            // Non rispondere mai e non chiudere → il client va in timeout.
            let _ = socket;
            std::future::pending::<()>().await;
        }
    });

    let url = format!("http://{}/jwks", addr);
    let fetcher = JwksFetcher::new(&url)?;

    let start = std::time::Instant::now();
    let result = tokio::time::timeout(
        nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(5),
        fetcher.fetch(),
    )
    .await
    .map_err(|_| "fetch timed out")?;

    let elapsed = start.elapsed();
    assert!(matches!(result, Err(FetchError::Timeout)));
    // Il timeout deve avvenire entro JWKS_TIMEOUT + 2 s
    assert!(elapsed < nxm_auth::JWKS_TIMEOUT + std::time::Duration::from_secs(2));

    handle.abort();
    Ok(())
}

mod common;

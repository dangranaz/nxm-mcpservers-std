//! Status and declared-length checks of `JwksFetcher::fetch`:
//! only `200` is accepted (other `2xx` → `Status`), and a `content-length`
//! above `JWKS_MAX_BYTES` is rejected from the header alone, before the body.

mod common;

use std::time::Duration;

use nxm_auth::{FetchError, JWKS_MAX_BYTES, JWKS_TIMEOUT, JwksFetcher};

use common::stub::{StubResponse, StubServer};

/// A response with the given status, headers and body (always `connection: close`).
fn response(status: u16, content_length: usize, body: &[u8]) -> StubResponse {
    StubResponse {
        status,
        headers: vec![
            ("content-type".to_owned(), "application/json".to_owned()),
            ("content-length".to_owned(), content_length.to_string()),
            ("connection".to_owned(), "close".to_owned()),
        ],
        body: body.to_vec(),
    }
}

/// Serves `stub` on `/jwks` and returns what `fetch` produced (bounded wait).
async fn fetch_from(
    stub: StubResponse,
) -> Result<Result<(), FetchError>, Box<dyn std::error::Error>> {
    let mut server = StubServer::new().await?;
    server.respond("/jwks", stub);
    server.start();
    let fetcher = JwksFetcher::new(&server.url("/jwks"))?;
    let result = tokio::time::timeout(JWKS_TIMEOUT + Duration::from_secs(5), fetcher.fetch())
        .await
        .map_err(|_| "fetch timed out")?;
    server.stop().await;
    Ok(result.map(|_| ()))
}

#[tokio::test]
async fn created_with_valid_jwks_is_status_201() -> Result<(), Box<dyn std::error::Error>> {
    let body = br#"{"keys":[]}"#;
    let result = fetch_from(response(201, body.len(), body)).await?;
    assert!(
        matches!(result, Err(FetchError::Status(201))),
        "got {result:?}"
    );
    Ok(())
}

#[tokio::test]
async fn no_content_is_status_204() -> Result<(), Box<dyn std::error::Error>> {
    let result = fetch_from(response(204, 0, b"")).await?;
    assert!(
        matches!(result, Err(FetchError::Status(204))),
        "got {result:?}"
    );
    Ok(())
}

#[tokio::test]
async fn declared_length_over_limit_with_small_body_is_too_large()
-> Result<(), Box<dyn std::error::Error>> {
    // The body is small and the connection closes right after it: only the
    // content-length check can answer TooLarge (reading would end in
    // Unavailable, because the declared length is never reached).
    let body = br#"{"keys":[]}"#;
    let result = fetch_from(response(200, JWKS_MAX_BYTES + 1, body)).await?;
    assert!(
        matches!(result, Err(FetchError::TooLarge)),
        "got {result:?}"
    );
    Ok(())
}

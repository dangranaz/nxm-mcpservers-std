//! Tests for JwksFetcher::new URL validation (R1).
//!
//! Accepted: https://as.example.com/keys, http://127.0.0.1:9000/jwks,
//! http://[::1]:9000/jwks, http://localhost:9000/jwks.
//! Rejected: http://as.example.com/keys, http://localhost.:9/jwks,
//! ftp://as.example.com/keys, https://user:pw@as.example.com/keys,
//! https://:pw@as.example.com/keys, https://as.example.com/keys#x,
//! as.example.com/keys.

use nxm_auth::{FetchError, JwksFetcher};

#[tokio::test]
async fn accepts_https_url() -> Result<(), Box<dyn std::error::Error>> {
    let _fetcher = JwksFetcher::new("https://as.example.com/keys")?;
    Ok(())
}

#[tokio::test]
async fn accepts_http_loopback_ipv4() -> Result<(), Box<dyn std::error::Error>> {
    let _fetcher = JwksFetcher::new("http://127.0.0.1:9000/jwks")?;
    Ok(())
}

#[tokio::test]
async fn accepts_http_loopback_ipv6() -> Result<(), Box<dyn std::error::Error>> {
    let _fetcher = JwksFetcher::new("http://[::1]:9000/jwks")?;
    Ok(())
}

#[tokio::test]
async fn accepts_http_loopback_localhost() -> Result<(), Box<dyn std::error::Error>> {
    let _fetcher = JwksFetcher::new("http://localhost:9000/jwks")?;
    Ok(())
}

#[tokio::test]
async fn rejects_http_non_loopback() {
    let result = JwksFetcher::new("http://as.example.com/keys");
    assert!(matches!(result, Err(FetchError::InvalidUrl)));
}

#[tokio::test]
async fn rejects_http_invalid_host() {
    // "localhost." is not "localhost"
    let result = JwksFetcher::new("http://localhost.:9/jwks");
    assert!(matches!(result, Err(FetchError::InvalidUrl)));
}

#[tokio::test]
async fn rejects_ftp_scheme() {
    let result = JwksFetcher::new("ftp://as.example.com/keys");
    assert!(matches!(result, Err(FetchError::InvalidUrl)));
}

#[tokio::test]
async fn rejects_https_with_username_password() {
    let result = JwksFetcher::new("https://user:pw@as.example.com/keys");
    assert!(matches!(result, Err(FetchError::InvalidUrl)));
}

#[tokio::test]
async fn rejects_https_with_empty_username_and_password() {
    let result = JwksFetcher::new("https://:pw@as.example.com/keys");
    assert!(matches!(result, Err(FetchError::InvalidUrl)));
}

#[tokio::test]
async fn rejects_https_with_fragment() {
    let result = JwksFetcher::new("https://as.example.com/keys#x");
    assert!(matches!(result, Err(FetchError::InvalidUrl)));
}

#[tokio::test]
async fn rejects_no_scheme() {
    let result = JwksFetcher::new("as.example.com/keys");
    assert!(matches!(result, Err(FetchError::InvalidUrl)));
}

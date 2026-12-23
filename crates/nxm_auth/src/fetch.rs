//! JWKS fetching from a configured URL.
//!
//! # Example
//!
//! ```
//! use nxm_auth::{FetchError, JwksFetcher};
//!
//! // http on non-loopback is rejected
//! let fetcher = JwksFetcher::new("http://as.example.com/keys");
//! assert!(matches!(fetcher, Err(FetchError::InvalidUrl)));
//! ```

use std::time::Duration;

use reqwest::Client;
use thiserror::Error;
use url::Host;

/// Maximum size of a JWKS response body, in bytes (64 KiB).
///
/// ```
/// assert_eq!(nxm_auth::JWKS_MAX_BYTES, 64 * 1024);
/// ```
pub const JWKS_MAX_BYTES: usize = 64 * 1024;

/// Total timeout for the JWKS request (connect + read).
///
/// ```
/// assert_eq!(nxm_auth::JWKS_TIMEOUT, std::time::Duration::from_secs(5));
/// ```
pub const JWKS_TIMEOUT: Duration = Duration::from_secs(5);

/// Connection timeout for the JWKS request.
///
/// ```
/// assert_eq!(nxm_auth::JWKS_CONNECT_TIMEOUT, std::time::Duration::from_secs(2));
/// ```
pub const JWKS_CONNECT_TIMEOUT: Duration = Duration::from_secs(2);

/// Errors that can occur when fetching a JWKS.
#[derive(Debug, Error)]
pub enum FetchError {
    /// The configured URL is invalid (wrong scheme, non-loopback http, credentials, fragment).
    #[error("invalid jwks url")]
    InvalidUrl,
    /// Failed to build the HTTP client.
    #[error("http client error")]
    Client,
    /// The server is unreachable or the request failed (connection refused, DNS, TLS).
    #[error("jwks unavailable")]
    Unavailable,
    /// The request timed out.
    #[error("jwks request timed out")]
    Timeout,
    /// The server returned a non-200 status code.
    #[error("jwks status {0}")]
    Status(u16),
    /// The response body exceeds JWKS_MAX_BYTES.
    #[error("jwks too large")]
    TooLarge,
    /// The response body is not valid JSON or not a valid JWKS.
    #[error("invalid jwks")]
    InvalidJwks,
}

/// Fetches a JWKS from a configured URL.
///
/// The URL must use `https`, or `http` on a loopback address (`127.0.0.1`, `[::1]`, or `localhost`).
/// No redirects are followed, no proxy is used, and the response body is limited to `JWKS_MAX_BYTES`.
pub struct JwksFetcher {
    url: reqwest::Url,
    client: Client,
}

impl JwksFetcher {
    /// Creates a new fetcher for the given JWKS URL.
    ///
    /// Returns `InvalidUrl` if the URL scheme is not `https` or `http` on loopback,
    /// or if the URL contains credentials or a fragment.
    /// Returns `Client` if the HTTP client cannot be built.
    pub fn new(url: &str) -> Result<Self, FetchError> {
        let url = reqwest::Url::parse(url).map_err(|_| FetchError::InvalidUrl)?;

        // Validate scheme: https, or http on loopback
        match url.scheme() {
            "https" => {}
            "http" => {
                let is_loopback = match url.host() {
                    Some(Host::Ipv4(ip)) => ip.is_loopback(),
                    Some(Host::Ipv6(ip)) => ip.is_loopback(),
                    Some(Host::Domain(domain)) => domain == "localhost",
                    None => false,
                };
                if !is_loopback {
                    return Err(FetchError::InvalidUrl);
                }
            }
            _ => return Err(FetchError::InvalidUrl),
        }

        // Reject credentials and fragment
        if url.username() != "" || url.password().is_some() || url.fragment().is_some() {
            return Err(FetchError::InvalidUrl);
        }

        // Build client: no redirects, no proxy, timeouts
        let client = Client::builder()
            .redirect(reqwest::redirect::Policy::none())
            .no_proxy()
            .timeout(JWKS_TIMEOUT)
            .connect_timeout(JWKS_CONNECT_TIMEOUT)
            .build()
            .map_err(|_| FetchError::Client)?;

        Ok(JwksFetcher { url, client })
    }

    /// Fetches the JWKS from the configured URL.
    ///
    /// Returns the parsed `JwkSet` on success, or a `FetchError` on failure.
    pub async fn fetch(&self) -> Result<jsonwebtoken::jwk::JwkSet, FetchError> {
        let mut response = self
            .client
            .get(self.url.clone())
            .send()
            .await
            .map_err(|e| {
                if e.is_timeout() {
                    FetchError::Timeout
                } else {
                    FetchError::Unavailable
                }
            })?;

        // Only 200 is accepted: no redirect is followed (3xx is an error), and
        // other 2xx (201, 204, 206 …) are not a JWKS document.
        let status = response.status();
        if status != reqwest::StatusCode::OK {
            return Err(FetchError::Status(status.as_u16()));
        }

        // Check content-length header if present
        if response
            .content_length()
            .is_some_and(|content_length| content_length > JWKS_MAX_BYTES as u64)
        {
            return Err(FetchError::TooLarge);
        }

        // Read body in chunks, enforcing size limit
        let mut bytes = Vec::new();
        while let Some(chunk) = response.chunk().await.map_err(|e| {
            if e.is_timeout() {
                FetchError::Timeout
            } else {
                FetchError::Unavailable
            }
        })? {
            bytes.extend_from_slice(&chunk);
            if bytes.len() > JWKS_MAX_BYTES {
                return Err(FetchError::TooLarge);
            }
        }

        // Parse JSON
        let jwks: jsonwebtoken::jwk::JwkSet =
            serde_json::from_slice(&bytes).map_err(|_| FetchError::InvalidJwks)?;

        Ok(jwks)
    }
}

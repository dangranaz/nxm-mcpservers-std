//! JWKS re-download on an unknown `kid`: key rotation without a restart.
//!
//! # Example
//!
//! ```
//! use nxm_auth::{
//!     JWKS_REFRESH_MIN_INTERVAL, JwksFetcher, RefreshingValidator, ValidatorSettings,
//! };
//!
//! // One usable (dummy) RSA key: `n`/`e` are only parsed when a token is
//! // validated against this key.
//! let jwks: jsonwebtoken::jwk::JwkSet = serde_json::from_str(
//!     r#"{"keys":[{"kty":"RSA","kid":"k1","use":"sig","alg":"RS256","n":"abcd","e":"AQAB"}]}"#,
//! )?;
//! let settings = ValidatorSettings {
//!     issuer: "https://as.example.com".to_string(),
//!     audience: "https://mcp.example.com/mcp".to_string(),
//!     required_scopes: vec![],
//! };
//! let fetcher = JwksFetcher::new("https://as.example.com/keys")?;
//! let _validator = RefreshingValidator::new(settings, &jwks, fetcher, JWKS_REFRESH_MIN_INTERVAL)?;
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use std::sync::{Arc, RwLock};
use std::time::{Duration, Instant};

use jsonwebtoken::jwk::JwkSet;
use tokio::sync::Mutex;

use crate::fetch::JwksFetcher;
use crate::{AccessToken, AuthError, InvalidReason, TokenValidator, ValidatorSettings};

/// Minimum interval between two JWKS re-downloads (60 s).
///
/// ```
/// assert_eq!(
///     nxm_auth::JWKS_REFRESH_MIN_INTERVAL,
///     std::time::Duration::from_secs(60)
/// );
/// ```
pub const JWKS_REFRESH_MIN_INTERVAL: Duration = Duration::from_secs(60);

/// A [`TokenValidator`] that re-downloads the JWKS when a token references an
/// unknown `kid`, so a key rotation takes effect without a restart.
///
/// Only `AuthError::InvalidToken(InvalidReason::UnknownKey)` triggers the
/// refresh; at most one download happens per [`JWKS_REFRESH_MIN_INTERVAL`]
/// (or the configured `min_interval`), and concurrent requests share it. On
/// any download or parse failure the current keys are kept.
pub struct RefreshingValidator {
    settings: ValidatorSettings,
    current: RwLock<Arc<TokenValidator>>,
    fetcher: JwksFetcher,
    /// `None` at start: the initial download does not count as a refresh.
    last_refresh: Mutex<Option<Instant>>,
    min_interval: Duration,
}

impl RefreshingValidator {
    /// Builds the validator from an already-downloaded JWKS.
    ///
    /// The error of [`TokenValidator::new`] is returned as is.
    ///
    /// See the [module example](Self) for construction.
    pub fn new(
        settings: ValidatorSettings,
        jwks: &JwkSet,
        fetcher: JwksFetcher,
        min_interval: Duration,
    ) -> Result<Self, AuthError> {
        Ok(Self {
            current: RwLock::new(Arc::new(TokenValidator::new(settings.clone(), jwks)?)),
            settings,
            fetcher,
            last_refresh: Mutex::new(None),
            min_interval,
        })
    }

    /// Validates `token` against the current JWKS.
    ///
    /// On `UnknownKey` it refreshes (rate-limited) and validates again with
    /// the current set, which another request may have updated in the meantime
    /// and returned. Every other outcome is returned immediately, without
    /// network.
    ///
    /// ```
    /// # use nxm_auth::{JWKS_REFRESH_MIN_INTERVAL, JwksFetcher, RefreshingValidator, ValidatorSettings};
    /// # fn main() -> Result<(), Box<dyn std::error::Error>> {
    /// # let jwks: jsonwebtoken::jwk::JwkSet = serde_json::from_str(
    /// #     r#"{"keys":[{"kty":"RSA","kid":"k1","use":"sig","alg":"RS256","n":"abcd","e":"AQAB"}]}"#,
    /// # )?;
    /// # let settings = ValidatorSettings {
    /// #     issuer: "https://as.example.com".to_string(),
    /// #     audience: "https://mcp.example.com/mcp".to_string(),
    /// #     required_scopes: vec![],
    /// # };
    /// # let fetcher = JwksFetcher::new("https://as.example.com/keys")?;
    /// let validator = RefreshingValidator::new(settings, &jwks, fetcher, JWKS_REFRESH_MIN_INTERVAL)?;
    /// let runtime = tokio::runtime::Runtime::new()?;
    /// // A malformed token is rejected without any network access.
    /// let error = runtime.block_on(validator.validate("not-a-jwt"));
    /// assert!(matches!(
    ///     error,
    ///     Err(nxm_auth::AuthError::InvalidToken(nxm_auth::InvalidReason::Malformed))
    /// ));
    /// # Ok(()) }
    /// ```
    pub async fn validate(&self, token: &str) -> Result<AccessToken, AuthError> {
        let result = {
            let current = self.current.read().unwrap_or_else(|e| e.into_inner());
            current.validate(token)
        };
        match result {
            Err(AuthError::InvalidToken(InvalidReason::UnknownKey)) => {
                self.refresh().await;
                let current = self.current.read().unwrap_or_else(|e| e.into_inner());
                current.validate(token)
            }
            other => other,
        }
    }

    /// Re-downloads the JWKS, at most once per `min_interval`.
    ///
    /// The `last_refresh` lock is held for the whole download, so concurrent
    /// requests wait and then use the new set. On any failure the current set
    /// is kept. Fixed log messages: never URL, `kid` or token.
    async fn refresh(&self) {
        let mut last = self.last_refresh.lock().await;
        if let Some(previous) = *last
            && previous.elapsed() < self.min_interval
        {
            return;
        }
        // Set before the download (also when it fails): concurrent requests
        // that wait on the lock then see a fresh timestamp and skip.
        *last = Some(Instant::now());
        let replacement = match self.fetcher.fetch().await {
            Ok(jwks) => TokenValidator::new(self.settings.clone(), &jwks).ok(),
            Err(_) => None,
        };
        match replacement {
            Some(validator) => {
                let mut current = self.current.write().unwrap_or_else(|e| e.into_inner());
                *current = Arc::new(validator);
                tracing::info!(target: "nxm_auth::jwks", "JWKS refreshed");
            }
            None => {
                tracing::warn!(
                    target: "nxm_auth::jwks",
                    "JWKS refresh failed; keeping the current keys"
                );
            }
        }
    }
}

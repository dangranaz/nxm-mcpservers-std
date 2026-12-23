//! OAuth 2.1 resource server: JWT token validation using JWKS in memory.
//!
//! # Example
//!
//! ```
//! use nxm_auth::{AuthError, TokenValidator, ValidatorSettings};
//! use jsonwebtoken::jwk::JwkSet;
//!
//! let settings = ValidatorSettings {
//!     issuer: "https://as.example.com".to_string(),
//!     audience: "https://mcp.example.com/mcp".to_string(),
//!     required_scopes: vec!["mcp:tools".to_string()],
//! };
//! let jwks: JwkSet = serde_json::from_str(r#"{"keys":[]}"#)?;
//! let validator = TokenValidator::new(settings, &jwks);
//! assert!(matches!(validator, Err(AuthError::NoUsableKey)));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

use thiserror::Error;

pub mod fetch;
pub use fetch::{FetchError, JWKS_CONNECT_TIMEOUT, JWKS_MAX_BYTES, JWKS_TIMEOUT, JwksFetcher};

pub mod refresh;
pub use refresh::{JWKS_REFRESH_MIN_INTERVAL, RefreshingValidator};

pub mod resource;
pub use resource::{
    AuthFailure, BearerError, Challenge, PRM_WELL_KNOWN, ResourceError, ResourceServer,
    bearer_token,
};
mod claims;
/// Largest accepted token, in bytes; a longer token is rejected before decoding.
///
/// ```
/// assert_eq!(nxm_auth::MAX_TOKEN_BYTES, 8 * 1024);
/// ```
pub const MAX_TOKEN_BYTES: usize = 8 * 1024;

/// Clock skew tolerated on `exp` and `nbf`, in seconds (SEC-22: at most 60).
///
/// ```
/// assert_eq!(nxm_auth::CLOCK_LEEWAY_SECS, 60);
/// ```
pub const CLOCK_LEEWAY_SECS: u64 = 60;

/// Settings for the token validator.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ValidatorSettings {
    /// Expected `iss` claim value (exact match).
    pub issuer: String,
    /// Expected `aud` claim value (member of audience).
    pub audience: String,
    /// Scopes that must be present in the token's `scope` or `scp` claim.
    pub required_scopes: Vec<String>,
}

/// A validated access token.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AccessToken {
    /// The `sub` claim, if present.
    pub subject: Option<String>,
    /// The `scope` claim (or `scp` when `scope` is absent) split on whitespace; empty if absent.
    pub scopes: Vec<String>,
}

/// Errors returned by the token validator.
#[derive(Debug, Error)]
pub enum AuthError {
    /// The token is structurally or cryptographically invalid.
    #[error("invalid token: {0}")]
    InvalidToken(#[from] InvalidReason),
    /// The token is valid but lacks required scopes.
    #[error("insufficient scope")]
    InsufficientScope,
    /// No usable signing key was found in the JWKS.
    #[error("no usable key")]
    NoUsableKey,
}

/// Specific reason why a token is invalid.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum InvalidReason {
    /// Token exceeds MAX_TOKEN_BYTES.
    TooLarge,
    /// Token could not be decoded or parsed.
    Malformed,
    /// No key matches the token's `kid` (or multiple usable keys without `kid`).
    UnknownKey,
    /// Token algorithm is not allowed for the selected key.
    Algorithm,
    /// Token signature does not verify.
    Signature,
    /// Token `iss` claim does not match the configured issuer.
    Issuer,
    /// Token `aud` claim does not match the configured audience.
    Audience,
    /// Token `exp` claim is in the past.
    Expired,
    /// Token `nbf` claim is in the future.
    NotYetValid,
    /// A required claim (`exp`, `iss`, `aud`) is missing.
    MissingClaim,
}

impl std::fmt::Display for InvalidReason {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            InvalidReason::TooLarge => write!(f, "token too large"),
            InvalidReason::Malformed => write!(f, "malformed token"),
            InvalidReason::UnknownKey => write!(f, "unknown key"),
            InvalidReason::Algorithm => write!(f, "unsupported algorithm"),
            InvalidReason::Signature => write!(f, "invalid signature"),
            InvalidReason::Issuer => write!(f, "invalid issuer"),
            InvalidReason::Audience => write!(f, "invalid audience"),
            InvalidReason::Expired => write!(f, "token expired"),
            InvalidReason::NotYetValid => write!(f, "token not yet valid"),
            InvalidReason::MissingClaim => write!(f, "missing claim"),
        }
    }
}

impl std::error::Error for InvalidReason {}

/// Validates JWT access tokens against a JWKS in memory.
pub struct TokenValidator {
    settings: ValidatorSettings,
    jwks: jsonwebtoken::jwk::JwkSet,
}

impl TokenValidator {
    /// Creates a new validator from settings and a JWKS.
    ///
    /// Returns `NoUsableKey` if the JWKS contains no usable signing key
    /// (RSA with `alg: RS256` and `use: sig`, or EC P-256 with `use: sig`).
    pub fn new(
        settings: ValidatorSettings,
        jwks: &jsonwebtoken::jwk::JwkSet,
    ) -> Result<Self, AuthError> {
        let usable_count = jwks.keys.iter().filter(|jwk| is_usable_jwk(jwk)).count();
        if usable_count == 0 {
            return Err(AuthError::NoUsableKey);
        }
        Ok(TokenValidator {
            settings,
            jwks: jwks.clone(),
        })
    }

    /// Validates a JWT access token.
    ///
    /// Returns an `AccessToken` with `subject` and `scopes` if the token
    /// is valid and has all required scopes.
    pub fn validate(&self, token: &str) -> Result<AccessToken, AuthError> {
        // Size limit before any decoding (SEC-07).
        if token.len() > MAX_TOKEN_BYTES {
            return Err(AuthError::InvalidToken(InvalidReason::TooLarge));
        }

        // Decode the header to obtain `kid` and `alg`.
        let header = jsonwebtoken::decode_header(token)
            .map_err(|_| AuthError::InvalidToken(InvalidReason::Malformed))?;

        // Select the key.
        let key = select_key(&self.jwks, &header)?;

        // Determine the algorithm from the key type.
        let alg = key_algorithm(key);

        // Build the decoding key from the JWK.
        let decoding_key = jsonwebtoken::DecodingKey::from_jwk(key)
            .map_err(|_| AuthError::InvalidToken(InvalidReason::Malformed))?;

        // Configure validation: single algorithm, leeway, issuer, audience, required claims, nbf.
        let mut validation = jsonwebtoken::Validation::new(alg);
        validation.leeway = CLOCK_LEEWAY_SECS;
        validation.validate_nbf = true;
        validation.set_issuer(&[&self.settings.issuer]);
        validation.set_audience(&[&self.settings.audience]);
        validation.set_required_spec_claims(&["exp", "iss", "aud"]);

        // Decode and validate claims.
        let token_data =
            jsonwebtoken::decode::<serde_json::Value>(token, &decoding_key, &validation)
                .map_err(|e| map_error(e.kind()))?;

        // Check required scopes.
        // Check required scopes.
        let scopes = claims::scopes(&token_data.claims);

        for required in &self.settings.required_scopes {
            if !scopes.contains(required) {
                return Err(AuthError::InsufficientScope);
            }
        }

        let subject = token_data
            .claims
            .get("sub")
            .and_then(|v| v.as_str())
            .map(String::from);

        Ok(AccessToken { subject, scopes })
    }
}

/// Returns true if the JWK is a usable signing key (RSA/RS256/sig or EC/P-256/sig).
fn is_usable_jwk(jwk: &jsonwebtoken::jwk::Jwk) -> bool {
    match &jwk.algorithm {
        jsonwebtoken::jwk::AlgorithmParameters::RSA(params) => {
            params.key_type == jsonwebtoken::jwk::RSAKeyType::RSA
                && jwk.common.key_algorithm == Some(jsonwebtoken::jwk::KeyAlgorithm::RS256)
                && jwk.common.public_key_use == Some(jsonwebtoken::jwk::PublicKeyUse::Signature)
        }
        jsonwebtoken::jwk::AlgorithmParameters::EllipticCurve(params) => {
            params.key_type == jsonwebtoken::jwk::EllipticCurveKeyType::EC
                && params.curve == jsonwebtoken::jwk::EllipticCurve::P256
                && jwk.common.public_key_use == Some(jsonwebtoken::jwk::PublicKeyUse::Signature)
        }
        _ => false,
    }
}

/// Selects the key to use for validating the token header.
fn select_key<'a>(
    jwks: &'a jsonwebtoken::jwk::JwkSet,
    header: &jsonwebtoken::Header,
) -> Result<&'a jsonwebtoken::jwk::Jwk, AuthError> {
    match &header.kid {
        Some(kid) => jwks
            .find(kid)
            .filter(|jwk| is_usable_jwk(jwk))
            .ok_or(AuthError::InvalidToken(InvalidReason::UnknownKey)),
        None => {
            let usable: Vec<&jsonwebtoken::jwk::Jwk> =
                jwks.keys.iter().filter(|jwk| is_usable_jwk(jwk)).collect();
            if usable.len() == 1 {
                Ok(usable[0])
            } else {
                Err(AuthError::InvalidToken(InvalidReason::UnknownKey))
            }
        }
    }
}

/// Returns the JWT algorithm for a usable key.
fn key_algorithm(key: &jsonwebtoken::jwk::Jwk) -> jsonwebtoken::Algorithm {
    match &key.algorithm {
        jsonwebtoken::jwk::AlgorithmParameters::RSA(_) => jsonwebtoken::Algorithm::RS256,
        jsonwebtoken::jwk::AlgorithmParameters::EllipticCurve(_) => jsonwebtoken::Algorithm::ES256,
        _ => jsonwebtoken::Algorithm::RS256, // unreachable: only usable keys reach here
    }
}

/// Maps a jsonwebtoken ErrorKind to an InvalidReason.
fn map_error(kind: &jsonwebtoken::errors::ErrorKind) -> AuthError {
    use jsonwebtoken::errors::ErrorKind;
    match kind {
        ErrorKind::InvalidAlgorithm => AuthError::InvalidToken(InvalidReason::Algorithm),
        ErrorKind::InvalidSignature => AuthError::InvalidToken(InvalidReason::Signature),
        ErrorKind::InvalidIssuer => AuthError::InvalidToken(InvalidReason::Issuer),
        ErrorKind::InvalidAudience => AuthError::InvalidToken(InvalidReason::Audience),
        ErrorKind::ExpiredSignature => AuthError::InvalidToken(InvalidReason::Expired),
        ErrorKind::ImmatureSignature => AuthError::InvalidToken(InvalidReason::NotYetValid),
        ErrorKind::MissingRequiredClaim(_) => AuthError::InvalidToken(InvalidReason::MissingClaim),
        _ => AuthError::InvalidToken(InvalidReason::Malformed),
    }
}

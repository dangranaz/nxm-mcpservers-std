use crate::AuthError;

/// Authentication failure types for generating WWW-Authenticate challenges.
///
/// ```
/// use nxm_auth::{AuthError, AuthFailure, ResourceServer};
///
/// let server = ResourceServer::new("https://mcp.example.com/mcp", "https://as.example.com", &[])?;
/// let error = AuthError::InsufficientScope;
/// let failure = AuthFailure::from(&error);
/// assert_eq!(failure, AuthFailure::InsufficientScope);
/// assert_eq!(server.challenge(failure).status, 403);
///
/// let error = AuthError::NoUsableKey;
/// assert_eq!(AuthFailure::from(&error), AuthFailure::InvalidToken);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AuthFailure {
    /// No Authorization header present.
    MissingToken,
    /// Authorization header is malformed.
    MalformedRequest,
    /// Token is invalid or expired.
    InvalidToken,
    /// Token is valid but lacks required scopes.
    InsufficientScope,
}

impl From<&AuthError> for AuthFailure {
    /// Maps an authentication error to its challenge failure.
    ///
    /// ```
    /// use nxm_auth::{AuthError, AuthFailure, InvalidReason, ResourceServer};
    ///
    /// let server = ResourceServer::new("https://mcp.example.com/mcp", "https://as.example.com", &[])?;
    /// let insufficient = AuthFailure::from(&AuthError::InsufficientScope);
    /// assert_eq!(insufficient, AuthFailure::InsufficientScope);
    /// assert_eq!(server.challenge(insufficient).status, 403);
    ///
    /// let invalid = AuthFailure::from(&AuthError::InvalidToken(InvalidReason::Expired));
    /// assert_eq!(invalid, AuthFailure::InvalidToken);
    /// assert_eq!(AuthFailure::from(&AuthError::NoUsableKey), AuthFailure::InvalidToken);
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    fn from(err: &AuthError) -> Self {
        match err {
            AuthError::InsufficientScope => AuthFailure::InsufficientScope,
            _ => AuthFailure::InvalidToken,
        }
    }
}

/// A WWW-Authenticate challenge response.
///
/// ```
/// use nxm_auth::{AuthFailure, Challenge, ResourceServer};
///
/// let server = ResourceServer::new("https://mcp.example.com/mcp", "https://as.example.com", &[])?;
/// let challenge: Challenge = server.challenge(AuthFailure::MalformedRequest);
/// assert_eq!(challenge, Challenge {
///     status: 400,
///     www_authenticate: String::from(
///         r#"Bearer error="invalid_request", resource_metadata="https://mcp.example.com/.well-known/oauth-protected-resource/mcp""#
///     ),
/// });
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Challenge {
    /// HTTP status code.
    pub status: u16,
    /// Value of the WWW-Authenticate header.
    pub www_authenticate: String,
}

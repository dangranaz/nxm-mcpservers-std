//! Protected Resource Metadata (RFC 9728) and authentication challenges.

mod bearer;
mod challenge;
mod server;

pub use bearer::{BearerError, bearer_token};
pub use challenge::{AuthFailure, Challenge};
pub use server::ResourceServer;

use thiserror::Error;

/// Well-known path for Protected Resource Metadata (RFC 9728).
///
/// ```
/// use nxm_auth::{PRM_WELL_KNOWN, ResourceServer};
///
/// let server = ResourceServer::new("https://mcp.example.com", "https://as.example.com", &[])?;
/// assert_eq!(PRM_WELL_KNOWN, "/.well-known/oauth-protected-resource");
/// assert_eq!(server.metadata_path(), PRM_WELL_KNOWN);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub const PRM_WELL_KNOWN: &str = "/.well-known/oauth-protected-resource";

/// Errors from `ResourceServer::new`.
///
/// ```
/// use nxm_auth::{ResourceError, ResourceServer};
///
/// let error = ResourceServer::new("ftp://mcp.example.com/mcp", "https://as.example.com", &[])
///     .err()
///     .ok_or("expected an invalid-resource error")?;
/// assert_eq!(error, ResourceError::InvalidResource);
/// assert_eq!(error.to_string(), "invalid resource URL");
///
/// // A scope with a space or a control character cannot go in a header.
/// let scopes = vec!["a b".to_string()];
/// let error = ResourceServer::new("https://mcp.example.com/mcp", "https://as.example.com", &scopes)
///     .err()
///     .ok_or("expected an invalid-scope error")?;
/// assert_eq!(error, ResourceError::InvalidScope);
/// assert_eq!(error.to_string(), "invalid scope");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Error, PartialEq, Eq)]
pub enum ResourceError {
    /// The resource URL is invalid.
    #[error("invalid resource URL")]
    InvalidResource,
    /// A scope is empty or contains whitespace or control characters, so it
    /// could not be written inside the `WWW-Authenticate` header.
    #[error("invalid scope")]
    InvalidScope,
}

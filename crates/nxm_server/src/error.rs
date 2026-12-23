use std::io;

use nxm_auth::{AuthError, FetchError, ResourceError};

/// Returns the error message and all `source()` causes joined by `": "`.
pub(crate) fn error_chain(err: &dyn std::error::Error) -> String {
    let mut msg = err.to_string();
    let mut source = err.source();
    while let Some(s) = source {
        msg.push_str(": ");
        msg.push_str(&s.to_string());
        source = s.source();
    }
    msg
}

/// Error that stops the stdio or HTTP server.
///
/// ```
/// use nxm_server::ServerError;
///
/// let err = ServerError::Runtime(std::io::Error::other("no threads"));
/// assert_eq!(err.to_string(), "cannot start the async runtime");
/// ```
#[derive(Debug, thiserror::Error)]
pub enum ServerError {
    /// The Tokio runtime could not be created.
    #[error("cannot start the async runtime")]
    Runtime(#[source] io::Error),

    /// Invalid command-line arguments.
    #[error("invalid arguments: expected no arguments, `--transport stdio` or `--transport http`")]
    Arguments,

    /// The signal handler could not be installed.
    #[error("cannot install signal handler")]
    Signal(#[source] io::Error),

    /// The HTTP address could not be bound.
    #[error("cannot listen on the HTTP address")]
    Bind(#[source] io::Error),

    /// The HTTP server failed after binding.
    #[error("HTTP server failed")]
    Http(#[source] io::Error),

    /// The MCP service could not start (other than stdin closing early).
    #[error("MCP server initialization failed")]
    Initialize(#[source] Box<rmcp::service::ServerInitializeError>),

    /// The MCP service task failed.
    #[error("MCP server task failed")]
    Task(#[source] tokio::task::JoinError),

    /// HTTP security is enabled but `[auth]` is not fully configured.
    #[error("HTTP security is enabled but [auth] is not fully configured")]
    AuthNotConfigured,

    /// The JWKS could not be downloaded.
    #[error("cannot download the JWKS")]
    Jwks(#[source] FetchError),

    /// The JWKS contains no usable signing key.
    #[error("no usable signing key in the JWKS")]
    Validator(#[source] AuthError),

    /// The resource settings in `[auth]` are invalid.
    #[error("invalid resource settings in [auth]")]
    Resource(#[source] ResourceError),
}

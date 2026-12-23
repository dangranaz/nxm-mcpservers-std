//! Command-line transport selection.

use std::ffi::OsString;

use crate::error::ServerError;

/// Which transport the server should use.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Transport {
    /// Serve MCP over stdin/stdout.
    Stdio,
    /// Serve MCP over Streamable HTTP.
    Http,
}

/// Parses command-line arguments into a [`Transport`].
///
/// - No arguments → [`Transport::Stdio`].
/// - `--transport stdio` → [`Transport::Stdio`].
/// - `--transport http` → [`Transport::Http`].
/// - Anything else → [`ServerError::Arguments`].
///
/// # Example
///
/// ```
/// use std::ffi::OsString;
/// use nxm_server::{Transport, from_args};
///
/// assert!(matches!(from_args(Vec::<OsString>::new()), Ok(Transport::Stdio)));
/// assert!(matches!(
///     from_args([OsString::from("--transport"), OsString::from("http")]),
///     Ok(Transport::Http)
/// ));
/// assert!(matches!(
///     from_args([OsString::from("--transport"), OsString::from("ftp")]),
///     Err(_)
/// ));
/// ```
pub fn from_args(args: impl IntoIterator<Item = OsString>) -> Result<Transport, ServerError> {
    let args: Vec<OsString> = args.into_iter().collect();
    match args.as_slice() {
        [] => Ok(Transport::Stdio),
        [flag, value] if flag == "--transport" => match value.to_str() {
            Some("stdio") => Ok(Transport::Stdio),
            Some("http") => Ok(Transport::Http),
            _ => Err(ServerError::Arguments),
        },
        _ => Err(ServerError::Arguments),
    }
}

use thiserror::Error;

/// Errors from `bearer_token`.
///
/// ```
/// use nxm_auth::{BearerError, bearer_token};
///
/// let error = bearer_token(Some("Basic abc")).err().ok_or("expected a missing-token error")?;
/// assert_eq!(error, BearerError::Missing);
/// assert_eq!(error.to_string(), "missing token");
///
/// let error = bearer_token(Some("Bearer a b")).err().ok_or("expected a malformed-token error")?;
/// assert_eq!(error, BearerError::Malformed);
/// assert_eq!(error.to_string(), "malformed token");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Error, PartialEq, Eq)]
pub enum BearerError {
    /// No Authorization header or not a Bearer scheme.
    #[error("missing token")]
    Missing,
    /// Authorization header uses Bearer scheme but token is malformed.
    #[error("malformed token")]
    Malformed,
}

/// Extracts the Bearer token from an Authorization header value.
///
/// Returns the token if the header is a valid Bearer token, otherwise returns an error.
/// - `None`, empty string, or non-Bearer scheme → `BearerError::Missing`
/// - Bearer scheme (case-insensitive) followed by one or more spaces, then a b64token
///   (`[A-Za-z0-9-._~+/]+` followed by zero or more `=`) and nothing else → `Ok(token)`
/// - Bearer with empty token, invalid characters, spaces, or commas after token → `BearerError::Malformed`
///
/// ```
/// use nxm_auth::{BearerError, bearer_token};
///
/// assert_eq!(bearer_token(Some("Bearer abc.def-_~+/=="))?, "abc.def-_~+/==");
///
/// let missing = bearer_token(None).err().ok_or("expected a missing-token error")?;
/// assert_eq!(missing, BearerError::Missing);
///
/// let malformed = bearer_token(Some("Bearer a,b")).err().ok_or("expected a malformed-token error")?;
/// assert_eq!(malformed, BearerError::Malformed);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn bearer_token(header: Option<&str>) -> Result<&str, BearerError> {
    let header = header.ok_or(BearerError::Missing)?;
    let header = header.trim();

    if header.is_empty() {
        return Err(BearerError::Missing);
    }

    // Check for Bearer scheme (case-insensitive)
    let (scheme, token_part) = match header.split_once(' ') {
        Some((s, t)) => (s, t),
        None => return Err(BearerError::Malformed), // "Bearer" without space
    };

    if !scheme.eq_ignore_ascii_case("Bearer") {
        return Err(BearerError::Missing);
    }

    // `header` is trimmed, so after the first space there is always at least
    // one non-space character: the token cannot be empty here.
    let token = token_part.trim();

    // Validate b64token: [A-Za-z0-9-._~+/]+ followed by zero or more =
    // and nothing else
    let mut chars = token.chars().peekable();
    let mut has_data = false;

    while let Some(c) = chars.next() {
        if c == '=' {
            // Only padding allowed after this point
            for remaining in chars {
                if remaining != '=' {
                    return Err(BearerError::Malformed);
                }
            }
            break;
        }

        if !c.is_ascii_alphanumeric() && !matches!(c, '-' | '.' | '_' | '~' | '+' | '/') {
            return Err(BearerError::Malformed);
        }

        has_data = true;
    }

    if !has_data {
        return Err(BearerError::Malformed);
    }

    Ok(token)
}

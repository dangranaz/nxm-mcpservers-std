use serde_json::{Value, json};
use url::Url;

use super::{AuthFailure, Challenge, PRM_WELL_KNOWN, ResourceError};

/// Resource server metadata and challenge generation.
///
/// ```
/// use nxm_auth::ResourceServer;
///
/// let server = ResourceServer::new("https://mcp.example.com/mcp", "https://as.example.com", &[])?;
/// assert_eq!(
///     server.metadata_url(),
///     "https://mcp.example.com/.well-known/oauth-protected-resource/mcp"
/// );
/// assert_eq!(server.metadata_path(), "/.well-known/oauth-protected-resource/mcp");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
#[derive(Debug, Clone)]
pub struct ResourceServer {
    resource: String,
    issuer: String,
    scopes: Vec<String>,
    metadata_url: String,
    metadata_path: String,
}

impl ResourceServer {
    /// Creates a new resource server.
    ///
    /// The resource must use HTTP or HTTPS and have no credentials, query, or fragment.
    ///
    /// # Errors
    /// Returns `ResourceError::InvalidResource` if the resource URL is invalid.
    ///
    /// ```
    /// use nxm_auth::ResourceServer;
    ///
    /// let scopes = vec!["mcp:tools".to_string()];
    /// let server = ResourceServer::new(
    ///     "https://mcp.example.com/mcp",
    ///     "https://as.example.com",
    ///     &scopes,
    /// )?;
    /// assert_eq!(
    ///     server.metadata_url(),
    ///     "https://mcp.example.com/.well-known/oauth-protected-resource/mcp"
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn new(resource: &str, issuer: &str, scopes: &[String]) -> Result<Self, ResourceError> {
        let url = Url::parse(resource).map_err(|_| ResourceError::InvalidResource)?;

        if url.scheme() != "http" && url.scheme() != "https" {
            return Err(ResourceError::InvalidResource);
        }
        if url.username() != "" || url.password().is_some() {
            return Err(ResourceError::InvalidResource);
        }
        if url.query().is_some() {
            return Err(ResourceError::InvalidResource);
        }
        if url.fragment().is_some() {
            return Err(ResourceError::InvalidResource);
        }

        let path = url.path();
        let metadata_path = if path == "/" {
            PRM_WELL_KNOWN.to_string()
        } else {
            format!("{}{}", PRM_WELL_KNOWN, path)
        };

        if scopes
            .iter()
            .any(|s| s.is_empty() || s.chars().any(|c| c.is_whitespace() || c.is_control()))
        {
            return Err(ResourceError::InvalidScope);
        }

        let mut metadata_url = url.clone();
        metadata_url.set_path(&metadata_path);

        Ok(ResourceServer {
            resource: resource.to_string(),
            issuer: issuer.to_string(),
            scopes: scopes.to_vec(),
            metadata_url: metadata_url.to_string(),
            metadata_path,
        })
    }

    /// Returns the metadata URL.
    ///
    /// ```
    /// use nxm_auth::ResourceServer;
    ///
    /// let server = ResourceServer::new("https://mcp.example.com/mcp", "https://as.example.com", &[])?;
    /// assert_eq!(
    ///     server.metadata_url(),
    ///     "https://mcp.example.com/.well-known/oauth-protected-resource/mcp"
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn metadata_url(&self) -> &str {
        &self.metadata_url
    }

    /// Returns the metadata path.
    ///
    /// ```
    /// use nxm_auth::ResourceServer;
    ///
    /// let server = ResourceServer::new("https://mcp.example.com/mcp", "https://as.example.com", &[])?;
    /// assert_eq!(server.metadata_path(), "/.well-known/oauth-protected-resource/mcp");
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn metadata_path(&self) -> &str {
        &self.metadata_path
    }

    /// Returns the Protected Resource Metadata document as JSON (RFC 9728).
    ///
    /// ```
    /// use nxm_auth::ResourceServer;
    /// use serde_json::json;
    ///
    /// let scopes = vec!["mcp:tools".to_string()];
    /// let server = ResourceServer::new(
    ///     "https://mcp.example.com/mcp",
    ///     "https://AS.Example.com",
    ///     &scopes,
    /// )?;
    /// assert_eq!(server.metadata_json(), json!({
    ///     "resource": "https://mcp.example.com/mcp",
    ///     "authorization_servers": ["https://AS.Example.com"],
    ///     "scopes_supported": ["mcp:tools"],
    ///     "bearer_methods_supported": ["header"]
    /// }));
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn metadata_json(&self) -> Value {
        let mut obj = json!({
            "resource": self.resource,
            "authorization_servers": [self.issuer.clone()],
            "bearer_methods_supported": ["header"]
        });

        if !self.scopes.is_empty() {
            obj["scopes_supported"] = json!(self.scopes);
        }

        obj
    }

    /// Generates a WWW-Authenticate challenge for the given failure.
    ///
    /// ```
    /// use nxm_auth::{AuthFailure, ResourceServer};
    ///
    /// let scopes = vec!["mcp:tools".to_string()];
    /// let server = ResourceServer::new("https://mcp.example.com/mcp", "https://as.example.com", &scopes)?;
    /// let challenge = server.challenge(AuthFailure::MissingToken);
    /// assert_eq!(challenge.status, 401);
    /// assert_eq!(
    ///     challenge.www_authenticate,
    ///     r#"Bearer resource_metadata="https://mcp.example.com/.well-known/oauth-protected-resource/mcp", scope="mcp:tools""#
    /// );
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn challenge(&self, failure: AuthFailure) -> Challenge {
        let resource_metadata = format!(r#"resource_metadata="{}""#, self.metadata_url);

        let (status, www_authenticate) = match failure {
            AuthFailure::MissingToken => {
                if self.scopes.is_empty() {
                    (401, format!("Bearer {}", resource_metadata))
                } else {
                    let scope = self.scopes.join(" ");
                    let scope = escape_quoted_string(&scope);
                    (
                        401,
                        format!("Bearer {}, scope=\"{}\"", resource_metadata, scope),
                    )
                }
            }
            AuthFailure::MalformedRequest => (
                400,
                format!("Bearer error=\"invalid_request\", {}", resource_metadata),
            ),
            AuthFailure::InvalidToken => (
                401,
                format!("Bearer error=\"invalid_token\", {}", resource_metadata),
            ),
            AuthFailure::InsufficientScope => {
                if self.scopes.is_empty() {
                    (
                        403,
                        format!("Bearer error=\"insufficient_scope\", {}", resource_metadata),
                    )
                } else {
                    let scope = escape_quoted_string(&self.scopes.join(" "));
                    (
                        403,
                        format!(
                            "Bearer error=\"insufficient_scope\", scope=\"{}\", {}",
                            scope, resource_metadata
                        ),
                    )
                }
            }
        };

        Challenge {
            status,
            www_authenticate,
        }
    }
}

/// Escapes a string for use in a quoted-string (RFC 7230).
/// Backslash and double-quote are escaped.
fn escape_quoted_string(s: &str) -> String {
    s.replace('\\', "\\\\").replace('"', "\\\"")
}

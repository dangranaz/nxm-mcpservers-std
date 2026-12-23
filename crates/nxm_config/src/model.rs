/// Complete server configuration.
///
/// ```
/// use nxm_config::Config;
///
/// let config = Config::default();
/// assert_eq!(config.server.name, "nxm-mcpservers-std");
/// ```
#[derive(Debug, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
#[serde(default)]
pub struct Config {
    /// Development-only security flag. When `false`, disables OAuth validation.
    /// Only allowed in debug builds with loopback `http.bind`.
    /// Not serialized when `true` (default).
    #[doc(hidden)]
    #[serde(default = "default_nxm_sec", skip_serializing_if = "is_true")]
    pub nxm_sec: bool,
    /// `[server]` settings.
    pub server: ServerConfig,
    /// `[workspace]` settings.
    pub workspace: WorkspaceConfig,
    /// `[http]` settings.
    pub http: HttpConfig,
    /// `[logging]` settings.
    pub logging: LoggingConfig,
    /// `[auth]` settings.
    #[serde(skip_serializing_if = "AuthConfig::is_default")]
    pub auth: AuthConfig,
}

/// Returns the default value for `nxm_sec` (true).
fn default_nxm_sec() -> bool {
    true
}

/// Returns `true` if the value is `true`, used for `skip_serializing_if`.
fn is_true(value: &bool) -> bool {
    *value
}

impl Config {
    /// Returns whether security (OAuth validation) is enabled.
    ///
    /// This is the public API for checking the security flag.
    /// The field name `nxm_sec` is intentionally not mentioned in public docs.
    pub fn security_enabled(&self) -> bool {
        self.nxm_sec
    }
}

impl Default for Config {
    fn default() -> Self {
        tracing::debug!(target: "nxm_config::model", "creating default configuration");
        Self {
            nxm_sec: true,
            server: ServerConfig::default(),
            workspace: WorkspaceConfig::default(),
            http: HttpConfig::default(),
            logging: LoggingConfig::default(),
            auth: AuthConfig::default(),
        }
    }
}

/// `[server]` settings.
///
/// ```
/// use nxm_config::ServerConfig;
///
/// let config = ServerConfig::default();
/// assert_eq!(config.name, "nxm-mcpservers-std");
/// ```
#[derive(Debug, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ServerConfig {
    /// Human-readable server name.
    pub name: String,
}

/// `[workspace]` settings.
///
/// ```
/// use nxm_config::WorkspaceConfig;
///
/// let config = WorkspaceConfig::default();
/// assert_eq!(config.dir, "~/.nxm/ignore/nxm-mcpservers-std");
/// ```
#[derive(Debug, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct WorkspaceConfig {
    /// Working directory, before any `~` expansion.
    pub dir: String,
}

/// `[http]` settings.
///
/// ```
/// use nxm_config::HttpConfig;
///
/// let config = HttpConfig::default();
/// assert_eq!(config.bind, "127.0.0.1:8080");
/// ```
#[derive(Debug, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct HttpConfig {
    /// Numeric IP address and port on which the HTTP transport listens.
    pub bind: String,
}

/// `[logging]` settings.
///
/// ```
/// use nxm_config::LoggingConfig;
///
/// let config = LoggingConfig::default();
/// assert_eq!(config.level, "info");
/// ```
#[derive(Debug, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct LoggingConfig {
    /// Log level: `error`, `warn`, `info`, `debug`, or `trace`.
    pub level: String,
}

/// `[auth]` settings: the authorization server whose tokens the HTTP
/// transport will accept. Empty by default; configured only when `issuer`,
/// `audience` and `jwks_url` are all set. Values are kept as written.
///
/// ```
/// use nxm_config::AuthConfig;
///
/// assert!(!AuthConfig::default().is_configured());
///
/// let auth = AuthConfig {
///     issuer: Some("https://as.example.com".to_owned()),
///     audience: Some("https://mcp.example.com/mcp".to_owned()),
///     jwks_url: Some("https://as.example.com/keys".to_owned()),
///     required_scopes: vec!["mcp:tools".to_owned()],
/// };
/// assert!(auth.is_configured());
/// ```
#[derive(Debug, serde::Deserialize, serde::Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
#[serde(default)]
pub struct AuthConfig {
    /// Issuer URL of the Authorization Server (RFC 8414).
    /// Must be `https://`, or `http://` on loopback only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub issuer: Option<String>,
    /// Audience (resource URL) this server accepts tokens for.
    /// Must be `https://`, or `http://` on loopback only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub audience: Option<String>,
    /// JWKS URL for fetching signing keys.
    /// Must be `https://`, or `http://` on loopback only.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub jwks_url: Option<String>,
    /// Required scopes for token validation.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub required_scopes: Vec<String>,
}

/// Maximum number of entries in `[auth] required_scopes`.
///
/// ```
/// assert_eq!(nxm_config::MAX_REQUIRED_SCOPES, 32);
/// ```
pub const MAX_REQUIRED_SCOPES: usize = 32;

impl Default for AuthConfig {
    fn default() -> Self {
        tracing::debug!(target: "nxm_config::model", "creating default authentication configuration");
        Self {
            issuer: None,
            audience: None,
            jwks_url: None,
            required_scopes: Vec::new(),
        }
    }
}

impl AuthConfig {
    /// Returns `true` if `issuer`, `audience`, and `jwks_url` are all present.
    pub fn is_configured(&self) -> bool {
        self.issuer.is_some() && self.audience.is_some() && self.jwks_url.is_some()
    }

    /// Returns `true` if this is the default (empty) AuthConfig.
    /// Used for `skip_serializing_if` to omit the `[auth]` section when empty.
    fn is_default(&self) -> bool {
        self.issuer.is_none()
            && self.audience.is_none()
            && self.jwks_url.is_none()
            && self.required_scopes.is_empty()
    }
}

impl Default for ServerConfig {
    fn default() -> Self {
        tracing::debug!(target: "nxm_config::model", "creating default server configuration");
        Self {
            name: "nxm-mcpservers-std".to_owned(),
        }
    }
}

impl Default for WorkspaceConfig {
    fn default() -> Self {
        tracing::debug!(target: "nxm_config::model", "creating default workspace configuration");
        Self {
            dir: "~/.nxm/ignore/nxm-mcpservers-std".to_owned(),
        }
    }
}

impl Default for HttpConfig {
    fn default() -> Self {
        tracing::debug!(target: "nxm_config::model", "creating default HTTP configuration");
        Self {
            bind: "127.0.0.1:8080".to_owned(),
        }
    }
}

impl Default for LoggingConfig {
    fn default() -> Self {
        tracing::debug!(target: "nxm_config::model", "creating default logging configuration");
        Self {
            level: "info".to_owned(),
        }
    }
}

/// Error produced while loading, creating, parsing or validating configuration.
///
/// Messages never contain configuration values or file content.
///
/// ```
/// use nxm_config::{Config, ConfigError};
///
/// let result = "not valid TOML".parse::<Config>();
/// assert!(matches!(result, Err(ConfigError::InvalidToml(_))));
/// assert_eq!(ConfigError::InsecurePermissions.to_string(), "insecure file permissions");
/// ```
#[derive(Debug, thiserror::Error)]
pub enum ConfigError {
    /// The input is not valid TOML for the configuration schema.
    #[error("invalid TOML configuration")]
    InvalidToml(#[source] toml::de::Error),
    /// A configuration field failed validation.
    #[error("invalid configuration: {field}")]
    Validation { field: String },
    /// The user's home directory could not be determined.
    #[error("home directory not found")]
    HomeNotFound,
    /// An I/O error occurred while accessing the configuration file.
    #[error("I/O error during {op}")]
    Io {
        /// The operation that failed (e.g., "read", "write", "create_dir").
        op: &'static str,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The configuration file exceeds the maximum allowed size.
    #[error("configuration file too large")]
    FileTooLarge,
    /// The configuration file or its directory is group- or world-writable.
    #[error("insecure file permissions")]
    InsecurePermissions,
    /// The configuration file path is a symbolic link.
    #[error("configuration file is a symbolic link")]
    Symlink,
    /// `.nxmignore` exists but is not a regular file.
    #[error("expected a regular file")]
    NotAFile,
    /// Watching the configuration file failed (missing directory or watcher error).
    #[error("failed to watch the configuration directory: {0}")]
    Watch(#[source] notify::Error),
}

impl ConfigError {
    pub(crate) fn validation(field: impl Into<String>) -> Self {
        Self::Validation {
            field: field.into(),
        }
    }
}

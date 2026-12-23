/// Error produced while opening or configuring the log file.
///
/// ```
/// use nxm_logs::LogError;
///
/// assert_eq!(LogError::InvalidLevel.to_string(), "invalid log level");
/// ```
#[derive(Debug, thiserror::Error)]
pub enum LogError {
    /// The level is not one of `error`, `warn`, `info`, `debug`, `trace`.
    #[error("invalid log level")]
    InvalidLevel,
    /// The file name is not a single plain path component.
    #[error("invalid log file name")]
    InvalidFileName,
    /// An I/O operation on the log directory or file failed.
    #[error("I/O error during {op}")]
    Io {
        /// The operation that failed (e.g. "create_dir", "open_append").
        op: &'static str,
        /// The underlying I/O error.
        #[source]
        source: std::io::Error,
    },
    /// The log directory or file path is a symbolic link.
    #[error("log path is a symbolic link")]
    Symlink,
    /// A rotation setting is zero (`max_file_bytes` or `max_files`).
    #[error("invalid rotation settings: max_file_bytes and max_files must be at least 1")]
    InvalidRotation,
    /// A global subscriber is already installed in this process.
    #[error("a global log subscriber is already installed")]
    AlreadyInstalled,
}

pub(crate) fn io_error(op: &'static str) -> impl FnOnce(std::io::Error) -> LogError {
    move |source| LogError::Io { op, source }
}

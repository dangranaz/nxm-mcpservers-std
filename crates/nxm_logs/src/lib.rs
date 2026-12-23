//! Log management: write-only, human-readable file logging.
//!
//! Logs are written only to a file, one line per event, and are never read back
//! by the product.
//!
//! ```
//! use nxm_logs::{FileLogManager, LogManager, LogSettings};
//!
//! let dir = tempfile::tempdir()?;
//! let manager = FileLogManager::open(&LogSettings::new(dir.path(), "app.log", "info"))?;
//! tracing::dispatcher::with_default(&manager.dispatch(), || {
//!     tracing::info!(target: "app::start", port = 8080, "listening");
//! });
//! let written = std::fs::read_to_string(manager.log_path())?;
//! assert!(written.contains(" INFO app::start: listening port=8080"));
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```

mod error;
mod file;
mod level;
mod manager;
mod sanitize;
mod writer;

pub use error::LogError;
pub use manager::{
    DEFAULT_MAX_FILE_BYTES, DEFAULT_MAX_FILES, FileLogManager, LogManager, LogSettings,
};

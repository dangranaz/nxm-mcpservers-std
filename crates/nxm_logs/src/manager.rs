//! The log management interface and its file implementation.

use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU8, Ordering};
use std::sync::{Arc, Mutex};

use tracing::subscriber::Interest;
use tracing_subscriber::filter::DynFilterFn;
use tracing_subscriber::prelude::*;
use tracing_subscriber::{Registry, fmt};

use crate::error::io_error;
use crate::writer::{FileState, FileWriter};
use crate::{LogError, file, level};

/// Default maximum size of the log file before rotation (10 MiB).
///
/// ```
/// assert_eq!(nxm_logs::DEFAULT_MAX_FILE_BYTES, 10 * 1024 * 1024);
/// ```
pub const DEFAULT_MAX_FILE_BYTES: u64 = 10 * 1024 * 1024;

/// Default number of rotated files kept next to the active one.
///
/// ```
/// assert_eq!(nxm_logs::DEFAULT_MAX_FILES, 5);
/// ```
pub const DEFAULT_MAX_FILES: u32 = 5;

/// Where and at which level to write the log file.
///
/// ```
/// use nxm_logs::LogSettings;
///
/// let settings = LogSettings::new("/tmp/logs", "app.log", "info");
/// assert_eq!(settings.file_name, "app.log");
/// ```
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LogSettings {
    /// Directory of the log file; created with mode 0o700 if missing.
    pub dir: PathBuf,
    /// File name inside `dir`: one plain component, no separators.
    pub file_name: String,
    /// Initial level: `error`, `warn`, `info`, `debug` or `trace`.
    pub level: String,
    /// Maximum size of the active log file in bytes. When writing a line
    /// would exceed this limit (and the file is not empty), the file is
    /// rotated before the line is written. Must be at least 1.
    pub max_file_bytes: u64,
    /// Number of rotated files to keep (`<name>.1` ..= `<name>.<max_files>`).
    /// Must be at least 1.
    pub max_files: u32,
}

impl LogSettings {
    /// Creates settings with the default rotation policy
    /// ([`DEFAULT_MAX_FILE_BYTES`] and [`DEFAULT_MAX_FILES`]).
    ///
    /// ```
    /// use nxm_logs::LogSettings;
    ///
    /// let settings = LogSettings::new("/tmp/logs", "app.log", "info");
    /// assert_eq!(settings.max_file_bytes, 10 * 1024 * 1024);
    /// assert_eq!(settings.max_files, 5);
    /// ```
    pub fn new(
        dir: impl Into<PathBuf>,
        file_name: impl Into<String>,
        level: impl Into<String>,
    ) -> Self {
        Self {
            dir: dir.into(),
            file_name: file_name.into(),
            level: level.into(),
            max_file_bytes: DEFAULT_MAX_FILE_BYTES,
            max_files: DEFAULT_MAX_FILES,
        }
    }
}

/// Management interface for write-only logs.
///
/// ```
/// use nxm_logs::{FileLogManager, LogManager, LogSettings};
///
/// let dir = tempfile::tempdir()?;
/// let manager = FileLogManager::open(&LogSettings::new(dir.path(), "app.log", "info"))?;
/// let logs: &dyn LogManager = &manager;
/// logs.set_level("debug")?;
/// assert_eq!(logs.level(), "debug");
/// assert_eq!(logs.log_path(), dir.path().join("app.log"));
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait LogManager: Send + Sync {
    /// Changes the level at runtime; an invalid level leaves it unchanged.
    fn set_level(&self, level: &str) -> Result<(), LogError>;
    /// Current level name.
    fn level(&self) -> String;
    /// Path of the log file.
    fn log_path(&self) -> &Path;
}

/// Writes events synchronously to one file, one line per event.
///
/// ```
/// use nxm_logs::{FileLogManager, LogManager, LogSettings};
///
/// let dir = tempfile::tempdir()?;
/// let manager = FileLogManager::open(&LogSettings::new(dir.path().join("logs"), "app.log", "warn"))?;
/// assert!(manager.log_path().is_file());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct FileLogManager {
    path: PathBuf,
    level: Arc<AtomicU8>,
    file: Arc<Mutex<FileState>>,
}

impl FileLogManager {
    /// Validates the settings, creates the directory and file if missing and
    /// opens the file for appending (existing content is never truncated).
    ///
    /// Returns [`LogError::InvalidRotation`] when `max_file_bytes` or
    /// `max_files` is zero.
    pub fn open(settings: &LogSettings) -> Result<Self, LogError> {
        tracing::debug!(target: "nxm_logs::manager", "ENTER open");
        if settings.max_file_bytes == 0 || settings.max_files == 0 {
            return Err(LogError::InvalidRotation);
        }
        let level = level::index_of(&settings.level)?;
        let (path, file) = file::open_log_file(&settings.dir, &settings.file_name)?;
        let size = file.metadata().map_err(io_error("stat_open_file"))?.len();
        let state = FileState::new(
            file,
            size,
            settings.dir.clone(),
            settings.file_name.clone(),
            settings.max_file_bytes,
            settings.max_files,
        );
        tracing::debug!(target: "nxm_logs::manager", "EXIT open");
        Ok(Self {
            path,
            level: Arc::new(AtomicU8::new(level)),
            file: Arc::new(Mutex::new(state)),
        })
    }

    /// Subscriber writing to this manager's file; follows `set_level` at runtime.
    pub fn dispatch(&self) -> tracing::Dispatch {
        let level = Arc::clone(&self.level);
        let filter = DynFilterFn::new(move |meta, _| {
            // `Interest::sometimes()` forces re-evaluation of the filter for every
            // event, so a callsite seen before `set_level` is not stuck with the
            // old interest decision (the bug fixed in task 11). `filter_fn` alone
            // caches the per-callsite result at first use.
            *meta.level() <= level::level_of(level.load(Ordering::Relaxed))
        })
        .with_callsite_filter(|_| Interest::sometimes());
        let layer = fmt::layer()
            .with_ansi(false)
            .with_target(true)
            // A failed write is dropped silently: never print to stderr (SEC-13).
            .log_internal_errors(false)
            .with_writer(FileWriter::new(Arc::clone(&self.file)))
            .with_filter(filter);
        tracing::Dispatch::new(Registry::default().with(layer))
    }

    /// Installs `dispatch()` as the process-wide subscriber.
    ///
    /// Returns `LogError::AlreadyInstalled` if a global subscriber exists.
    pub fn install_global(&self) -> Result<(), LogError> {
        tracing::debug!(target: "nxm_logs::manager", "installing global subscriber");
        tracing::dispatcher::set_global_default(self.dispatch())
            .map_err(|_| LogError::AlreadyInstalled)
    }
}

impl LogManager for FileLogManager {
    fn set_level(&self, level: &str) -> Result<(), LogError> {
        self.level.store(level::index_of(level)?, Ordering::Relaxed);
        tracing::info!(target: "nxm_logs::manager", level, "log level changed");
        Ok(())
    }

    fn level(&self) -> String {
        level::name_of(self.level.load(Ordering::Relaxed)).to_owned()
    }

    fn log_path(&self) -> &Path {
        &self.path
    }
}

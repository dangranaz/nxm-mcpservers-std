//! Startup preparation: logs, configuration, watcher and working directory.
//!
//! The server prepares its environment before serving stdio: it opens (or
//! creates) the log file, installs it as the process-wide subscriber, opens
//! the configuration store, applies the configured log level, ensures the
//! working directory and its `.nxmignore` exist, then starts the filesystem
//! watcher and a thread that applies every later valid `logging.level`
//! change while the server runs, without a restart. Any error before serving
//! is logged and reported to [`crate::run`], which exits with code 1.
use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::sync::mpsc::Receiver;

use nxm_config::{Config, ConfigError, ConfigStore, ConfigWatcher, FileConfigStore, user_home};
use nxm_logs::{FileLogManager, LogError, LogManager, LogSettings};
/// File name of the log file inside `<home>/.nxm/logs/<product>/`.
///
/// # Example
///
/// ```
/// assert_eq!(nxm_server::startup::LOG_FILE_NAME, "nxm-mcpservers-std.log");
/// ```
pub const LOG_FILE_NAME: &str = "nxm-mcpservers-std.log";

/// Directory that holds the product's log file: `<home>/.nxm/logs/<product>`.
///
/// # Example
///
/// ```
/// use std::path::{Path, PathBuf};
///
/// assert_eq!(
///     nxm_server::startup::log_dir(Path::new("/home/user")),
///     PathBuf::from("/home/user/.nxm/logs/nxm-mcpservers-std"),
/// );
/// ```
pub fn log_dir(home: &Path) -> PathBuf {
    home.join(".nxm")
        .join("logs")
        .join(nxm_config::PRODUCT_NAME)
}

/// Error before the stdio server starts. The `Display` forwards the source,
/// so the log line keeps the detail (for `ConfigError::Validation` the field
/// name, never the rejected value).
#[derive(Debug, thiserror::Error)]
pub(crate) enum StartupError {
    /// The configuration or the environment could not be loaded.
    #[error("{0}")]
    Config(#[from] ConfigError),
    /// The log file could not be opened or installed.
    #[error("{0}")]
    Logs(#[from] LogError),
    /// The configuration notification thread could not be started.
    #[error("cannot start the configuration thread: {0}")]
    Thread(#[from] std::io::Error),
}
/// Keeps the startup resources alive while the server runs: the filesystem
/// watcher, the configuration store (its subscribers feed the notification
/// thread) and the log manager shared with that thread.
///
/// Fields drop in declaration order: the watcher stops first (no more
/// reloads), then the store closes the notification channel (the
/// `nxm-log-level` thread ends), then the manager closes the log file.
// The fields are never read: they are held only for their drop side effects
// (stop the watcher, close the notification channel, close the log file), in
// declaration order. QUA-02 allows one single-item `allow` with this reason.
#[allow(dead_code)]
pub(crate) struct Runtime {
    watcher: ConfigWatcher,
    store: Arc<FileConfigStore>,
    manager: Arc<FileLogManager>,
}

impl Runtime {
    /// Returns the current configuration.
    pub(crate) fn config(&self) -> Arc<Config> {
        self.store.current()
    }
}

/// Prepares logs (level `info`), opens the configuration store, applies its
/// `logging.level`, ensures the working directory exists, then starts the
/// watcher and the `nxm-log-level` thread that applies every later valid
/// `logging.level` change without a restart.
///
/// The returned [`Runtime`] must stay alive while the server runs. On any
/// error the function logs nothing itself; the caller is responsible for the
/// `startup failed` line.
///
/// Order: logs first, so that a configuration failure is still logged; the
/// level is raised/lowered only after a valid configuration is in place.
pub(crate) fn prepare() -> Result<Runtime, StartupError> {
    let home = user_home()?;
    let manager = Arc::new(FileLogManager::open(&LogSettings::new(
        log_dir(&home),
        LOG_FILE_NAME,
        "info",
    ))?);
    manager.install_global()?;
    tracing::info!(target: "nxm_server::startup", version = env!("CARGO_PKG_VERSION"), "server started");
    let store = Arc::new(FileConfigStore::open(&home)?);
    manager.set_level(&store.current().logging.level)?;
    // Log warning if security is disabled (nxm_sec = false)
    if !store.current().security_enabled() {
        tracing::warn!(target: "nxm_server::startup", "security disabled (nxm_sec=false), development only");
    }
    nxm_config::ensure_workspace(&home, &store.current())?;
    let rx = store.subscribe();
    let watcher = nxm_config::watch(store.clone(), &home)?;
    let thread_manager = Arc::clone(&manager);
    std::thread::Builder::new()
        .name("nxm-log-level".to_owned())
        .spawn(move || apply_level_changes(rx, thread_manager))?;
    Ok(Runtime {
        watcher,
        store,
        manager,
    })
}

/// Applies the `logging.level` of every new valid configuration at runtime.
/// The loop ends when the store closes the channel.
fn apply_level_changes(rx: Receiver<Arc<Config>>, manager: Arc<FileLogManager>) {
    while let Ok(config) = rx.recv() {
        match manager.set_level(&config.logging.level) {
            Ok(()) => {
                tracing::info!(target: "nxm_server::config", "configuration reloaded")
            }
            Err(err) => tracing::warn!(
                target: "nxm_server::config",
                error = %err,
                "invalid log level; keeping the previous one"
            ),
        }
    }
}

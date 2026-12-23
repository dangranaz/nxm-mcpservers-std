//! Filesystem watcher that reloads the configuration when the file changes.
//!
//! Watches `<home>/.nxm/config/` (non-recursive) and, whenever the
//! `<PRODUCT_NAME>.toml` file changes, waits for a quiet period of
//! [`RELOAD_DEBOUNCE`] and then calls [`ConfigStore::reload`] once. Whatever
//! [`ConfigStore::reload`] guarantees (validation, notifications, "an invalid
//! configuration is never applied") is reused as-is; this module adds no
//! reload logic of its own.
//!
//! Errors coming from the filesystem or from `reload` are logged and never
//! stop the watcher. Dropping [`ConfigWatcher`] stops watching and joins the
//! worker thread.

use std::ffi::OsStr;
use std::sync::Arc;
use std::sync::mpsc::{self, Receiver, RecvTimeoutError};
use std::thread::{JoinHandle, spawn};
use std::time::{Duration, Instant};

use notify::{Event, RecursiveMode, Watcher};

use crate::file::PRODUCT_NAME;
use crate::{ConfigError, ConfigStore};

/// How long the watcher waits for a pause in filesystem activity before
/// reloading the configuration. Every event concerning the configuration
/// file restarts the wait.
///
/// # Example
///
/// ```
/// assert_eq!(nxm_config::RELOAD_DEBOUNCE, std::time::Duration::from_millis(200));
/// ```
pub const RELOAD_DEBOUNCE: Duration = Duration::from_millis(200);

/// Watches the configuration directory and reloads `store` when the
/// configuration file changes.
///
/// The returned watcher owns the underlying filesystem watcher and the worker
/// thread. Dropping it stops watching and joins the thread, so no reload
/// happens after the drop returns.
///
/// # Errors
///
/// Returns [`ConfigError::Watch`] when the configuration directory
/// `<home>/.nxm/config/` does not exist or the filesystem watcher cannot be
/// created; in that case no directory is created and nothing is watched.
///
/// # Example
///
/// ```
/// use std::sync::Arc;
///
/// use nxm_config::{FileConfigStore, watch};
///
/// let home = tempfile::tempdir()?;
/// let store = Arc::new(FileConfigStore::open(home.path())?);
/// let watcher = watch(store, home.path())?;
/// drop(watcher);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn watch(
    store: Arc<dyn ConfigStore>,
    home: &std::path::Path,
) -> Result<ConfigWatcher, ConfigError> {
    let config_dir = home.join(".nxm").join("config");
    if !config_dir.is_dir() {
        return Err(ConfigError::Watch(
            notify::Error::path_not_found().set_paths(vec![config_dir]),
        ));
    }
    let (tx, rx) = mpsc::channel::<notify::Result<Event>>();
    let mut watcher = notify::recommended_watcher(move |res| {
        // If the receiver is gone the watcher is being dropped; drop the event.
        let _ = tx.send(res);
    })
    .map_err(ConfigError::Watch)?;
    watcher
        .watch(&config_dir, RecursiveMode::NonRecursive)
        .map_err(ConfigError::Watch)?;
    let config_file = format!("{PRODUCT_NAME}.toml");
    let worker = spawn(move || worker_loop(&rx, store.as_ref(), &config_file));
    Ok(ConfigWatcher {
        watcher: Some(watcher),
        worker: Some(worker),
    })
}

/// Owns the filesystem watcher and its worker thread.
///
/// Dropping stops watching and joins the worker thread (bounded by
/// [`RELOAD_DEBOUNCE`] plus scheduling latency).
///
/// # Example
///
/// ```
/// use std::sync::Arc;
///
/// use nxm_config::{FileConfigStore, watch};
///
/// let home = tempfile::tempdir()?;
/// let store = Arc::new(FileConfigStore::open(home.path())?);
/// let watcher = watch(store, home.path())?;
/// drop(watcher);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct ConfigWatcher {
    watcher: Option<notify::RecommendedWatcher>,
    worker: Option<JoinHandle<()>>,
}

impl Drop for ConfigWatcher {
    fn drop(&mut self) {
        // Closing the watch drops the event sender, which ends the worker loop.
        drop(self.watcher.take());
        if let Some(worker) = self.worker.take() {
            // The worker exits once the channel closes; bound is one RELOAD_DEBOUNCE.
            let _ = worker.join();
        }
    }
}

fn worker_loop(rx: &Receiver<notify::Result<Event>>, store: &dyn ConfigStore, config_file: &str) {
    while let Ok(first) = rx.recv() {
        let mut pending = first
            .as_ref()
            .is_ok_and(|ev| event_targets_config(ev, config_file));
        let mut deadline = Instant::now() + RELOAD_DEBOUNCE;
        loop {
            let now = Instant::now();
            if now >= deadline {
                break;
            }
            match rx.recv_timeout(deadline - now) {
                Ok(event) => match event {
                    Ok(event) => {
                        if event_targets_config(&event, config_file) {
                            pending = true;
                            deadline = Instant::now() + RELOAD_DEBOUNCE;
                        }
                    }
                    Err(err) => {
                        tracing::warn!(target: "nxm_config::watch", error = %err, "filesystem event error");
                    }
                },
                Err(RecvTimeoutError::Timeout) => break,
                Err(RecvTimeoutError::Disconnected) => {
                    if pending {
                        reload_and_log(store);
                    }
                    return;
                }
            }
        }
        if pending {
            reload_and_log(store);
        }
    }
}

fn reload_and_log(store: &dyn ConfigStore) {
    if let Err(err) = store.reload() {
        tracing::warn!(target: "nxm_config::watch", error = %err, "reload failed; keeping the previous configuration");
    }
}

/// True when at least one path of the event is the watched configuration file.
/// Paths are matched by file name only: the watched directory can be reported
/// with a canonicalized prefix (e.g. `/var` → `/private/var` on macOS).
fn event_targets_config(event: &Event, config_file: &str) -> bool {
    event
        .paths
        .iter()
        .any(|path| path.file_name() == Some(OsStr::new(config_file)))
}

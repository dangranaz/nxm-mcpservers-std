//! In-memory configuration store with reload and change notifications.

use std::path::{Path, PathBuf};
use std::sync::mpsc::{Receiver, Sender, channel};
use std::sync::{Arc, Mutex, MutexGuard, PoisonError, RwLock, RwLockReadGuard, RwLockWriteGuard};

use crate::file::{load, load_or_create};
use crate::{Config, ConfigError};

/// Result of a [`ConfigStore::reload`] call.
///
/// # Example
///
/// ```
/// use nxm_config::ReloadOutcome;
///
/// assert_ne!(ReloadOutcome::Changed, ReloadOutcome::Unchanged);
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ReloadOutcome {
    /// The reloaded file equals the current configuration; no notification is sent.
    Unchanged,
    /// The reloaded file differs; it became the current configuration and every live
    /// subscriber received exactly one notification.
    Changed,
}

/// Configuration store: current value, reload from file, subscriptions to changes.
///
/// # Example
///
/// ```
/// use nxm_config::{ConfigStore, FileConfigStore, ReloadOutcome};
///
/// let home = tempfile::tempdir()?;
/// let store = FileConfigStore::open(home.path())?;
/// let _rx = store.subscribe();
/// assert_eq!(store.reload()?, ReloadOutcome::Unchanged);
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub trait ConfigStore: Send + Sync {
    /// Returns the current configuration.
    fn current(&self) -> Arc<Config>;

    /// Reloads the configuration from the file.
    ///
    /// On success with a changed file, the new configuration becomes current and each
    /// live subscriber receives exactly one notification. On any error (missing,
    /// invalid, symlinked, insecure or oversized file) the current configuration is
    /// kept, nothing is notified, and the file is neither created nor modified.
    fn reload(&self) -> Result<ReloadOutcome, ConfigError>;

    /// Returns a receiver that gets one `Arc<Config>` per applied change.
    ///
    /// The current value is not sent on subscription; read it with
    /// [`ConfigStore::current`]. A receiver that is dropped is removed from the
    /// subscriber list on the first failed send, without error.
    fn subscribe(&self) -> Receiver<Arc<Config>>;
}

/// File-backed [`ConfigStore`]: keeps the current configuration in memory and
/// reloads it from disk on request.
///
/// # Example
///
/// ```
/// use nxm_config::{ConfigStore, FileConfigStore};
///
/// let home = tempfile::tempdir()?;
/// let store = FileConfigStore::open(home.path())?;
/// assert_eq!(store.current().server.name, "nxm-mcpservers-std");
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub struct FileConfigStore {
    home: PathBuf,
    current: RwLock<Arc<Config>>,
    subscribers: Mutex<Vec<Sender<Arc<Config>>>>,
    reload_lock: Mutex<()>,
}

impl FileConfigStore {
    /// Opens the store at `home`, creating the configuration file with defaults if missing.
    ///
    /// # Example
    ///
    /// ```
    /// use nxm_config::FileConfigStore;
    ///
    /// let home = tempfile::tempdir()?;
    /// let store = FileConfigStore::open(home.path())?;
    /// assert!(home.path().join(".nxm/config/nxm-mcpservers-std.toml").is_file());
    /// # Ok::<(), Box<dyn std::error::Error>>(())
    /// ```
    pub fn open(home: &Path) -> Result<Self, ConfigError> {
        tracing::debug!(target: "nxm_config::store", "ENTER FileConfigStore::open");
        let config = load_or_create(home)?;
        let store = Self {
            home: home.to_path_buf(),
            current: RwLock::new(Arc::new(config)),
            subscribers: Mutex::new(Vec::new()),
            reload_lock: Mutex::new(()),
        };
        tracing::debug!(target: "nxm_config::store", "EXIT FileConfigStore::open");
        Ok(store)
    }
}

impl ConfigStore for FileConfigStore {
    fn current(&self) -> Arc<Config> {
        read_lock(&self.current).clone()
    }

    fn reload(&self) -> Result<ReloadOutcome, ConfigError> {
        tracing::debug!(target: "nxm_config::store", "ENTER reload");
        // Serialize reloads so concurrent callers cannot notify twice for one change.
        let _guard = lock(&self.reload_lock);
        let fresh = load(&self.home)?;
        let mut current = write_lock(&self.current);
        if **current == fresh {
            tracing::debug!(target: "nxm_config::store", "EXIT reload (unchanged)");
            return Ok(ReloadOutcome::Unchanged);
        }
        let new = Arc::new(fresh);
        *current = new.clone();
        drop(current);
        let mut subscribers = lock(&self.subscribers);
        subscribers.retain(|sender| sender.send(new.clone()).is_ok());
        tracing::debug!(target: "nxm_config::store", "EXIT reload (changed)");
        Ok(ReloadOutcome::Changed)
    }

    fn subscribe(&self) -> Receiver<Arc<Config>> {
        let (tx, rx) = channel();
        lock(&self.subscribers).push(tx);
        rx
    }
}

/// Locks a mutex, recovering from poisoning instead of panicking.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
}

/// Read-locks, recovering from poisoning instead of panicking.
fn read_lock<T>(lock: &RwLock<T>) -> RwLockReadGuard<'_, T> {
    lock.read().unwrap_or_else(PoisonError::into_inner)
}

/// Write-locks, recovering from poisoning instead of panicking.
fn write_lock<T>(lock: &RwLock<T>) -> RwLockWriteGuard<'_, T> {
    lock.write().unwrap_or_else(PoisonError::into_inner)
}

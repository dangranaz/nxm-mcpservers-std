//! Shared helpers for integration tests.

use std::fs;
use std::path::{Path, PathBuf};

use std::sync::Arc;
use std::sync::mpsc::{self, Receiver};

use nxm_config::{Config, ConfigStore, PRODUCT_NAME, ReloadOutcome};

/// Writes a valid configuration file with the given logging level into `home`.
///
/// Returns the configuration file path.
#[allow(dead_code)] // shared helper: each test binary uses only a subset of these
pub fn write_config_with_level(
    home: &Path,
    level: &str,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let dir = home.join(".nxm").join("config");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{PRODUCT_NAME}.toml"));
    fs::write(&path, config_contents(level))?;
    Ok(path)
}

/// Returns the configuration file path for `home`.
#[allow(dead_code)] // shared helper: each test binary uses only a subset of these
pub fn config_file(home: &Path) -> PathBuf {
    home.join(".nxm")
        .join("config")
        .join(format!("{PRODUCT_NAME}.toml"))
}

/// Writes a valid configuration file with the given server name into `home`.
///
/// Returns the configuration file path.
#[allow(dead_code)] // shared helper: each test binary uses only a subset of these
pub fn write_config_with_server_name(
    home: &Path,
    server_name: &str,
) -> Result<PathBuf, Box<dyn std::error::Error>> {
    let dir = home.join(".nxm").join("config");
    fs::create_dir_all(&dir)?;
    let path = dir.join(format!("{PRODUCT_NAME}.toml"));
    fs::write(&path, config_contents_named("info", server_name))?;
    Ok(path)
}

/// A fake store that counts `reload` calls and never changes its configuration.
///
/// Used to test the watcher without touching the file system semantics of the
/// real store.
#[allow(dead_code)] // shared helper: each test binary uses only a subset of these
pub struct CountingStore {
    current: Arc<Config>,
    calls: std::sync::atomic::AtomicUsize,
}

#[allow(dead_code)]
impl CountingStore {
    pub fn new(config: Config) -> Self {
        Self {
            current: Arc::new(config),
            calls: std::sync::atomic::AtomicUsize::new(0),
        }
    }

    pub fn calls(&self) -> usize {
        self.calls.load(std::sync::atomic::Ordering::SeqCst)
    }
}

impl ConfigStore for CountingStore {
    fn current(&self) -> Arc<Config> {
        Arc::clone(&self.current)
    }

    fn reload(&self) -> Result<ReloadOutcome, nxm_config::ConfigError> {
        self.calls.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
        Ok(ReloadOutcome::Unchanged)
    }

    fn subscribe(&self) -> Receiver<Arc<Config>> {
        let (_tx, rx) = mpsc::channel();
        rx
    }
}

/// Serializes the given config contents into the given level variant.
///
/// The TOML is kept in sync with `write_config_with_level`.
#[allow(dead_code)]
pub fn config_contents(level: &str) -> String {
    config_contents_named(level, "nxm-mcpservers-std")
}

/// Serializes the given config contents into the given level variant and
/// server name.
#[allow(dead_code)]
pub fn config_contents_named(level: &str, server_name: &str) -> String {
    format!(
        "[server]\nname = \"{server_name}\"\n\n\
         [workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\n\n\
         [http]\nbind = \"127.0.0.1:8080\"\n\n\
         [logging]\nlevel = \"{level}\"\n"
    )
}

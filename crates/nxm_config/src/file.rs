//! File-based configuration loading and creation.

use std::fs::{self, File};
use std::io::{Read, Write};
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use crate::{Config, ConfigError};

/// Product name used for configuration file and directory naming.
///
/// # Example
///
/// ```
/// use nxm_config::PRODUCT_NAME;
/// assert_eq!(PRODUCT_NAME, "nxm-mcpservers-std");
/// ```
pub const PRODUCT_NAME: &str = "nxm-mcpservers-std";

/// Maximum allowed size of the configuration file in bytes (64 KiB).
///
/// # Example
///
/// ```
/// use nxm_config::MAX_CONFIG_BYTES;
/// assert_eq!(MAX_CONFIG_BYTES, 64 * 1024);
/// ```
pub const MAX_CONFIG_BYTES: u64 = 64 * 1024;

/// Group- or world-writable permission bits.
const INSECURE_MODE_BITS: u32 = 0o022;

/// Returns the configuration file path for the given home directory.
///
/// The path is `<home>/.nxm/config/<PRODUCT_NAME>.toml`.
///
/// # Example
///
/// ```
/// use std::path::Path;
/// use nxm_config::config_path;
///
/// let home = Path::new("/home/user");
/// let path = config_path(home);
/// assert_eq!(path, Path::new("/home/user/.nxm/config/nxm-mcpservers-std.toml"));
/// ```
pub fn config_path(home: &Path) -> PathBuf {
    tracing::debug!(target: "nxm_config::file", "ENTER config_path");
    let result = home
        .join(".nxm")
        .join("config")
        .join(format!("{PRODUCT_NAME}.toml"));
    tracing::debug!(target: "nxm_config::file", "EXIT config_path");
    result
}

/// Returns the user's home directory.
///
/// Returns `ConfigError::HomeNotFound` if the home directory cannot be determined.
///
/// # Example
///
/// ```
/// use nxm_config::user_home;
///
/// let home = user_home()?;
/// assert!(home.is_absolute());
/// # Ok::<(), nxm_config::ConfigError>(())
/// ```
pub fn user_home() -> Result<PathBuf, ConfigError> {
    tracing::debug!(target: "nxm_config::file", "ENTER user_home");
    let result = std::env::home_dir().ok_or(ConfigError::HomeNotFound);
    tracing::debug!(target: "nxm_config::file", "EXIT user_home");
    result
}

/// Loads the configuration from the given home directory, or creates it with defaults.
///
/// If the directory `<home>/.nxm/config/` doesn't exist, it is created with mode 0o700.
/// If the configuration file doesn't exist, it is created with mode 0o600 containing
/// the default configuration serialized as TOML.
/// If the file exists, it is parsed and validated; it is never rewritten.
///
/// # Example
///
/// ```
/// use nxm_config::{Config, load_or_create};
///
/// let home = tempfile::tempdir()?;
/// let config = load_or_create(home.path())?;
/// assert_eq!(config, Config::default());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn load_or_create(home: &Path) -> Result<Config, ConfigError> {
    tracing::debug!(target: "nxm_config::file", "ENTER load_or_create");
    let path = config_path(home);
    let result = match path.symlink_metadata() {
        Ok(meta) if meta.file_type().is_symlink() => Err(ConfigError::Symlink),
        Ok(_) => ensure_dir(&path).and_then(|()| read_existing(&path)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            ensure_dir(&path).and_then(|()| create_default(&path))
        }
        Err(e) => Err(io_error("stat_file", e)),
    };
    tracing::debug!(target: "nxm_config::file", ok = result.is_ok(), "EXIT load_or_create");
    result
}

/// Loads and validates the existing configuration file, without creating anything.
///
/// Applies the same checks as [`load_or_create`] (symlink, permissions, size limit,
/// parse and validate). If the file does not exist, returns `ConfigError::Io` whose
/// `source.kind()` is `NotFound`; neither the directory nor the file is created.
///
/// # Example
///
/// ```
/// use nxm_config::{Config, load, load_or_create};
///
/// let home = tempfile::tempdir()?;
/// load_or_create(home.path())?; // create the file first
/// let config = load(home.path())?;
/// assert_eq!(config, Config::default());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn load(home: &Path) -> Result<Config, ConfigError> {
    tracing::debug!(target: "nxm_config::file", "ENTER load");
    let path = config_path(home);
    let result = match path.symlink_metadata() {
        Ok(meta) if meta.file_type().is_symlink() => Err(ConfigError::Symlink),
        Ok(_) => check_dir(&path).and_then(|()| read_existing(&path)),
        Err(e) => Err(io_error("stat_file", e)),
    };
    tracing::debug!(target: "nxm_config::file", ok = result.is_ok(), "EXIT load");
    result
}

/// Creates the parent directory (0o700) if missing and rejects an insecure one.
fn ensure_dir(path: &Path) -> Result<(), ConfigError> {
    let dir = path
        .parent()
        .ok_or_else(|| io_error("get_parent", std::io::Error::other("no parent")))?;
    if !dir.exists() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(|e| io_error("create_dir", e))?;
    }
    check_dir(path)
}

/// Rejects a group- or world-writable configuration directory, without creating it.
fn check_dir(path: &Path) -> Result<(), ConfigError> {
    let dir = path
        .parent()
        .ok_or_else(|| io_error("get_parent", std::io::Error::other("no parent")))?;
    let meta = fs::metadata(dir).map_err(|e| io_error("stat_dir", e))?;
    if meta.mode() & INSECURE_MODE_BITS != 0 {
        return Err(ConfigError::InsecurePermissions);
    }
    Ok(())
}

/// Writes the default configuration to a new file (0o600) through a single handle.
fn create_default(path: &Path) -> Result<Config, ConfigError> {
    let config = Config::default();
    let toml =
        toml::to_string(&config).map_err(|e| io_error("serialize", std::io::Error::other(e)))?;
    // `create_new` fails if anything (including a symlink) already exists at `path`.
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(0o600)
        .open(path)
        .map_err(|e| io_error("create_file", e))?;
    if let Err(e) = file
        .write_all(toml.as_bytes())
        .and_then(|()| file.sync_all())
    {
        // Never leave an empty or partial file behind: it would load as defaults.
        drop(file);
        let _ = fs::remove_file(path);
        return Err(io_error("write", e));
    }
    Ok(config)
}

/// Opens the existing file once and checks identity, permissions and size on the handle.
fn read_existing(path: &Path) -> Result<Config, ConfigError> {
    let file = File::open(path).map_err(|e| io_error("open", e))?;
    let meta = file.metadata().map_err(|e| io_error("stat_open_file", e))?;
    // The path must still be the same regular file we opened (not swapped for a symlink).
    let link = path
        .symlink_metadata()
        .map_err(|e| io_error("stat_file", e))?;
    if link.file_type().is_symlink() || link.dev() != meta.dev() || link.ino() != meta.ino() {
        return Err(ConfigError::Symlink);
    }
    if meta.mode() & INSECURE_MODE_BITS != 0 {
        return Err(ConfigError::InsecurePermissions);
    }
    if meta.len() > MAX_CONFIG_BYTES {
        return Err(ConfigError::FileTooLarge);
    }
    let mut content = String::new();
    let read = file
        .take(MAX_CONFIG_BYTES + 1)
        .read_to_string(&mut content)
        .map_err(|e| io_error("read", e))?;
    if read as u64 > MAX_CONFIG_BYTES {
        return Err(ConfigError::FileTooLarge);
    }
    let config: Config = content.parse()?;
    config.validate()?;
    Ok(config)
}

fn io_error(op: &'static str, source: std::io::Error) -> ConfigError {
    ConfigError::Io { op, source }
}

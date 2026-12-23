//! Working-directory expansion and `.nxmignore` creation.

use std::fs;
use std::io::Write;
use std::os::unix::fs::{DirBuilderExt, OpenOptionsExt};
use std::path::{Path, PathBuf};

use crate::ConfigError;

use super::Config;

/// Expands the configured working directory without accessing the filesystem.
///
/// `~` expands to `home`, `~/rest` expands below `home`, and an absolute path
/// is returned unchanged.
///
/// # Example
///
/// ```
/// use std::path::Path;
/// use nxm_config::{Config, workspace_dir};
///
/// let mut config = Config::default();
/// config.workspace.dir = "~/project".to_owned();
/// assert_eq!(
///     workspace_dir(Path::new("/home/user"), &config),
///     Path::new("/home/user/project"),
/// );
/// ```
pub fn workspace_dir(home: &Path, config: &Config) -> PathBuf {
    tracing::debug!(target: "nxm_config::workspace", "ENTER workspace_dir");
    let configured = config.workspace.dir.as_str();
    let result = if configured == "~" {
        home.to_path_buf()
    } else if let Some(rest) = configured.strip_prefix("~/") {
        home.join(rest)
    } else {
        PathBuf::from(configured)
    };
    tracing::debug!(target: "nxm_config::workspace", "EXIT workspace_dir");
    result
}

/// Ensures the working directory and `.nxmignore` exist.
///
/// Calls `config.validate()` first. Creates the working directory with mode
/// `0o700` if missing, then creates `.nxmignore` with mode `0o600` containing
/// exactly `NXMIGNORE_HEADER` if missing. Existing entries are left untouched.
///
/// Returns `ConfigError::Symlink` if the working directory or `.nxmignore` is a
/// symlink, and `ConfigError::NotAFile` if `.nxmignore` exists but is not a
/// regular file.
///
/// # Example
///
/// ```
/// use std::path::Path;
/// use nxm_config::{Config, ensure_workspace, NXMIGNORE_HEADER};
///
/// let home = tempfile::tempdir()?;
/// let config = Config::default();
/// let dir = ensure_workspace(home.path(), &config)?;
/// assert!(dir.join(".nxmignore").is_file());
/// # Ok::<(), Box<dyn std::error::Error>>(())
/// ```
pub fn ensure_workspace(home: &Path, config: &Config) -> Result<PathBuf, ConfigError> {
    tracing::debug!(target: "nxm_config::workspace", "ENTER ensure_workspace");
    config.validate()?;

    let dir = workspace_dir(home, config);

    // Only reject a symlink for the last component of the working directory.
    stat_no_symlink(&dir, "stat_workspace_dir")?;

    if !dir.exists() {
        fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(&dir)
            .map_err(|e| ConfigError::Io {
                op: "create_workspace_dir",
                source: e,
            })?;
    }

    let nxmignore = dir.join(NXMIGNORE_FILE);
    match stat_no_symlink(&nxmignore, "stat_nxmignore")? {
        Some(meta) if !meta.file_type().is_file() => {
            tracing::debug!(
                target: "nxm_config::workspace",
                "EXIT ensure_workspace (.nxmignore is not a regular file)"
            );
            return Err(ConfigError::NotAFile);
        }
        Some(_) => {} // existing regular file: leave untouched
        None => {}
    }

    if !nxmignore.exists() {
        let mut file = fs::OpenOptions::new()
            .write(true)
            .create_new(true)
            .mode(0o600)
            .open(&nxmignore)
            .map_err(|e| ConfigError::Io {
                op: "create_nxmignore",
                source: e,
            })?;
        if let Err(e) = file
            .write_all(NXMIGNORE_HEADER.as_bytes())
            .and_then(|()| file.sync_all())
        {
            drop(file);
            let _ = fs::remove_file(&nxmignore);
            return Err(ConfigError::Io {
                op: "write_nxmignore",
                source: e,
            });
        }
    }

    tracing::debug!(target: "nxm_config::workspace", "EXIT ensure_workspace (created)");
    Ok(dir)
}

/// Stats `path` without following symlinks.
///
/// Returns `Ok(None)` when the path does not exist, `Err(ConfigError::Symlink)`
/// when the last component is a symlink, and `Ok(Some(metadata))` otherwise.
fn stat_no_symlink(path: &Path, op: &'static str) -> Result<Option<fs::Metadata>, ConfigError> {
    match path.symlink_metadata() {
        Ok(meta) if meta.file_type().is_symlink() => Err(ConfigError::Symlink),
        Ok(meta) => Ok(Some(meta)),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(None),
        Err(e) => Err(ConfigError::Io { op, source: e }),
    }
}

/// File name of the exclusion list inside the working directory.
///
/// ```
/// assert_eq!(nxm_config::NXMIGNORE_FILE, ".nxmignore");
/// ```
pub const NXMIGNORE_FILE: &str = ".nxmignore";

/// Exact content written to a newly created `.nxmignore`.
///
/// ```
/// assert!(nxm_config::NXMIGNORE_HEADER.starts_with("# .nxmignore"));
/// ```
pub const NXMIGNORE_HEADER: &str = "# .nxmignore for nxm-mcpservers-std\n\
     # One path pattern per line. Lines starting with # are comments.\n\
     # Exclusion only: this file is not a security boundary.\n";

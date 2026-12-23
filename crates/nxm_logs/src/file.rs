//! Safe opening of the log directory and file.

use std::fs::{self, File, OpenOptions};
use std::io::ErrorKind;
use std::os::unix::fs::{DirBuilderExt, MetadataExt, OpenOptionsExt};
use std::path::{Component, Path, PathBuf};

use crate::LogError;
use crate::error::io_error;

/// Opens `dir/file_name` for appending, creating the directory (0o700) and the
/// file (0o600) if missing. Symlinks are rejected; existing content is kept.
pub(crate) fn open_log_file(dir: &Path, file_name: &str) -> Result<(PathBuf, File), LogError> {
    validate_file_name(file_name)?;
    ensure_dir(dir)?;
    let path = dir.join(file_name);
    let file = match path.symlink_metadata() {
        Ok(meta) if meta.file_type().is_symlink() => return Err(LogError::Symlink),
        Ok(_) => OpenOptions::new()
            .append(true)
            .open(&path)
            .map_err(io_error("open_append"))?,
        Err(e) if e.kind() == ErrorKind::NotFound => OpenOptions::new()
            .append(true)
            .create_new(true)
            .mode(0o600)
            .open(&path)
            .map_err(io_error("create_file"))?,
        Err(e) => return Err(io_error("stat_file")(e)),
    };
    // The path must still be the regular file we opened (not swapped for a symlink).
    let opened = file.metadata().map_err(io_error("stat_open_file"))?;
    let link = path.symlink_metadata().map_err(io_error("stat_file"))?;
    if link.file_type().is_symlink() || link.dev() != opened.dev() || link.ino() != opened.ino() {
        return Err(LogError::Symlink);
    }
    Ok((path, file))
}

/// The file name must be one plain component: no separators, no `..`.
fn validate_file_name(file_name: &str) -> Result<(), LogError> {
    let mut components = Path::new(file_name).components();
    match (components.next(), components.next()) {
        (Some(Component::Normal(_)), None) => Ok(()),
        _ => Err(LogError::InvalidFileName),
    }
}

fn ensure_dir(dir: &Path) -> Result<(), LogError> {
    match dir.symlink_metadata() {
        Ok(meta) if meta.file_type().is_symlink() => Err(LogError::Symlink),
        Ok(meta) if meta.is_dir() => Ok(()),
        Ok(_) => Err(io_error("stat_dir")(std::io::Error::other(
            "not a directory",
        ))),
        Err(e) if e.kind() == ErrorKind::NotFound => fs::DirBuilder::new()
            .recursive(true)
            .mode(0o700)
            .create(dir)
            .map_err(io_error("create_dir")),
        Err(e) => Err(io_error("stat_dir")(e)),
    }
}

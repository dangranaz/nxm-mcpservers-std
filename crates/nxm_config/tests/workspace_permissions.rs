use nxm_config::{Config, ensure_workspace};
use std::fs;
use std::os::unix::fs::MetadataExt;
use tempfile::tempdir;

#[test]
fn created_dir_0700_file_0600() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path();
    let config = Config::default();

    let dir = ensure_workspace(home, &config)?;

    let dir_meta = fs::metadata(&dir)?;
    let dir_mode = dir_meta.mode() & 0o777;
    assert_eq!(dir_mode, 0o700, "directory mode should be 0o700");

    let nxmignore = dir.join(".nxmignore");
    let file_meta = fs::metadata(&nxmignore)?;
    let file_mode = file_meta.mode() & 0o777;
    assert_eq!(file_mode, 0o600, "file mode should be 0o600");

    Ok(())
}

use nxm_config::{Config, ConfigError, NXMIGNORE_HEADER, ensure_workspace};
use std::fs;
use std::os::unix::fs::{DirBuilderExt, MetadataExt};
use tempfile::tempdir;

#[test]
fn existing_nxmignore_untouched() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path();
    let config = Config::default();

    let dir = ensure_workspace(home, &config)?;
    let nxmignore = dir.join(".nxmignore");

    // Overwrite with custom content
    fs::write(&nxmignore, "# custom\n")?;

    let dir2 = ensure_workspace(home, &config)?;
    assert_eq!(dir, dir2);

    let content = fs::read_to_string(&nxmignore)?;
    assert_eq!(content, "# custom\n");

    Ok(())
}

#[test]
fn existing_dir_permissions_unchanged() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path();

    // Create workspace dir with 0o755 first
    let workspace_dir = home.join(".nxm/ignore/nxm-mcpservers-std");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o755)
        .create(&workspace_dir)?;

    let mut config = Config::default();
    config.workspace.dir = "~/.nxm/ignore/nxm-mcpservers-std".to_owned();

    let dir = ensure_workspace(home, &config)?;
    assert_eq!(dir, workspace_dir);

    let dir_meta = fs::metadata(&dir)?;
    let dir_mode = dir_meta.mode() & 0o777;
    assert_eq!(dir_mode, 0o755, "existing directory mode should stay 0o755");

    // .nxmignore should have been created
    let nxmignore = dir.join(".nxmignore");
    assert!(nxmignore.is_file());
    let content = fs::read_to_string(&nxmignore)?;
    assert_eq!(content, NXMIGNORE_HEADER);

    Ok(())
}

#[test]
fn nxmignore_directory_is_not_a_file() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path();

    // Create workspace dir
    let workspace_dir = home.join(".nxm/ignore/nxm-mcpservers-std");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&workspace_dir)?;

    // Make .nxmignore a directory
    let nxmignore = workspace_dir.join(".nxmignore");
    fs::create_dir(&nxmignore)?;

    let config = Config::default();
    let result = ensure_workspace(home, &config);
    assert!(
        matches!(&result, Err(ConfigError::NotAFile)),
        "directory .nxmignore should yield NotAFile"
    );

    Ok(())
}

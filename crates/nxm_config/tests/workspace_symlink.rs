use nxm_config::{Config, ConfigError, ensure_workspace};
use std::fs;
use std::os::unix::fs::{DirBuilderExt, symlink};
use tempfile::tempdir;

#[test]
fn symlinked_workspace_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path();

    // Create a real target directory
    let real_dir = home.join("real_workspace");
    fs::create_dir_all(&real_dir)?;

    // Create symlink at workspace dir location
    let workspace_dir = home.join(".nxm/ignore/nxm-mcpservers-std");
    fs::create_dir_all(
        workspace_dir
            .parent()
            .ok_or("workspace dir has no parent")?,
    )?;
    symlink(&real_dir, &workspace_dir)?;

    assert!(workspace_dir.symlink_metadata()?.file_type().is_symlink());

    let config = Config::default();
    let result = ensure_workspace(home, &config);
    assert!(
        matches!(&result, Err(ConfigError::Symlink)),
        "symlinked workspace dir should yield Symlink"
    );

    // Nothing should be created inside the target
    let target_entries: Vec<_> = fs::read_dir(&real_dir)?.collect();
    assert!(
        target_entries.is_empty(),
        "symlink target should remain untouched"
    );

    Ok(())
}

#[test]
fn symlinked_nxmignore_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path();

    // Create workspace dir
    let workspace_dir = home.join(".nxm/ignore/nxm-mcpservers-std");
    fs::DirBuilder::new()
        .recursive(true)
        .mode(0o700)
        .create(&workspace_dir)?;

    // Create a real target file
    let real_file = home.join("real_nxmignore");
    fs::write(&real_file, "# real\n")?;

    // Make .nxmignore a symlink
    let nxmignore = workspace_dir.join(".nxmignore");
    symlink(&real_file, &nxmignore)?;

    assert!(nxmignore.symlink_metadata()?.file_type().is_symlink());

    let config = Config::default();
    let result = ensure_workspace(home, &config);
    assert!(
        matches!(&result, Err(ConfigError::Symlink)),
        "symlinked .nxmignore should yield Symlink"
    );

    // Target file should be unchanged
    let content = fs::read_to_string(&real_file)?;
    assert_eq!(content, "# real\n");

    Ok(())
}

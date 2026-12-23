use nxm_config::{Config, ConfigError, NXMIGNORE_HEADER, ensure_workspace};
use std::fs;
use tempfile::tempdir;

#[test]
fn creates_dir_and_nxmignore() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path();
    let config = Config::default();

    let dir = ensure_workspace(home, &config)?;

    assert_eq!(dir, home.join(".nxm/ignore/nxm-mcpservers-std"));
    assert!(dir.is_dir());

    let nxmignore = dir.join(".nxmignore");
    assert!(nxmignore.is_file());
    let content = fs::read_to_string(&nxmignore)?;
    assert_eq!(content, NXMIGNORE_HEADER);

    Ok(())
}

#[test]
fn nxmignore_has_exact_header() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path();
    let config = Config::default();

    let dir = ensure_workspace(home, &config)?;
    let content = fs::read_to_string(dir.join(".nxmignore"))?;
    assert_eq!(content, NXMIGNORE_HEADER);

    Ok(())
}

#[test]
fn invalid_config_creates_nothing() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path();
    let mut config = Config::default();
    config.workspace.dir = "foo".to_owned();

    let result = ensure_workspace(home, &config);
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "workspace.dir"),
        "invalid workspace.dir should be rejected"
    );

    // Nothing should have been created in the home
    let entries: Vec<_> = fs::read_dir(home)?.collect();
    assert!(entries.is_empty(), "home should remain untouched");

    Ok(())
}

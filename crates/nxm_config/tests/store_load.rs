mod common;

use nxm_config::{ConfigError, MAX_CONFIG_BYTES, load, load_or_create};
use std::fs;
use std::os::unix::fs::{PermissionsExt, symlink};

#[test]
fn load_does_not_create_missing_file() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;

    let result = load(tmp.path());
    assert!(
        matches!(&result, Err(ConfigError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound),
        "missing file should yield Io with NotFound, got {result:?}"
    );
    assert!(
        !tmp.path().join(".nxm").exists(),
        "load must not create the config directory"
    );

    Ok(())
}

#[test]
fn load_applies_file_checks() -> Result<(), Box<dyn std::error::Error>> {
    // symlink -> Symlink
    let tmp = tempfile::tempdir()?;
    let home = tmp.path();
    let real = home.join("real.toml");
    fs::write(&real, toml::to_string(&nxm_config::Config::default())?)?;
    let link = common::config_file(home);
    fs::create_dir_all(link.parent().ok_or("no parent")?)?;
    symlink(&real, &link)?;
    let result = load(home);
    assert!(
        matches!(&result, Err(ConfigError::Symlink)),
        "symlinked config should yield Symlink, got {result:?}"
    );

    // group/world-writable file (0o666) -> InsecurePermissions
    let tmp = tempfile::tempdir()?;
    let home = tmp.path();
    load_or_create(home)?;
    let path = common::config_file(home);
    let mut perms = fs::metadata(&path)?.permissions();
    perms.set_mode(0o666);
    fs::set_permissions(&path, perms)?;
    let result = load(home);
    assert!(
        matches!(&result, Err(ConfigError::InsecurePermissions)),
        "0o666 config should yield InsecurePermissions, got {result:?}"
    );

    // group/world-writable directory (0o777) -> InsecurePermissions, like load_or_create
    let tmp = tempfile::tempdir()?;
    let home = tmp.path();
    load_or_create(home)?;
    let dir = common::config_file(home)
        .parent()
        .ok_or("no parent")?
        .to_path_buf();
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o777))?;
    let result = load(home);
    fs::set_permissions(&dir, fs::Permissions::from_mode(0o700))?;
    assert!(
        matches!(&result, Err(ConfigError::InsecurePermissions)),
        "0o777 config dir should yield InsecurePermissions, got {result:?}"
    );

    // file larger than MAX_CONFIG_BYTES -> FileTooLarge
    let tmp = tempfile::tempdir()?;
    let home = tmp.path();
    load_or_create(home)?;
    let path = common::config_file(home);
    let big = "x".repeat(MAX_CONFIG_BYTES as usize + 1);
    fs::write(&path, big)?;
    let result = load(home);
    assert!(
        matches!(&result, Err(ConfigError::FileTooLarge)),
        "oversized config should yield FileTooLarge, got {result:?}"
    );

    Ok(())
}

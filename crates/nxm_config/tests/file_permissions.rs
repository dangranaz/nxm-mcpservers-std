use nxm_config::{ConfigError, PRODUCT_NAME, load_or_create};
use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use tempfile::tempdir;

#[test]
fn created_dir_0700_file_0600() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path().to_path_buf();

    let _config = load_or_create(&home)?;

    let config_dir = home.join(".nxm").join("config");
    let config_file = config_dir.join(format!("{PRODUCT_NAME}.toml"));

    // Check directory permissions (0o700)
    let dir_meta = fs::metadata(&config_dir)?;
    let dir_mode = dir_meta.mode() & 0o777;
    assert_eq!(
        dir_mode, 0o700,
        "directory mode should be 0o700, got {dir_mode:o}"
    );

    // Check file permissions (0o600)
    let file_meta = fs::metadata(&config_file)?;
    let file_mode = file_meta.mode() & 0o777;
    assert_eq!(
        file_mode, 0o600,
        "file mode should be 0o600, got {file_mode:o}"
    );
    Ok(())
}

#[test]
fn rejects_group_or_world_writable() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path().to_path_buf();

    // First create the config normally
    let _config = load_or_create(&home)?;

    let config_dir = home.join(".nxm").join("config");
    let config_file = config_dir.join(format!("{PRODUCT_NAME}.toml"));

    // Test group-writable file (0o660)
    let mut perms = fs::metadata(&config_file)?.permissions();
    perms.set_mode(0o660);
    fs::set_permissions(&config_file, perms)?;

    let result = load_or_create(&home);
    assert!(
        matches!(result, Err(ConfigError::InsecurePermissions)),
        "group-writable file should be rejected"
    );

    // Reset to 0o600
    let mut perms = fs::metadata(&config_file)?.permissions();
    perms.set_mode(0o600);
    fs::set_permissions(&config_file, perms)?;

    // Test world-writable file (0o666)
    let mut perms = fs::metadata(&config_file)?.permissions();
    perms.set_mode(0o666);
    fs::set_permissions(&config_file, perms)?;

    let result = load_or_create(&home);
    assert!(
        matches!(result, Err(ConfigError::InsecurePermissions)),
        "world-writable file should be rejected"
    );

    // Test group-writable directory (0o770)
    let mut perms = fs::metadata(&config_file)?.permissions();
    perms.set_mode(0o600);
    fs::set_permissions(&config_file, perms)?;

    let mut dir_perms = fs::metadata(&config_dir)?.permissions();
    dir_perms.set_mode(0o770);
    fs::set_permissions(&config_dir, dir_perms)?;

    let result = load_or_create(&home);
    assert!(
        matches!(result, Err(ConfigError::InsecurePermissions)),
        "group-writable directory should be rejected"
    );

    // Test world-writable directory (0o777)
    let mut dir_perms = fs::metadata(&config_dir)?.permissions();
    dir_perms.set_mode(0o777);
    fs::set_permissions(&config_dir, dir_perms)?;

    let result = load_or_create(&home);
    assert!(
        matches!(result, Err(ConfigError::InsecurePermissions)),
        "world-writable directory should be rejected"
    );

    // 0o644 should be accepted (owner read/write, group read, world read)
    let mut perms = fs::metadata(&config_file)?.permissions();
    perms.set_mode(0o644);
    fs::set_permissions(&config_file, perms)?;

    let mut dir_perms = fs::metadata(&config_dir)?.permissions();
    dir_perms.set_mode(0o755);
    fs::set_permissions(&config_dir, dir_perms)?;

    let result = load_or_create(&home);
    assert!(
        result.is_ok(),
        "0o644 file and 0o755 directory should be accepted"
    );
    Ok(())
}

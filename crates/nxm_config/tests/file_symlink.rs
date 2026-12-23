use nxm_config::{ConfigError, PRODUCT_NAME, load_or_create};
use std::fs;
use std::os::unix::fs::symlink;
use tempfile::tempdir;

#[test]
fn symlinked_config_is_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path().to_path_buf();

    // Create the real config file
    let real_config_dir = home.join("real_config");
    fs::create_dir_all(&real_config_dir)?;
    let real_config_file = real_config_dir.join("real.toml");

    let valid_toml = r#"
[server]
name = "test"

[workspace]
dir = "~/.nxm/ignore/test"

[http]
bind = "127.0.0.1:8080"

[logging]
level = "info"

[auth]
"#;
    fs::write(&real_config_file, valid_toml)?;

    // Create the expected config directory structure
    let config_dir = home.join(".nxm").join("config");
    fs::create_dir_all(&config_dir)?;

    // Create a symlink at the expected config file location pointing to the real file
    let config_file = config_dir.join(format!("{PRODUCT_NAME}.toml"));
    symlink(&real_config_file, &config_file)?;

    // Verify it's a symlink
    let meta = fs::symlink_metadata(&config_file)?;
    assert!(meta.file_type().is_symlink());

    // load_or_create should reject the symlink
    let result = load_or_create(&home);
    assert!(
        matches!(result, Err(ConfigError::Symlink)),
        "symlinked config should be rejected with ConfigError::Symlink"
    );
    Ok(())
}

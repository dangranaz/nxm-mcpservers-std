use nxm_config::{ConfigError, PRODUCT_NAME, load_or_create};
use std::fs;
use tempfile::tempdir;

#[test]
fn existing_file_is_read_not_rewritten() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path().to_path_buf();

    // Create a config file with custom values
    let config_dir = home.join(".nxm").join("config");
    fs::create_dir_all(&config_dir)?;
    let config_file = config_dir.join(format!("{PRODUCT_NAME}.toml"));

    let custom_toml = r#"[server]
name = "custom-server"

[workspace]
dir = "~/.nxm/ignore/custom"

[http]
bind = "127.0.0.1:9090"

[logging]
level = "debug"
"#;
    fs::write(&config_file, custom_toml)?;
    let original_bytes = fs::read(&config_file)?;

    // Load the config
    let config = load_or_create(&home)?;

    // Verify the custom values were loaded
    assert_eq!(config.server.name, "custom-server");
    assert_eq!(config.workspace.dir, "~/.nxm/ignore/custom");
    assert_eq!(config.http.bind, "127.0.0.1:9090");
    assert_eq!(config.logging.level, "debug");

    // Verify the file was not rewritten (bytes identical)
    let current_bytes = fs::read(&config_file)?;
    assert_eq!(
        current_bytes, original_bytes,
        "file should not be rewritten"
    );
    Ok(())
}

#[test]
fn invalid_file_is_error_and_untouched() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path().to_path_buf();

    let config_dir = home.join(".nxm").join("config");
    fs::create_dir_all(&config_dir)?;
    let config_file = config_dir.join(format!("{PRODUCT_NAME}.toml"));

    // Case 1: Invalid TOML
    let invalid_toml = "this is not valid toml [[[";
    fs::write(&config_file, invalid_toml)?;
    let original_bytes = fs::read(&config_file)?;

    let result = load_or_create(&home);
    assert!(
        matches!(result, Err(ConfigError::InvalidToml(_))),
        "invalid TOML should return InvalidToml error"
    );

    // File should be untouched
    let current_bytes = fs::read(&config_file)?;
    assert_eq!(
        current_bytes, original_bytes,
        "file should not be modified on invalid TOML"
    );

    // Case 2: Valid TOML but fails validation (invalid logging level)
    let invalid_config_toml = r#"[server]
name = "test"

[workspace]
dir = "~/.nxm/ignore/test"

[http]
bind = "127.0.0.1:8080"

[logging]
level = "verbose"
"#;
    fs::write(&config_file, invalid_config_toml)?;
    let original_bytes = fs::read(&config_file)?;

    let result = load_or_create(&home);
    assert!(
        matches!(result, Err(ConfigError::Validation { field }) if field == "logging.level"),
        "invalid logging level should return Validation error"
    );

    // File should be untouched
    let current_bytes = fs::read(&config_file)?;
    assert_eq!(
        current_bytes, original_bytes,
        "file should not be modified on validation error"
    );

    // Case 3: Valid TOML but fails validation (invalid http.bind)
    let invalid_bind_toml = r#"[server]
name = "test"

[workspace]
dir = "~/.nxm/ignore/test"

[http]
bind = "not-an-address"

[logging]
level = "info"
"#;
    fs::write(&config_file, invalid_bind_toml)?;
    let original_bytes = fs::read(&config_file)?;

    let result = load_or_create(&home);
    assert!(
        matches!(result, Err(ConfigError::Validation { field }) if field == "http.bind"),
        "invalid http.bind should return Validation error"
    );

    // File should be untouched
    let current_bytes = fs::read(&config_file)?;
    assert_eq!(
        current_bytes, original_bytes,
        "file should not be modified on validation error"
    );
    Ok(())
}

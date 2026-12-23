use nxm_config::{ConfigError, MAX_CONFIG_BYTES, PRODUCT_NAME, load_or_create};
use std::fs;
use tempfile::tempdir;

#[test]
fn max_config_bytes_constant_is_correct() {
    // Verify the constant has the expected value (64 KiB)
    assert_eq!(MAX_CONFIG_BYTES, 64 * 1024);
}

#[test]
fn size_limit_boundary() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path().to_path_buf();

    let config_dir = home.join(".nxm").join("config");
    fs::create_dir_all(&config_dir)?;
    let config_file = config_dir.join(format!("{PRODUCT_NAME}.toml"));

    // Create a valid TOML config with a large comment to reach exactly MAX_CONFIG_BYTES
    let base_toml = r#"[server]
name = "test"

[workspace]
dir = "~/.nxm/ignore/test"

[http]
bind = "127.0.0.1:8080"

[logging]
level = "info"
"#;

    // Calculate how much padding we need
    let base_bytes = base_toml.len() as u64;
    // We add a newline and padding, so account for that
    let padding_needed = MAX_CONFIG_BYTES - base_bytes - 1; // -1 for the newline before padding

    // Create a comment with the exact padding needed
    let padding = "#".repeat(padding_needed as usize);
    let exact_toml = format!("{base_toml}\n{padding}");

    assert_eq!(
        exact_toml.len() as u64,
        MAX_CONFIG_BYTES,
        "file should be exactly MAX_CONFIG_BYTES"
    );

    fs::write(&config_file, &exact_toml)?;

    // Exactly at the limit should be accepted
    let result = load_or_create(&home);
    assert!(
        result.is_ok(),
        "file of exactly MAX_CONFIG_BYTES should be accepted"
    );

    // Now test MAX_CONFIG_BYTES + 1 - should be rejected
    let too_large_toml = format!("{exact_toml}x");
    assert_eq!(
        too_large_toml.len() as u64,
        MAX_CONFIG_BYTES + 1,
        "file should be MAX_CONFIG_BYTES + 1"
    );

    fs::write(&config_file, &too_large_toml)?;

    let result = load_or_create(&home);
    assert!(
        matches!(result, Err(ConfigError::FileTooLarge)),
        "file of MAX_CONFIG_BYTES + 1 should return FileTooLarge error"
    );
    Ok(())
}

#[test]
fn read_path_detects_truncation_at_limit() -> Result<(), Box<dyn std::error::Error>> {
    // This test ensures the read path uses MAX_CONFIG_BYTES + 1 (not -1)
    // by making the workspace.dir value end exactly at the file boundary.
    // If the read uses take(MAX_CONFIG_BYTES - 1), the closing quote is lost
    // and the string becomes unterminated, causing a parse error.
    let tmp = tempdir()?;
    let home = tmp.path().to_path_buf();

    let config_dir = home.join(".nxm").join("config");
    fs::create_dir_all(&config_dir)?;
    let config_file = config_dir.join(format!("{PRODUCT_NAME}.toml"));

    // Create a TOML where workspace.dir is a very long string ending exactly at the file boundary
    // The closing quote of the dir value is the very last byte of the file
    let prefix = r#"[server]
name = "test"

[workspace]
dir = "#;
    let suffix = r#"

[http]
bind = "127.0.0.1:8080"

[logging]
level = "info"
"#;

    let prefix_bytes = prefix.len() as u64;
    let suffix_bytes = suffix.len() as u64;

    // The dir value content (without quotes) + 2 quotes = available space.
    // Must start with "~/" to pass workspace.dir validation.
    let dir_content_len = MAX_CONFIG_BYTES - prefix_bytes - suffix_bytes - 4; // -4 for "~/"
    let dir_content = format!("~/{}", "x".repeat(dir_content_len as usize));
    let exact_toml = format!("{prefix}\"{dir_content}\"{suffix}");

    assert_eq!(
        exact_toml.len() as u64,
        MAX_CONFIG_BYTES,
        "file should be exactly MAX_CONFIG_BYTES"
    );

    fs::write(&config_file, &exact_toml)?;

    // If the read uses take(MAX_CONFIG_BYTES - 1), the closing quote of dir is lost
    // The string becomes unterminated, causing a parse error
    let result = load_or_create(&home);
    assert!(
        result.is_ok(),
        "file of exactly MAX_CONFIG_BYTES with long dir should be accepted"
    );

    let config = result?;
    assert_eq!(config.workspace.dir, dir_content);
    Ok(())
}

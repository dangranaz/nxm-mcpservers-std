use nxm_config::{PRODUCT_NAME, load_or_create};
use std::fs;
use tempfile::tempdir;

#[test]
fn errors_do_not_leak_file_content() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path().to_path_buf();

    let config_dir = home.join(".nxm").join("config");
    fs::create_dir_all(&config_dir)?;
    let config_file = config_dir.join(format!("{PRODUCT_NAME}.toml"));

    // Case 1: Invalid TOML with sentinel value
    let sentinel = "SENTINEL-42";
    let invalid_toml = format!("logging.level = \"{sentinel}\"\n[[[");
    fs::write(&config_file, &invalid_toml)?;

    let result = load_or_create(&home);
    let err_msg = match result.as_ref().err() {
        Some(e) => e.to_string(),
        None => String::new(),
    };
    assert!(
        !err_msg.contains(sentinel),
        "error message should not contain sentinel value: {err_msg}"
    );

    // Case 2: Valid TOML but fails validation (invalid logging level) with sentinel
    let invalid_config_toml = format!(
        r#"
[server]
name = "test"

[workspace]
dir = "~/.nxm/ignore/test"

[http]
bind = "127.0.0.1:8080"

[logging]
level = "{sentinel}"
"#
    );
    fs::write(&config_file, &invalid_config_toml)?;

    let result = load_or_create(&home);
    // Should be a validation error (not parse error), field = logging.level
    assert!(
        matches!(result, Err(nxm_config::ConfigError::Validation { ref field }) if field == "logging.level"),
        "should be Validation error on logging.level, got: {:?}",
        result
    );
    let err_msg = match result.as_ref().err() {
        Some(e) => e.to_string(),
        None => String::new(),
    };
    assert!(
        !err_msg.contains(sentinel),
        "error message should not contain sentinel value: {err_msg}"
    );

    // Case 3: File too large with sentinel
    let large_content = format!("{invalid_config_toml}\n{}", "#".repeat(64 * 1024));
    fs::write(&config_file, &large_content)?;

    let result = load_or_create(&home);
    let err_msg = match result.as_ref().err() {
        Some(e) => e.to_string(),
        None => String::new(),
    };
    assert!(
        !err_msg.contains(sentinel),
        "error message should not contain sentinel value: {err_msg}"
    );
    Ok(())
}

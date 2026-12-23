//! Tests for the `nxm_sec` development flag.

use nxm_config::{Config, ConfigError, PRODUCT_NAME, load_or_create};
use std::fs;
use tempfile::tempdir;

#[test]
fn missing_nxm_sec_defaults_to_true() -> Result<(), Box<dyn std::error::Error>> {
    // File without nxm_sec -> security_enabled() == true
    let source = "[server]\nname = \"nxm-mcpservers-std\"\n\n[workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\n\n[http]\nbind = \"127.0.0.1:8080\"\n\n[logging]\nlevel = \"info\"\n";
    let config = source.parse::<Config>()?;
    assert!(config.nxm_sec);
    assert!(config.security_enabled());
    Ok(())
}

#[test]
fn nxm_sec_false_in_file_parsed_correctly() -> Result<(), Box<dyn std::error::Error>> {
    // nxm_sec = false at top level -> false
    let source = "nxm_sec = false\n\n[server]\nname = \"nxm-mcpservers-std\"\n\n[workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\n\n[http]\nbind = \"127.0.0.1:8080\"\n\n[logging]\nlevel = \"info\"\n";
    let config = source.parse::<Config>()?;
    assert!(!config.nxm_sec);
    assert!(!config.security_enabled());
    Ok(())
}

#[test]
fn load_or_create_does_not_write_nxm_sec() -> Result<(), Box<dyn std::error::Error>> {
    // File created by load_or_create does not contain nxm_sec
    let tmp = tempdir()?;
    let home = tmp.path().to_path_buf();
    let config = load_or_create(&home)?;

    // Default config has nxm_sec = true
    assert!(config.nxm_sec);
    assert!(config.security_enabled());

    // Check the file doesn't contain nxm_sec
    let config_file = home
        .join(".nxm")
        .join("config")
        .join(format!("{PRODUCT_NAME}.toml"));
    let contents = fs::read_to_string(&config_file)?;
    assert!(!contents.contains("nxm_sec"));
    Ok(())
}

#[test]
fn auth_enabled_unknown_field_rejected_on_parse() {
    // [auth] enabled = false -> parse error (unknown field)
    let source = "[server]\nname = \"nxm-mcpservers-std\"\n\n[workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\n\n[http]\nbind = \"127.0.0.1:8080\"\n\n[logging]\nlevel = \"info\"\n\n[auth]\nenabled = false\n";
    let result = source.parse::<Config>();
    assert!(
        matches!(result, Err(ConfigError::InvalidToml(_))),
        "auth.enabled should be rejected as unknown field"
    );
}

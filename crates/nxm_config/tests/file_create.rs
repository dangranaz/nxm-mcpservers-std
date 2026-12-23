use nxm_config::{Config, PRODUCT_NAME, load_or_create};
use std::fs;
use tempfile::tempdir;

#[test]
fn creates_dir_and_file_with_defaults() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path().to_path_buf();
    let config_path = home
        .join(".nxm")
        .join("config")
        .join(format!("{PRODUCT_NAME}.toml"));

    // Directory and file should not exist before
    assert!(!config_path.exists());

    let config = load_or_create(&home)?;

    // Directory and file should now exist
    assert!(config_path.exists());
    assert!(config_path.is_file());

    // Config should be the default
    assert_eq!(config, Config::default());
    Ok(())
}

#[test]
fn created_file_contains_defaults() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempdir()?;
    let home = tmp.path().to_path_buf();

    let config = load_or_create(&home)?;
    assert_eq!(config, Config::default());

    // The file must hold the serialized defaults byte for byte: an empty file would
    // also parse as `Config::default()` (missing sections take defaults), so comparing
    // parsed values alone cannot tell a correct file from an empty one.
    let content = fs::read_to_string(
        home.join(".nxm")
            .join("config")
            .join(format!("{PRODUCT_NAME}.toml")),
    )?;
    assert_eq!(content, toml::to_string(&Config::default())?);
    Ok(())
}

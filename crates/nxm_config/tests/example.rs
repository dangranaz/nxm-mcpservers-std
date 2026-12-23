use std::{error::Error, fs, path::Path};

use nxm_config::Config;

#[test]
fn example_file_equals_defaults() -> Result<(), Box<dyn Error>> {
    let path = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/config/config.example.toml");
    let source = fs::read_to_string(path)?;

    let parsed = source.parse::<Config>()?;

    assert_eq!(parsed, Config::default());
    Ok(())
}

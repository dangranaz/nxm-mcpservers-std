use std::error::Error;

use nxm_config::Config;

#[test]
fn default_roundtrips_through_toml() -> Result<(), Box<dyn Error>> {
    let config = Config::default();

    let serialized = toml::to_string(&config)?;
    let parsed = serialized.parse::<Config>()?;

    assert_eq!(parsed, config);
    Ok(())
}

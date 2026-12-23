use std::str::FromStr;

use crate::{Config, ConfigError};

impl FromStr for Config {
    type Err = ConfigError;

    fn from_str(source: &str) -> Result<Self, Self::Err> {
        tracing::debug!(target: "nxm_config::parse", "parsing TOML configuration");
        let config = toml::from_str(source).map_err(ConfigError::InvalidToml)?;
        tracing::debug!(target: "nxm_config::parse", "parsed TOML configuration");
        Ok(config)
    }
}

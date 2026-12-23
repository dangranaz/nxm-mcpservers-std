use nxm_config::{Config, ConfigError};

#[test]
fn errors_name_field_not_value() {
    // logging.level = "verbose" -> error message names the field, not the value
    let mut config = Config::default();
    config.logging.level = "verbose".to_owned();
    let result = config.validate();
    assert!(matches!(&result, Err(ConfigError::Validation { field }) if field == "logging.level"));
    let msg = result.as_ref().err().map(ToString::to_string);
    assert!(msg.as_ref().is_some_and(|m| m.contains("logging.level")));
    assert!(msg.as_ref().is_some_and(|m| !m.contains("verbose")));

    // http.bind = "not-an-address" -> error message names the field, not the value
    let mut config = Config::default();
    config.http.bind = "not-an-address".to_owned();
    let result = config.validate();
    assert!(matches!(&result, Err(ConfigError::Validation { field }) if field == "http.bind"));
    let msg = result.as_ref().err().map(ToString::to_string);
    assert!(msg.as_ref().is_some_and(|m| m.contains("http.bind")));
    assert!(msg.as_ref().is_some_and(|m| !m.contains("not-an-address")));

    // server.name = "" -> error message names the field
    let mut config = Config::default();
    config.server.name = "".to_owned();
    let result = config.validate();
    assert!(matches!(&result, Err(ConfigError::Validation { field }) if field == "server.name"));

    // workspace.dir = "" -> error message names the field
    let mut config = Config::default();
    config.workspace.dir = "".to_owned();
    let result = config.validate();
    assert!(matches!(&result, Err(ConfigError::Validation { field }) if field == "workspace.dir"));
}

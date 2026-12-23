use nxm_config::{Config, ConfigError};

#[test]
fn validate_logging_level_valid() {
    let mut config = Config::default();
    config.logging.level = "debug".to_owned();
    assert!(config.validate().is_ok());
}

#[test]
fn validate_logging_level_invalid() {
    let mut config = Config::default();
    config.logging.level = "verbose".to_owned();
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "logging.level"),
        "error should name logging.level"
    );
    assert!(
        !matches!(
            &result,
            Err(ConfigError::Validation { field }) if field.contains("verbose")
        ),
        "error should not contain the received value"
    );
}

#[test]
fn validate_http_bind_valid() {
    let mut config = Config::default();
    config.http.bind = "127.0.0.1:8080".to_owned();
    assert!(config.validate().is_ok());
}

#[test]
fn validate_http_bind_invalid() {
    let mut config = Config::default();
    config.http.bind = "not-an-address".to_owned();
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "http.bind"),
        "error should name http.bind"
    );
    assert!(
        !matches!(
            &result,
            Err(ConfigError::Validation { field }) if field.contains("not-an-address")
        ),
        "error should not contain the received value"
    );
}

#[test]
fn validate_server_name_valid() {
    let mut config = Config::default();
    config.server.name = "nxm-mcpservers-std".to_owned();
    assert!(config.validate().is_ok());
}

#[test]
fn validate_server_name_invalid() {
    let mut config = Config::default();
    config.server.name = "".to_owned();
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "server.name"),
        "error should name server.name"
    );
}

#[test]
fn validate_workspace_dir_valid() {
    let mut config = Config::default();
    config.workspace.dir = "~/.nxm/ignore/nxm-mcpservers-std".to_owned();
    assert!(config.validate().is_ok());
}

#[test]
fn validate_workspace_dir_invalid_empty() {
    let mut config = Config::default();
    config.workspace.dir = "".to_owned();
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "workspace.dir"),
        "error should name workspace.dir"
    );
}

#[test]
fn validate_workspace_dir_invalid_dotdot() {
    let mut config = Config::default();
    config.workspace.dir = "~/.nxm/ignore/../etc".to_owned();
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "workspace.dir"),
        "error should name workspace.dir"
    );
}

#[test]
fn validate_nxm_sec_dev_loopback_ok() {
    // nxm_sec = false + loopback bind -> accepted in debug build
    let config = Config {
        nxm_sec: false,
        http: nxm_config::HttpConfig {
            bind: "127.0.0.1:8080".to_owned(),
        },
        ..Default::default()
    };
    assert!(config.validate().is_ok());
}

#[test]
fn validate_nxm_sec_dev_non_loopback_rejected() {
    // nxm_sec = false + non-loopback bind -> rejected on nxm_sec
    let config = Config {
        nxm_sec: false,
        http: nxm_config::HttpConfig {
            bind: "0.0.0.0:8080".to_owned(),
        },
        ..Default::default()
    };
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "nxm_sec"),
        "error should name nxm_sec"
    );
}

#[test]
fn validate_nxm_sec_true_non_loopback_rejected() {
    // nxm_sec = true + non-loopback bind -> rejected on http.bind (OAuth not configured)
    let config = Config {
        nxm_sec: true,
        http: nxm_config::HttpConfig {
            bind: "0.0.0.0:8080".to_owned(),
        },
        ..Default::default()
    };
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "http.bind"),
        "error should name http.bind"
    );
}

#[test]
fn default_config_has_nxm_sec_true() {
    let config = Config::default();
    assert!(config.nxm_sec);
    assert!(config.security_enabled());
}

#[test]
fn nxm_sec_false_not_serialized_when_true() -> Result<(), Box<dyn std::error::Error>> {
    // When nxm_sec = true (default), it should not be serialized
    let config = Config::default();
    let toml = toml::to_string(&config)?;
    assert!(!toml.contains("nxm_sec"));
    Ok(())
}

#[test]
fn nxm_sec_false_serialized_when_false() -> Result<(), Box<dyn std::error::Error>> {
    // When nxm_sec = false, it should be serialized
    let config = Config {
        nxm_sec: false,
        ..Default::default()
    };
    let toml = toml::to_string(&config)?;
    assert!(toml.contains("nxm_sec = false"));
    Ok(())
}

#[test]
fn auth_enabled_unknown_field_rejected() {
    // [auth] enabled = false is now an unknown field
    let source = "[server]\nname = \"nxm-mcpservers-std\"\n\n[workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\n\n[http]\nbind = \"127.0.0.1:8080\"\n\n[logging]\nlevel = \"info\"\n\n[auth]\nenabled = false\n";
    let result = source.parse::<Config>();
    assert!(
        matches!(result, Err(ConfigError::InvalidToml(_))),
        "auth.enabled should be rejected as unknown field"
    );
}

#[test]
fn validate_nxm_sec_true_non_loopback_bind_with_auth_ok() {
    // nxm_sec = true + non-loopback bind + OAuth configured -> accepted
    let config = Config {
        nxm_sec: true,
        http: nxm_config::HttpConfig {
            bind: "0.0.0.0:8080".to_owned(),
        },
        auth: nxm_config::AuthConfig {
            issuer: Some("https://as.example.com".to_owned()),
            audience: Some("https://api.example.com".to_owned()),
            jwks_url: Some("https://as.example.com/jwks".to_owned()),
            ..Default::default()
        },
        ..Default::default()
    };
    assert!(
        config.validate().is_ok(),
        "validate() should be ok with nxm_sec=true, non-loopback bind, and auth configured"
    );
}

//! Tests for `[auth]` serialization.

use nxm_config::Config;
#[test]
fn auth_serialize_empty_omits_section() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config::default();
    let toml = toml::to_string(&config)?;
    assert!(!toml.contains("[auth]"));
    Ok(())
}

#[test]
fn auth_serialize_configured_includes_all() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config {
        auth: nxm_config::AuthConfig {
            issuer: Some("https://as.example.com".to_owned()),
            audience: Some("https://api.example.com".to_owned()),
            jwks_url: Some("https://as.example.com/jwks".to_owned()),
            required_scopes: vec!["mcp:tools".to_owned()],
        },
        ..Default::default()
    };
    let toml = toml::to_string(&config)?;
    assert!(toml.contains("issuer = \"https://as.example.com\""));
    assert!(toml.contains("audience = \"https://api.example.com\""));
    assert!(toml.contains("jwks_url = \"https://as.example.com/jwks\""));
    assert!(toml.contains("required_scopes = [\"mcp:tools\"]"));
    Ok(())
}

#[test]
fn auth_serialize_partial_omits_none() -> Result<(), Box<dyn std::error::Error>> {
    let config = Config {
        auth: nxm_config::AuthConfig {
            issuer: Some("https://as.example.com".to_owned()),
            audience: None,
            jwks_url: Some("https://as.example.com/jwks".to_owned()),
            required_scopes: vec![],
        },
        ..Default::default()
    };
    let toml = toml::to_string(&config)?;
    assert!(toml.contains("issuer = \"https://as.example.com\""));
    assert!(toml.contains("jwks_url = \"https://as.example.com/jwks\""));
    assert!(!toml.contains("audience"));
    assert!(!toml.contains("required_scopes"));
    Ok(())
}

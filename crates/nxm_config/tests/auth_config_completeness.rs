//! Tests for `[auth]` completeness validation (R3).

use nxm_config::{Config, ConfigError};

const BASE: &str = "[server]\nname = \"nxm-mcpservers-std\"\n\n[workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\n\n[http]\nbind = \"127.0.0.1:8080\"\n\n[logging]\nlevel = \"info\"\n";

#[test]
fn auth_completeness_only_issuer() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!("{BASE}\n\n[auth]\nissuer = \"https://as.example.com\"");
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.audience"),
        "should reject missing audience, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_completeness_issuer_audience() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://as.example.com\"\naudience = \"https://api.example.com\""
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.jwks_url"),
        "should reject missing jwks_url, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_completeness_only_jwks_url() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!("{BASE}\n\n[auth]\njwks_url = \"https://as.example.com/jwks\"");
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.issuer"),
        "should reject missing issuer, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_partial_sections_are_not_configured() {
    let some = |s: &str| Some(s.to_owned());
    let partial = [
        nxm_config::AuthConfig {
            issuer: some("https://as.example.com"),
            ..Default::default()
        },
        nxm_config::AuthConfig {
            issuer: some("https://as.example.com"),
            audience: some("https://api.example.com"),
            ..Default::default()
        },
        nxm_config::AuthConfig {
            audience: some("https://api.example.com"),
            jwks_url: some("https://as.example.com/jwks"),
            ..Default::default()
        },
    ];
    for auth in &partial {
        assert!(
            !auth.is_configured(),
            "partial [auth] reported as configured: {auth:?}"
        );
    }
    let full = nxm_config::AuthConfig {
        issuer: some("https://as.example.com"),
        audience: some("https://api.example.com"),
        jwks_url: some("https://as.example.com/jwks"),
        ..Default::default()
    };
    assert!(full.is_configured());
}

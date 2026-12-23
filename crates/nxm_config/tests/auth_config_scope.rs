//! Tests for `[auth]` scope validation (R4).

use nxm_config::{Config, ConfigError, MAX_REQUIRED_SCOPES};

const BASE: &str = "[server]\nname = \"nxm-mcpservers-std\"\n\n[workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\n\n[http]\nbind = \"127.0.0.1:8080\"\n\n[logging]\nlevel = \"info\"\n";

#[test]
fn auth_scope_too_many() -> Result<(), Box<dyn std::error::Error>> {
    let scopes: Vec<String> = (0..=MAX_REQUIRED_SCOPES)
        .map(|i| format!("scope{}", i))
        .collect();
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://as.example.com\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\"\nrequired_scopes = {:#?}",
        scopes
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.required_scopes"),
        "should reject >32 scopes, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_scope_empty() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://as.example.com\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\"\nrequired_scopes = [\"mcp:tools\", \"\", \"mcp.read\"]"
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.required_scopes"),
        "should reject empty scope, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_scope_invalid_chars() {
    for bad in ["mcp tools", "mcp\"tools", "mcp\\tools", "mcp:tools\t"] {
        let config = Config {
            auth: nxm_config::AuthConfig {
                issuer: Some("https://as.example.com".to_owned()),
                audience: Some("https://api.example.com".to_owned()),
                jwks_url: Some("https://as.example.com/jwks".to_owned()),
                required_scopes: vec![bad.to_owned()],
            },
            ..Default::default()
        };
        let result = config.validate();
        assert!(
            matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.required_scopes"),
            "should reject invalid chars in '{}', got: {:?}",
            bad,
            result
        );
    }
}

#[test]
fn auth_scope_duplicate() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://as.example.com\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\"\nrequired_scopes = [\"mcp:tools\", \"mcp:tools\"]"
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.required_scopes"),
        "should reject duplicate scope, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_scope_valid() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://as.example.com\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\"\nrequired_scopes = [\"mcp:tools\", \"mcp.read\"]"
    );
    let config = source.parse::<Config>()?;
    assert!(config.validate().is_ok());
    Ok(())
}

#[test]
fn auth_scope_without_configured_auth_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!("{BASE}\n\n[auth]\nrequired_scopes = [\"mcp:tools\"]");
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.required_scopes"),
        "should reject scopes without configured auth, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_max_required_scopes_constant() {
    assert_eq!(MAX_REQUIRED_SCOPES, 32);
}

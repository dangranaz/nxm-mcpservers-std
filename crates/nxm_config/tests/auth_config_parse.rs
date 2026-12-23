//! Tests for `[auth]` parsing (R1).

use nxm_config::{Config, ConfigError};

const BASE: &str = "[server]\nname = \"nxm-mcpservers-std\"\n\n[workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\n\n[http]\nbind = \"127.0.0.1:8080\"\n\n[logging]\nlevel = \"info\"\n";

#[test]
fn auth_empty_is_not_configured() -> Result<(), Box<dyn std::error::Error>> {
    let source = BASE;
    let config = source.parse::<Config>()?;
    assert!(!config.auth.is_configured());
    assert_eq!(config.auth.issuer, None);
    assert_eq!(config.auth.audience, None);
    assert_eq!(config.auth.jwks_url, None);
    assert!(config.auth.required_scopes.is_empty());
    Ok(())
}

#[test]
fn auth_unknown_field_rejected_on_parse() {
    let source = format!("{BASE}\n\n[auth]\nunexpected = true");
    let result = source.parse::<Config>();
    assert!(
        matches!(result, Err(ConfigError::InvalidToml(_))),
        "unknown field in [auth] should be rejected, got: {:?}",
        result
    );
}

#[test]
fn auth_fields_preserve_written_form() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://AS.Example.com\"\naudience = \"https://api.example.com\"\njwks_url = \"https://AS.Example.com/.well-known/jwks.json\"\nrequired_scopes = [\"mcp:tools\", \"mcp.read\"]"
    );
    let config = source.parse::<Config>()?;
    assert_eq!(
        config.auth.issuer,
        Some("https://AS.Example.com".to_owned())
    );
    assert_eq!(
        config.auth.audience,
        Some("https://api.example.com".to_owned())
    );
    assert_eq!(
        config.auth.jwks_url,
        Some("https://AS.Example.com/.well-known/jwks.json".to_owned())
    );
    assert_eq!(
        config.auth.required_scopes,
        vec!["mcp:tools".to_owned(), "mcp.read".to_owned()]
    );
    assert!(config.auth.is_configured());
    Ok(())
}

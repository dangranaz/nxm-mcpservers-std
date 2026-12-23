//! Tests for `[auth]` URL validation (R2).

use nxm_config::{Config, ConfigError};

const BASE: &str = "[server]\nname = \"nxm-mcpservers-std\"\n\n[workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\n\n[http]\nbind = \"127.0.0.1:8080\"\n\n[logging]\nlevel = \"info\"\n";

#[test]
fn auth_url_valid_https() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://as.example.com\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\""
    );
    let config = source.parse::<Config>()?;
    assert!(config.validate().is_ok());
    Ok(())
}

#[test]
fn auth_url_valid_http_loopback_ipv4() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"http://127.0.0.1:9000\"\naudience = \"http://127.0.0.1:9000\"\njwks_url = \"http://127.0.0.1:9000/jwks\""
    );
    let config = source.parse::<Config>()?;
    assert!(config.validate().is_ok());
    Ok(())
}

#[test]
fn auth_url_valid_http_loopback_ipv4_alt() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"http://127.0.0.2:9000\"\naudience = \"http://127.0.0.2:9000\"\njwks_url = \"http://127.0.0.2:9000/jwks\""
    );
    let config = source.parse::<Config>()?;
    assert!(config.validate().is_ok());
    Ok(())
}

#[test]
fn auth_url_valid_http_loopback_ipv6() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"http://[::1]:9000\"\naudience = \"http://[::1]:9000\"\njwks_url = \"http://[::1]:9000/jwks\""
    );
    let config = source.parse::<Config>()?;
    assert!(config.validate().is_ok());
    Ok(())
}

#[test]
fn auth_url_valid_http_loopback_localhost() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"http://localhost:9000\"\naudience = \"http://localhost:9000\"\njwks_url = \"http://localhost:9000/jwks\""
    );
    let config = source.parse::<Config>()?;
    assert!(config.validate().is_ok());
    Ok(())
}

#[test]
fn auth_url_rejected_http_non_loopback() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"http://as.example.com\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\""
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.issuer"),
        "should reject http non-loopback on auth.issuer, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_url_rejected_http_localhost_with_dot() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"http://localhost.:9\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\""
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.issuer"),
        "should reject http localhost. on auth.issuer, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_url_rejected_ftp() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"ftp://as.example.com\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\""
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.issuer"),
        "should reject ftp on auth.issuer, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_url_rejected_userinfo() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://user:pw@as.example.com\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\""
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.issuer"),
        "should reject userinfo on auth.issuer, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_url_rejected_fragment() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://as.example.com#frag\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\""
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.issuer"),
        "should reject fragment on auth.issuer, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_url_rejected_relative() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"as.example.com\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\""
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.issuer"),
        "relative URL should fail validation on auth.issuer, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_url_rejected_empty_host() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\""
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.issuer"),
        "should reject empty host on auth.issuer, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_url_rejected_query_on_issuer() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://as.example.com?q=1\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\""
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.issuer"),
        "should reject query on auth.issuer, got: {:?}",
        result
    );
    Ok(())
}

#[test]
fn auth_url_query_allowed_on_audience_and_jwks() -> Result<(), Box<dyn std::error::Error>> {
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://as.example.com\"\naudience = \"https://api.example.com?q=1\"\njwks_url = \"https://as.example.com/jwks?q=2\""
    );
    let config = source.parse::<Config>()?;
    assert!(config.validate().is_ok());
    Ok(())
}

#[test]
fn auth_url_rejected_password_without_username() -> Result<(), Box<dyn std::error::Error>> {
    // `https://:pw@host` has an empty username: only the password check rejects it.
    let source = format!(
        "{BASE}\n\n[auth]\nissuer = \"https://:pw@as.example.com\"\naudience = \"https://api.example.com\"\njwks_url = \"https://as.example.com/jwks\""
    );
    let config = source.parse::<Config>()?;
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "auth.issuer"),
        "should reject a password without username on auth.issuer, got: {:?}",
        result
    );
    Ok(())
}

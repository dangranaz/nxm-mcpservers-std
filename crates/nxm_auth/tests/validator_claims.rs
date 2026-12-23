//! Tests for claims validation (R3).

mod common;
use common::*;
use nxm_auth::{AuthError, InvalidReason};

#[test]
fn wrong_issuer_is_issuer() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims["iss"] = serde_json::json!("https://other.example.com");
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::Issuer)) => {}
        other => unreachable!("wrong issuer must be Issuer, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn issuer_with_trailing_slash_is_issuer() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims["iss"] = serde_json::json!("https://as.example.com/");
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::Issuer)) => {}
        other => unreachable!(
            "issuer with trailing slash must be Issuer, got: {:?}",
            other
        ),
    }
    Ok(())
}

#[test]
fn wrong_audience_is_audience() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims["aud"] = serde_json::json!("https://other.example.com/mcp");
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::Audience)) => {}
        other => unreachable!("wrong audience must be Audience, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn audience_array_containing_ours_is_valid() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims["aud"] = serde_json::json!(["https://other.example.com", "https://mcp.example.com/mcp"]);
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    assert!(validator.validate(&token).is_ok());
    Ok(())
}

#[test]
fn expired_by_61_seconds_is_expired() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    claims["exp"] = serde_json::json!(now - 61); // expired 61 seconds ago, leeway is 60
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::Expired)) => {}
        other => unreachable!("expired by 61s must be Expired, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn expired_by_30_seconds_is_valid() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    claims["exp"] = serde_json::json!(now - 30); // expired 30 seconds ago, within leeway of 60
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    assert!(validator.validate(&token).is_ok());
    Ok(())
}

#[test]
fn nbf_in_future_is_not_yet_valid() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    claims["nbf"] = serde_json::json!(now + 120); // nbf 120 seconds in future
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::NotYetValid)) => {}
        other => unreachable!("nbf in future must be NotYetValid, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn missing_exp_is_missing_claim() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims.as_object_mut().ok_or("missing exp")?.remove("exp");
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::MissingClaim)) => {}
        other => unreachable!("missing exp must be MissingClaim, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn missing_issuer_is_missing_claim() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims
        .as_object_mut()
        .ok_or("missing issuer")?
        .remove("iss");
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::MissingClaim)) => {}
        other => unreachable!("missing issuer must be MissingClaim, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn missing_audience_is_missing_claim() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims
        .as_object_mut()
        .ok_or("missing audience")?
        .remove("aud");
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::MissingClaim)) => {}
        other => unreachable!("missing audience must be MissingClaim, got: {:?}", other),
    }
    Ok(())
}

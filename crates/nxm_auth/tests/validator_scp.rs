//! Tests for reading scopes from the `scope` and `scp` claims (R1, R2, R3).

mod common;
use common::*;
use nxm_auth::{AuthError, TokenValidator, ValidatorSettings};
use serde_json::json;

// R1: `scope` esiste → si usa solo lei, `scp` ignorato.
#[test]
fn r1_scope_string_wins_over_scp() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims["scope"] = json!("mcp:tools other");
    claims["scp"] = json!(["other"]);
    let token = sign_rs(&claims)?;
    let validator = validator_with(&jwks()?)?;
    let at = validator.validate(&token)?;
    assert_eq!(
        at.scopes,
        vec!["mcp:tools".to_string(), "other".to_string()]
    );
    Ok(())
}

#[test]
fn r1_scope_other_scp_mcp_tools_is_insufficient() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims["scope"] = json!("other");
    claims["scp"] = json!(["mcp:tools"]);
    let token = sign_rs(&claims)?;
    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InsufficientScope) => {}
        other => unreachable!(
            "scope 'other' + scp ['mcp:tools'] must be InsufficientScope, got: {:?}",
            other
        ),
    }
    Ok(())
}

#[test]
fn r1_scope_non_string_scp_ignored() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims["scope"] = json!(42);
    claims["scp"] = json!(["mcp:tools"]);
    let token = sign_rs(&claims)?;
    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InsufficientScope) => {}
        other => unreachable!(
            "scope 42 + scp ['mcp:tools'] must be InsufficientScope, got: {:?}",
            other
        ),
    }
    Ok(())
}

// R2: senza `scope`, si legge da `scp` (array e stringa).
#[test]
fn r2_no_scope_scp_array() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims.as_object_mut().ok_or("no scope")?.remove("scope");
    claims["scp"] = json!(["other", "mcp:tools"]);
    let token = sign_rs(&claims)?;
    let validator = validator_with(&jwks()?)?;
    let at = validator.validate(&token)?;
    assert_eq!(
        at.scopes,
        vec!["other".to_string(), "mcp:tools".to_string()]
    );
    Ok(())
}

#[test]
fn r2_no_scope_scp_string() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims.as_object_mut().ok_or("no scope")?.remove("scope");
    claims["scp"] = json!("other mcp:tools");
    let token = sign_rs(&claims)?;
    let validator = validator_with(&jwks()?)?;
    let at = validator.validate(&token)?;
    assert_eq!(
        at.scopes,
        vec!["other".to_string(), "mcp:tools".to_string()]
    );
    Ok(())
}

// R3: senza `scope`, `scp` invalido → InsufficientScope.
#[test]
fn r3_scp_array_with_non_string() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims.as_object_mut().ok_or("no scope")?.remove("scope");
    claims["scp"] = json!(["mcp:tools", 1]);
    let token = sign_rs(&claims)?;
    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InsufficientScope) => {}
        other => unreachable!(
            "scp ['mcp:tools', 1] must be InsufficientScope, got: {:?}",
            other
        ),
    }
    Ok(())
}

#[test]
fn r3_scp_object() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims.as_object_mut().ok_or("no scope")?.remove("scope");
    claims["scp"] = json!({"a": "mcp:tools"});
    let token = sign_rs(&claims)?;
    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InsufficientScope) => {}
        other => unreachable!("scp object must be InsufficientScope, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn r3_scp_number() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims.as_object_mut().ok_or("no scope")?.remove("scope");
    claims["scp"] = json!(7);
    let token = sign_rs(&claims)?;
    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InsufficientScope) => {}
        other => unreachable!("scp 7 must be InsufficientScope, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn r3_scp_empty_array() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims.as_object_mut().ok_or("no scope")?.remove("scope");
    claims["scp"] = json!([]);
    let token = sign_rs(&claims)?;
    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InsufficientScope) => {}
        other => unreachable!("scp [] must be InsufficientScope, got: {:?}", other),
    }
    Ok(())
}

// R3: con `required_scopes` vuoto, `scp` invalido è valido con `scopes` vuoto.
#[test]
fn r3_empty_required_scopes_accepts_invalid_scp() -> Result<(), Box<dyn std::error::Error>> {
    for scp in [
        json!(["mcp:tools", 1]),
        json!({"a": "mcp:tools"}),
        json!(7),
        json!([]),
    ] {
        let mut claims = claims_valid()?;
        claims.as_object_mut().ok_or("no scope")?.remove("scope");
        claims["scp"] = scp.clone();
        let token = sign_rs(&claims)?;
        let settings = ValidatorSettings {
            issuer: TEST_ISSUER.to_string(),
            audience: TEST_AUDIENCE.to_string(),
            required_scopes: vec![],
        };
        let validator = TokenValidator::new(settings, &jwks()?)?;
        let at = validator.validate(&token)?;
        assert!(
            at.scopes.is_empty(),
            "invalid scp {scp} with empty required_scopes must yield empty scopes"
        );
    }
    Ok(())
}

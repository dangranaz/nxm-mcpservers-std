//! Tests for scopes validation (R4).

mod common;
use common::*;
use nxm_auth::{AuthError, InvalidReason};

#[test]
fn scope_containing_required_is_valid() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims["scope"] = serde_json::json!("other mcp:tools");
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    assert!(validator.validate(&token).is_ok());
    Ok(())
}

#[test]
fn scope_missing_required_is_insufficient_scope() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims["scope"] = serde_json::json!("mcp:toolsX");
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InsufficientScope) => {}
        other => unreachable!(
            "missing required scope must be InsufficientScope, got: {:?}",
            other
        ),
    }
    Ok(())
}

#[test]
fn no_scope_claim_is_insufficient_scope() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    claims.as_object_mut().ok_or("no scope")?.remove("scope");
    let token = sign_rs(&claims)?;

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InsufficientScope) => {}
        other => unreachable!("no scope claim must be InsufficientScope, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn token_too_large_is_too_large() -> Result<(), Box<dyn std::error::Error>> {
    let mut claims = claims_valid()?;
    let padding = "a".repeat(9000);
    claims["padding"] = serde_json::json!(padding);
    let token = sign_rs(&claims)?;

    assert!(
        token.len() > nxm_auth::MAX_TOKEN_BYTES,
        "token must exceed MAX_TOKEN_BYTES"
    );

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::TooLarge)) => {}
        other => unreachable!("oversized token must be TooLarge, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn error_display_has_no_token_data() -> Result<(), Box<dyn std::error::Error>> {
    let reasons = [
        InvalidReason::TooLarge,
        InvalidReason::Malformed,
        InvalidReason::UnknownKey,
        InvalidReason::Algorithm,
        InvalidReason::Signature,
        InvalidReason::Issuer,
        InvalidReason::Audience,
        InvalidReason::Expired,
        InvalidReason::NotYetValid,
        InvalidReason::MissingClaim,
    ];
    for reason in reasons {
        let text = format!("{reason}");
        assert!(
            !text.contains("eyJ"),
            "Display must not contain token-like data: {text}"
        );
        assert!(
            !text.contains("sub"),
            "Display must not contain subject: {text}"
        );
    }
    Ok(())
}

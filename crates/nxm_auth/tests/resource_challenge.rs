use nxm_auth::{AuthError, InvalidReason};
use nxm_auth::{AuthFailure, ResourceServer};

#[test]
fn test_challenge_missing_token_with_scopes() -> Result<(), Box<dyn std::error::Error>> {
    let server = ResourceServer::new(
        "https://mcp.example.com/mcp",
        "https://as.example.com",
        &["mcp:tools".to_string(), "mcp:read".to_string()],
    )?;

    let challenge = server.challenge(AuthFailure::MissingToken);
    assert_eq!(challenge.status, 401);
    assert_eq!(
        challenge.www_authenticate,
        r#"Bearer resource_metadata="https://mcp.example.com/.well-known/oauth-protected-resource/mcp", scope="mcp:tools mcp:read""#
    );
    Ok(())
}

#[test]
fn test_challenge_missing_token_without_scopes() -> Result<(), Box<dyn std::error::Error>> {
    let server = ResourceServer::new("https://mcp.example.com/mcp", "https://as.example.com", &[])?;

    let challenge = server.challenge(AuthFailure::MissingToken);
    assert_eq!(challenge.status, 401);
    assert_eq!(
        challenge.www_authenticate,
        r#"Bearer resource_metadata="https://mcp.example.com/.well-known/oauth-protected-resource/mcp""#
    );
    Ok(())
}

#[test]
fn test_challenge_malformed_request() -> Result<(), Box<dyn std::error::Error>> {
    let server = ResourceServer::new(
        "https://mcp.example.com/mcp",
        "https://as.example.com",
        &["mcp:tools".to_string()],
    )?;

    let challenge = server.challenge(AuthFailure::MalformedRequest);
    assert_eq!(challenge.status, 400);
    assert_eq!(
        challenge.www_authenticate,
        r#"Bearer error="invalid_request", resource_metadata="https://mcp.example.com/.well-known/oauth-protected-resource/mcp""#
    );
    Ok(())
}

#[test]
fn test_challenge_invalid_token() -> Result<(), Box<dyn std::error::Error>> {
    let server = ResourceServer::new(
        "https://mcp.example.com/mcp",
        "https://as.example.com",
        &["mcp:tools".to_string()],
    )?;

    let challenge = server.challenge(AuthFailure::InvalidToken);
    assert_eq!(challenge.status, 401);
    assert_eq!(
        challenge.www_authenticate,
        r#"Bearer error="invalid_token", resource_metadata="https://mcp.example.com/.well-known/oauth-protected-resource/mcp""#
    );
    Ok(())
}

#[test]
fn test_challenge_insufficient_scope() -> Result<(), Box<dyn std::error::Error>> {
    let server = ResourceServer::new(
        "https://mcp.example.com/mcp",
        "https://as.example.com",
        &["mcp:tools".to_string(), "mcp:read".to_string()],
    )?;

    let challenge = server.challenge(AuthFailure::InsufficientScope);
    assert_eq!(challenge.status, 403);
    assert_eq!(
        challenge.www_authenticate,
        r#"Bearer error="insufficient_scope", scope="mcp:tools mcp:read", resource_metadata="https://mcp.example.com/.well-known/oauth-protected-resource/mcp""#
    );
    Ok(())
}

#[test]
fn test_challenge_scope_escaping() -> Result<(), Box<dyn std::error::Error>> {
    let server = ResourceServer::new(
        "https://mcp.example.com/mcp",
        "https://as.example.com",
        &["a\"b\\c".to_string()],
    )?;

    let challenge = server.challenge(AuthFailure::InsufficientScope);
    assert_eq!(challenge.status, 403);
    // scope="a\"b\\c" - backslash and quote must be escaped
    assert_eq!(
        challenge.www_authenticate,
        r#"Bearer error="insufficient_scope", scope="a\"b\\c", resource_metadata="https://mcp.example.com/.well-known/oauth-protected-resource/mcp""#
    );
    Ok(())
}

#[test]
fn test_from_autherror_invalid_reason_to_invalid_token() {
    let errors = [
        AuthError::InvalidToken(InvalidReason::TooLarge),
        AuthError::InvalidToken(InvalidReason::Malformed),
        AuthError::InvalidToken(InvalidReason::UnknownKey),
        AuthError::InvalidToken(InvalidReason::Algorithm),
        AuthError::InvalidToken(InvalidReason::Signature),
        AuthError::InvalidToken(InvalidReason::Issuer),
        AuthError::InvalidToken(InvalidReason::Audience),
        AuthError::InvalidToken(InvalidReason::Expired),
        AuthError::InvalidToken(InvalidReason::NotYetValid),
        AuthError::InvalidToken(InvalidReason::MissingClaim),
        AuthError::NoUsableKey,
    ];

    for err in errors {
        let failure: AuthFailure = (&err).into();
        assert_eq!(
            failure,
            AuthFailure::InvalidToken,
            "expected InvalidToken for {:?}",
            err
        );
    }
}

#[test]
fn test_from_autherror_insufficient_scope() {
    let err = AuthError::InsufficientScope;
    let failure: AuthFailure = (&err).into();
    assert_eq!(failure, AuthFailure::InsufficientScope);
}

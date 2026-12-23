//! Edge cases found by the verification of task 20: a username-only resource
//! URL, scopes that cannot be put in a header, and a 403 without scopes.

use nxm_auth::{AuthFailure, ResourceError, ResourceServer};

const RESOURCE: &str = "https://mcp.example.com/mcp";
const ISSUER: &str = "https://as.example.com";
const METADATA: &str = "https://mcp.example.com/.well-known/oauth-protected-resource/mcp";

#[test]
fn username_without_password_is_rejected() {
    // Every other URL with credentials also has a password: only the username
    // check can reject this one.
    let result = ResourceServer::new("https://user@host.example.com/mcp", ISSUER, &[]);
    assert_eq!(result.err(), Some(ResourceError::InvalidResource));
}

#[test]
fn scopes_that_cannot_be_put_in_a_header_are_rejected() {
    for bad in ["", "a b", "a\nb", "a\rb", "a\tb", "a\u{7f}b", "a\u{0}b"] {
        let scopes = vec!["mcp:tools".to_owned(), bad.to_owned()];
        let result = ResourceServer::new(RESOURCE, ISSUER, &scopes);
        assert_eq!(
            result.err(),
            Some(ResourceError::InvalidScope),
            "scope {bad:?} should be rejected"
        );
    }
}

#[test]
fn quote_and_backslash_in_scopes_are_still_accepted_and_escaped()
-> Result<(), Box<dyn std::error::Error>> {
    let scopes = vec![r#"a"b\c"#.to_owned()];
    let server = ResourceServer::new(RESOURCE, ISSUER, &scopes)?;
    let challenge = server.challenge(AuthFailure::MissingToken);
    assert_eq!(
        challenge.www_authenticate,
        format!(r#"Bearer resource_metadata="{METADATA}", scope="a\"b\\c""#)
    );
    Ok(())
}

#[test]
fn insufficient_scope_without_scopes_has_no_scope_parameter()
-> Result<(), Box<dyn std::error::Error>> {
    let server = ResourceServer::new(RESOURCE, ISSUER, &[])?;
    let challenge = server.challenge(AuthFailure::InsufficientScope);
    assert_eq!(challenge.status, 403);
    assert_eq!(
        challenge.www_authenticate,
        format!(r#"Bearer error="insufficient_scope", resource_metadata="{METADATA}""#)
    );
    Ok(())
}

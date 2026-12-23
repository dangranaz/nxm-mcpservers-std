use nxm_auth::{BearerError, bearer_token};

#[test]
fn test_bearer_token_missing() {
    // None
    assert_eq!(bearer_token(None), Err(BearerError::Missing));
    // Empty string
    assert_eq!(bearer_token(Some("")), Err(BearerError::Missing));
    // Basic auth (not Bearer)
    assert_eq!(bearer_token(Some("Basic abc")), Err(BearerError::Missing));
    // Other scheme
    assert_eq!(bearer_token(Some("BearerX abc")), Err(BearerError::Missing));
    // Just "Bearer" without token
    assert_eq!(bearer_token(Some("Bearer")), Err(BearerError::Malformed));
    // "Bearer " with trailing space but no token
    assert_eq!(bearer_token(Some("Bearer ")), Err(BearerError::Malformed));
}

#[test]
fn test_bearer_token_valid() {
    // Standard Bearer token
    assert_eq!(
        bearer_token(Some("Bearer abc.def-_~+/==")),
        Ok("abc.def-_~+/==")
    );
    // lowercase bearer
    assert_eq!(bearer_token(Some("bearer abc")), Ok("abc"));
    // uppercase BEARER
    assert_eq!(bearer_token(Some("BEARER  abc")), Ok("abc"));
    // Token with padding
    assert_eq!(
        bearer_token(Some("Bearer token_with_padding==")),
        Ok("token_with_padding==")
    );
}

#[test]
fn test_bearer_token_malformed() {
    // Bearer with space in token
    assert_eq!(
        bearer_token(Some("Bearer a b")),
        Err(BearerError::Malformed)
    );
    // Bearer with comma in token
    assert_eq!(
        bearer_token(Some("Bearer a,b")),
        Err(BearerError::Malformed)
    );
    // Bearer with equals in middle of token
    assert_eq!(
        bearer_token(Some("Bearer a=b")),
        Err(BearerError::Malformed)
    );
    // Bearer with non-b64token characters (unicode)
    assert_eq!(
        bearer_token(Some("Bearer città")),
        Err(BearerError::Malformed)
    );
    // Bearer with special characters not in b64token
    assert_eq!(
        bearer_token(Some("Bearer a@b")),
        Err(BearerError::Malformed)
    );
}

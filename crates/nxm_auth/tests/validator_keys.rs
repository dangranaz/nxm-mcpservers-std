//! Tests for key selection (R1).

mod common;
use common::*;
use nxm_auth::{AuthError, InvalidReason};
use p256::pkcs8::EncodePrivateKey;
use rsa::pkcs1::EncodeRsaPrivateKey;

#[test]
fn valid_rs256_and_es256_tokens_accepted() -> Result<(), Box<dyn std::error::Error>> {
    let validator = validator_with(&jwks()?)?;

    let rs_token = sign_rs(&claims_valid()?)?;
    match validator.validate(&rs_token) {
        Ok(token) => {
            assert_eq!(token.subject, Some("user123".to_string()));
            assert!(token.scopes.contains(&"mcp:tools".to_string()));
        }
        other => unreachable!("RS256 token must be valid, got: {:?}", other),
    }

    let es_token = sign_es(&claims_valid()?)?;
    match validator.validate(&es_token) {
        Ok(token) => {
            assert_eq!(token.subject, Some("user123".to_string()));
            assert!(token.scopes.contains(&"mcp:tools".to_string()));
        }
        other => unreachable!("ES256 token must be valid, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn key_selection_by_kid() -> Result<(), Box<dyn std::error::Error>> {
    let validator = validator_with(&jwks()?)?;

    let rs_token = sign_rs(&claims_valid()?)?;
    assert!(validator.validate(&rs_token).is_ok());

    let es_token = sign_es(&claims_valid()?)?;
    assert!(validator.validate(&es_token).is_ok());
    Ok(())
}

#[test]
fn no_kid_with_two_usable_keys_unknown_key() -> Result<(), Box<dyn std::error::Error>> {
    let claims = claims_valid()?;
    // Token firmato con la chiave RSA ma senza kid: due chiavi usabili → UnknownKey
    let token = sign_rs(&claims)?;
    let header = jsonwebtoken::decode_header(&token)?;
    let mut header_no_kid = header;
    header_no_kid.kid = None;
    let parts: Vec<&str> = token.split('.').collect();
    let header_b64 = base64url(serde_json::to_string(&header_no_kid)?.as_bytes());
    let token = format!("{header_b64}.{}.{}", parts[1], parts[2]);

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(reason)) => {
            assert!(
                matches!(reason, InvalidReason::UnknownKey),
                "expected UnknownKey, got: {:?}",
                reason
            );
        }
        other => unreachable!(
            "no kid with two usable keys must be UnknownKey, got: {:?}",
            other
        ),
    }
    Ok(())
}

#[test]
fn no_kid_with_one_usable_key_valid() -> Result<(), Box<dyn std::error::Error>> {
    let claims = claims_valid()?;
    let key = ec_key()?;
    let der_bytes = key.to_pkcs8_der()?.as_bytes().to_vec();
    let key = jsonwebtoken::EncodingKey::from_ec_der(&der_bytes);
    let header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::ES256);
    let token = jsonwebtoken::encode(&header, &claims, &key)?;

    let validator = validator_with(&jwks_ec_only()?)?;
    assert!(validator.validate(&token).is_ok());
    Ok(())
}

#[test]
fn unknown_kid_rejected() -> Result<(), Box<dyn std::error::Error>> {
    let claims = claims_valid()?;
    let key = signing_key()?;
    let der_bytes = key.to_pkcs1_der()?.as_bytes().to_vec();
    let key = jsonwebtoken::EncodingKey::from_rsa_der(&der_bytes);
    let mut header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::RS256);
    header.kid = Some("nonexistent".to_string());
    let token = jsonwebtoken::encode(&header, &claims, &key)?;

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(reason)) => {
            assert!(
                matches!(reason, InvalidReason::UnknownKey),
                "expected UnknownKey, got: {:?}",
                reason
            );
        }
        other => unreachable!("unknown kid must be UnknownKey, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn jwks_without_usable_keys_no_usable_key() -> Result<(), Box<dyn std::error::Error>> {
    let settings = nxm_auth::ValidatorSettings {
        issuer: TEST_ISSUER.to_string(),
        audience: TEST_AUDIENCE.to_string(),
        required_scopes: vec![],
    };

    let result = nxm_auth::TokenValidator::new(settings.clone(), &jwks_unusable()?);
    assert!(
        matches!(result, Err(AuthError::NoUsableKey)),
        "oct-only JWKS must be NoUsableKey, got: {:?}",
        result.err()
    );

    let result = nxm_auth::TokenValidator::new(settings.clone(), &jwks_rsa_rs512()?);
    assert!(
        matches!(result, Err(AuthError::NoUsableKey)),
        "RS512 JWKS must be NoUsableKey, got: {:?}",
        result.err()
    );

    let result = nxm_auth::TokenValidator::new(settings, &jwks_rsa_enc()?);
    assert!(
        matches!(result, Err(AuthError::NoUsableKey)),
        "enc-use JWKS must be NoUsableKey, got: {:?}",
        result.err()
    );

    Ok(())
}

//! Tests for algorithms (R2).

mod common;
use base64::Engine;
use common::*;
use nxm_auth::{AuthError, InvalidReason};
use rsa::traits::PublicKeyParts;

#[test]
fn alg_none_is_malformed() -> Result<(), Box<dyn std::error::Error>> {
    // Build a token with alg: none header manually
    let header_b64 = base64url(r#"{"alg":"none","typ":"JWT"}"#.as_bytes());
    let claims = claims_valid()?;
    let payload_json = serde_json::to_string(&claims)?;
    let payload_b64 = base64url(payload_json.as_bytes());
    let sig_b64 = base64url(b"");
    let token = format!("{header_b64}.{payload_b64}.{sig_b64}");

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::Malformed)) => {}
        other => unreachable!("alg: none must be Malformed, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn hs256_with_rsa_modulus_as_secret_is_algorithm() -> Result<(), Box<dyn std::error::Error>> {
    // HS256 token signed with RSA modulus as secret, kid rsa1
    let claims = claims_valid()?;
    let key = signing_key()?;
    let n_bytes = key.n().to_be_bytes_trimmed_vartime();
    let key = jsonwebtoken::EncodingKey::from_secret(&n_bytes)?;
    let mut header = jsonwebtoken::Header::new(jsonwebtoken::Algorithm::HS256);
    header.kid = Some("rsa1".to_string());
    let token = jsonwebtoken::encode(&header, &claims, &key)?;

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::Algorithm)) => {}
        other => unreachable!("HS256 with RSA kid must be Algorithm, got: {:?}", other),
    }
    Ok(())
}

#[test]
fn es256_token_with_rsa_kid_is_algorithm() -> Result<(), Box<dyn std::error::Error>> {
    // ES256 token but kid points to RSA key -> algorithm mismatch
    let es_token = sign_es(&claims_valid()?)?;
    let header = jsonwebtoken::decode_header(&es_token)?;
    let mut modified_header = header.clone();
    modified_header.kid = Some("rsa1".to_string());
    let header_b64 = base64url(serde_json::to_string(&modified_header)?.as_bytes());
    let parts: Vec<&str> = es_token.split('.').collect();
    let token = format!("{header_b64}.{}.{}", parts[1], parts[2]);

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::Algorithm)) => {}
        other => unreachable!(
            "ES256 token with RSA kid must be Algorithm, got: {:?}",
            other
        ),
    }
    Ok(())
}

#[test]
fn tampered_signature_is_signature() -> Result<(), Box<dyn std::error::Error>> {
    let token = sign_rs(&claims_valid()?)?;
    let parts: Vec<&str> = token.split('.').collect();
    let mut sig_bytes = base64::engine::general_purpose::URL_SAFE_NO_PAD.decode(parts[2])?;
    let last_idx = sig_bytes.len() - 1;
    sig_bytes[last_idx] ^= 0x01;
    let tampered_sig = base64url(&sig_bytes);
    let token = format!("{}.{}.{}", parts[0], parts[1], tampered_sig);

    let validator = validator_with(&jwks()?)?;
    match validator.validate(&token) {
        Err(AuthError::InvalidToken(InvalidReason::Signature)) => {}
        other => unreachable!("tampered signature must be Signature, got: {:?}", other),
    }
    Ok(())
}

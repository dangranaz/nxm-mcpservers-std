//! Test helpers for nxm_auth JWT validation tests.
//!
//! Keys are generated once per file with `LazyLock` to avoid regenerating
//! expensive RSA keys in every test.

#![allow(dead_code)] // each test file uses a different subset of these helpers

pub mod stub;

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use p256::elliptic_curve::Generate;
use p256::elliptic_curve::sec1::ToSec1Point;
use p256::pkcs8::EncodePrivateKey;
use rsa::PrivateKey;
use rsa::pkcs1::EncodeRsaPrivateKey;
use rsa::traits::PublicKeyParts;
use serde_json::Value;
use serde_json::json;
use std::sync::LazyLock;

// Test keys, generated once per test file (process) and never stored on disk
// (SEC-03). A generation failure is kept as text and returned by every call.
static SIGNING_KEY: LazyLock<Result<PrivateKey, String>> = LazyLock::new(|| {
    PrivateKey::new(&mut getrandom::SysRng, 2048)
        .map_err(|e| format!("RSA key generation failed: {e}"))
});

static EC_KEY: LazyLock<Result<p256::SecretKey, String>> = LazyLock::new(|| {
    <p256::SecretKey as Generate>::try_generate_from_rng(&mut getrandom::SysRng)
        .map_err(|e| format!("EC key generation failed: {e}"))
});

/// The RSA test key (RS256, `kid` `rsa1`).
pub fn signing_key() -> Result<&'static PrivateKey, Box<dyn std::error::Error>> {
    SIGNING_KEY.as_ref().map_err(|e| e.clone().into())
}

/// The EC P-256 test key (ES256, `kid` `ec1`).
pub fn ec_key() -> Result<&'static p256::SecretKey, Box<dyn std::error::Error>> {
    EC_KEY.as_ref().map_err(|e| e.clone().into())
}

/// Returns a JWKS with both RSA (kid=rsa1) and EC (kid=ec1) usable keys.
pub fn jwks() -> Result<jsonwebtoken::jwk::JwkSet, Box<dyn std::error::Error>> {
    let key = signing_key()?;
    let n = key.n().to_be_bytes_trimmed_vartime();
    let e = key.e().to_be_bytes_trimmed_vartime();

    let rsa_jwk = json!({
        "kty": "RSA",
        "kid": "rsa1",
        "use": "sig",
        "alg": "RS256",
        "n": base64url(&n),
        "e": base64url(&e),
    });

    let ec_key = ec_key()?;
    let ec_der = key_to_der_bytes(ec_key);

    let ec_jwk = json!({
        "kty": "EC",
        "kid": "ec1",
        "use": "sig",
        "alg": "ES256",
        "crv": "P-256",
        "x": base64url(&ec_der[1..33]),
        "y": base64url(&ec_der[33..65]),
    });

    let jwk_set: jsonwebtoken::jwk::JwkSet =
        serde_json::from_value(json!({"keys": [rsa_jwk, ec_jwk]}))?;
    Ok(jwk_set)
}

/// Returns a JWKS with only an unusable oct key (no usable signing key).
pub fn jwks_unusable() -> Result<jsonwebtoken::jwk::JwkSet, Box<dyn std::error::Error>> {
    let oct_jwk = json!({
        "kty": "oct",
        "kid": "oct1",
        "use": "sig",
        "alg": "HS256",
        "k": base64url(b"secret"),
    });
    let jwk_set: jsonwebtoken::jwk::JwkSet = serde_json::from_value(json!({"keys": [oct_jwk]}))?;
    Ok(jwk_set)
}

/// Returns a JWKS with only an RSA key using alg RS512 (not usable).
pub fn jwks_rsa_rs512() -> Result<jsonwebtoken::jwk::JwkSet, Box<dyn std::error::Error>> {
    let key = signing_key()?;
    let n = key.n().to_be_bytes_trimmed_vartime();
    let e = key.e().to_be_bytes_trimmed_vartime();

    let rsa_jwk = json!({
        "kty": "RSA",
        "kid": "rs512",
        "use": "sig",
        "alg": "RS512",
        "n": base64url(&n),
        "e": base64url(&e),
    });

    let jwk_set: jsonwebtoken::jwk::JwkSet = serde_json::from_value(json!({"keys": [rsa_jwk]}))?;
    Ok(jwk_set)
}

/// Returns a JWKS with only an RSA key using use enc (not usable).
pub fn jwks_rsa_enc() -> Result<jsonwebtoken::jwk::JwkSet, Box<dyn std::error::Error>> {
    let key = signing_key()?;
    let n = key.n().to_be_bytes_trimmed_vartime();
    let e = key.e().to_be_bytes_trimmed_vartime();

    let rsa_jwk = json!({
        "kty": "RSA",
        "kid": "rsa-enc",
        "use": "enc",
        "alg": "RS256",
        "n": base64url(&n),
        "e": base64url(&e),
    });

    let jwk_set: jsonwebtoken::jwk::JwkSet = serde_json::from_value(json!({"keys": [rsa_jwk]}))?;
    Ok(jwk_set)
}

/// Returns a JWKS with only the EC key.
pub fn jwks_ec_only() -> Result<jsonwebtoken::jwk::JwkSet, Box<dyn std::error::Error>> {
    let ec_key = ec_key()?;
    let ec_der = key_to_der_bytes(ec_key);

    let ec_jwk = json!({
        "kty": "EC",
        "kid": "ec1",
        "use": "sig",
        "alg": "ES256",
        "crv": "P-256",
        "x": base64url(&ec_der[1..33]),
        "y": base64url(&ec_der[33..65]),
    });

    let jwk_set: jsonwebtoken::jwk::JwkSet = serde_json::from_value(json!({"keys": [ec_jwk]}))?;
    Ok(jwk_set)
}

/// Returns a JWKS with only the RSA key (kid=rsa1) of [`jwks`].
pub fn jwks_rsa_only() -> Result<jsonwebtoken::jwk::JwkSet, Box<dyn std::error::Error>> {
    let jwks = jwks()?;
    let keys: Vec<jsonwebtoken::jwk::Jwk> = jwks
        .keys
        .iter()
        .filter(|jwk| jwk.common.key_id.as_deref() == Some("rsa1"))
        .cloned()
        .collect();
    Ok(jsonwebtoken::jwk::JwkSet { keys })
}

/// base64url-encode without padding.
pub fn base64url(bytes: &[u8]) -> String {
    URL_SAFE_NO_PAD.encode(bytes)
}

/// Convert EC public key to DER SEC1 bytes.
fn key_to_der_bytes(key: &p256::SecretKey) -> Vec<u8> {
    let public_key = key.public_key();
    public_key.to_sec1_point(false).as_bytes().to_vec()
}

/// Returns valid claims for testing (issuer, audience, exp in 5 min, nbf in past, sub, scope).
pub fn claims_valid() -> Result<Value, Box<dyn std::error::Error>> {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)?
        .as_secs();
    Ok(json!({
        "iss": "https://as.example.com",
        "aud": "https://mcp.example.com/mcp",
        "exp": now + 300,
        "nbf": now - 60,
        "sub": "user123",
        "scope": "mcp:tools"
    }))
}

/// Sign claims with RSA key (RS256), kid rsa1.
pub fn sign_rs(claims: &Value) -> Result<String, Box<dyn std::error::Error>> {
    let key = signing_key()?;
    let der_bytes = key.to_pkcs1_der()?.as_bytes().to_vec();
    let key = EncodingKey::from_rsa_der(&der_bytes);
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some("rsa1".to_string());
    Ok(encode(&header, claims, &key)?)
}

/// Sign claims with EC key (ES256), kid ec1.
pub fn sign_es(claims: &Value) -> Result<String, Box<dyn std::error::Error>> {
    let key = ec_key()?;
    let der_bytes = key.to_pkcs8_der()?.as_bytes().to_vec();
    let key = EncodingKey::from_ec_der(&der_bytes);
    let mut header = Header::new(Algorithm::ES256);
    header.kid = Some("ec1".to_string());
    Ok(encode(&header, claims, &key)?)
}

/// Create a validator with default settings and the given JWKS.
pub fn validator_with(
    jwks: &jsonwebtoken::jwk::JwkSet,
) -> Result<nxm_auth::TokenValidator, Box<dyn std::error::Error>> {
    let settings = nxm_auth::ValidatorSettings {
        issuer: "https://as.example.com".to_string(),
        audience: "https://mcp.example.com/mcp".to_string(),
        required_scopes: vec!["mcp:tools".to_string()],
    };
    Ok(nxm_auth::TokenValidator::new(settings, jwks)?)
}

/// The issuer used in test claims.
pub const TEST_ISSUER: &str = "https://as.example.com";

/// The audience used in test claims.
pub const TEST_AUDIENCE: &str = "https://mcp.example.com/mcp";

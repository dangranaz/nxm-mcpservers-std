//! Signed test tokens. The RSA keys are generated at runtime, once per test
//! process, and never stored on disk (SEC-03).

use std::sync::LazyLock;
use std::time::{SystemTime, UNIX_EPOCH};

use base64::{Engine as _, engine::general_purpose::URL_SAFE_NO_PAD};
use jsonwebtoken::{Algorithm, EncodingKey, Header, encode};
use rsa::PrivateKey;
use rsa::pkcs1::EncodeRsaPrivateKey;
use rsa::traits::PublicKeyParts;
use serde_json::{Value, json};

/// Issuer written in `[auth]` and in valid tokens.
pub const ISSUER: &str = "https://as.example.com";
/// Audience (resource) written in `[auth]` and in valid tokens.
pub const AUDIENCE: &str = "https://mcp.example.com/mcp";
/// The one required scope of the test configuration.
pub const SCOPE: &str = "mcp:tools";
/// `kid` of the published key.
pub const KID: &str = "rsa1";
/// `kid` of the second key, published only after a simulated rotation.
pub const KID2: &str = "rsa2";

type BoxResult<T> = Result<T, Box<dyn std::error::Error>>;

/// The key published in the JWKS. A generation failure is kept as text.
static KEY: LazyLock<Result<PrivateKey, String>> = LazyLock::new(generate);
/// A second key (`kid` [`KID2`]): its public part appears in the JWKS only
/// after a simulated rotation; tokens it signs are rejected until then.
static OTHER_KEY: LazyLock<Result<PrivateKey, String>> = LazyLock::new(generate);

fn generate() -> Result<PrivateKey, String> {
    PrivateKey::new(&mut getrandom::SysRng, 2048)
        .map_err(|e| format!("RSA key generation failed: {e}"))
}

fn key(cell: &'static LazyLock<Result<PrivateKey, String>>) -> BoxResult<&'static PrivateKey> {
    cell.as_ref().map_err(|e| e.clone().into())
}

/// Current Unix time in seconds.
pub fn now() -> BoxResult<u64> {
    Ok(SystemTime::now().duration_since(UNIX_EPOCH)?.as_secs())
}

/// JWKS document with the public part of the published key (`kid` [`KID`]).
pub fn jwks_json() -> BoxResult<String> {
    let jwks = json!({ "keys": [rsa_jwk(KID, key(&KEY)?)?] });
    Ok(jwks.to_string())
}

/// JWKS document with both keys: `rsa1` and `rsa2` (simulated rotation).
pub fn jwks_json_two_keys() -> BoxResult<String> {
    let jwks = json!({ "keys": [
        rsa_jwk(KID, key(&KEY)?)?,
        rsa_jwk(KID2, key(&OTHER_KEY)?)?,
    ]});
    Ok(jwks.to_string())
}

/// The JWK document of the public part of an RSA key.
fn rsa_jwk(kid: &str, key: &PrivateKey) -> BoxResult<Value> {
    Ok(json!({
        "kty": "RSA",
        "kid": kid,
        "use": "sig",
        "alg": "RS256",
        "n": URL_SAFE_NO_PAD.encode(key.n().to_be_bytes_trimmed_vartime()),
        "e": URL_SAFE_NO_PAD.encode(key.e().to_be_bytes_trimmed_vartime()),
    }))
}

/// Valid claims for this server with the given `scope`, expiring in 5 minutes.
pub fn claims(scope: &str) -> BoxResult<Value> {
    Ok(json!({
        "iss": ISSUER,
        "aud": AUDIENCE,
        "exp": now()? + 300,
        "sub": "test-user",
        "scope": scope,
    }))
}

fn sign_with(
    cell: &'static LazyLock<Result<PrivateKey, String>>,
    claims: &Value,
    kid: &str,
) -> BoxResult<String> {
    let der = key(cell)?.to_pkcs1_der()?;
    let mut header = Header::new(Algorithm::RS256);
    header.kid = Some(kid.to_owned());
    Ok(encode(
        &header,
        claims,
        &EncodingKey::from_rsa_der(der.as_bytes()),
    )?)
}

/// RS256 token signed with the published key.
pub fn sign(claims: &Value) -> BoxResult<String> {
    sign_with(&KEY, claims, KID)
}

/// RS256 token with the published `kid` but signed with a different key.
pub fn sign_with_other_key(claims: &Value) -> BoxResult<String> {
    sign_with(&OTHER_KEY, claims, KID)
}

/// RS256 token signed with the second key and the given `kid` (rotation tests).
pub fn sign_with_other_key_and_kid(claims: &Value, kid: &str) -> BoxResult<String> {
    sign_with(&OTHER_KEY, claims, kid)
}

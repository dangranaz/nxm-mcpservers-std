//! Scope extraction from JWT claims (`scope` per RFC 9068, `scp` per Hydra/Okta/Azure AD).

use serde_json::Value;

/// The scopes granted by a token's claims.
///
/// Rules, in order:
/// 1. If the `scope` key exists, only it counts: a string is split on
///    whitespace, any other type gives no scopes; `scp` is ignored.
/// 2. Otherwise, if `scp` exists: a string is split on whitespace; an array
///    gives its elements only if they are all strings (else no scopes); any
///    other type gives no scopes.
/// 3. Neither key: no scopes.
pub(crate) fn scopes(claims: &Value) -> Vec<String> {
    match claims.get("scope") {
        Some(Value::String(s)) => return s.split_whitespace().map(String::from).collect(),
        Some(_) => return Vec::new(), // `scope` present but not a string: `scp` is not consulted
        None => {}
    }
    match claims.get("scp") {
        Some(Value::String(s)) => s.split_whitespace().map(String::from).collect(),
        Some(Value::Array(items)) => {
            if items.iter().all(|v| v.is_string()) {
                items
                    .iter()
                    .filter_map(|v| v.as_str().map(String::from))
                    .collect()
            } else {
                Vec::new()
            }
        }
        _ => Vec::new(),
    }
}

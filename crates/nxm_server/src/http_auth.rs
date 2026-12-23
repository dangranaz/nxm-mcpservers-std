//! OAuth 2.1 on the HTTP transport: the state built at startup (validator and
//! resource metadata), the token check on `/mcp` and the public Protected
//! Resource Metadata route (RFC 9728).

use std::sync::Arc;

use axum::{
    extract::{Request, State},
    http::{HeaderMap, HeaderValue, StatusCode, header},
    middleware::Next,
    response::{IntoResponse, Response},
};
use nxm_auth::{
    AuthFailure, BearerError, Challenge, JWKS_REFRESH_MIN_INTERVAL, JwksFetcher,
    RefreshingValidator, ResourceServer, ValidatorSettings, bearer_token,
};
use nxm_config::Config;

use crate::error::ServerError;

/// What the HTTP transport needs to check tokens and describe itself.
pub(crate) struct HttpAuth {
    validator: RefreshingValidator,
    resource: ResourceServer,
}

impl HttpAuth {
    /// Builds the state from the configuration, downloading the JWKS.
    ///
    /// `Ok(None)` when security is disabled (`nxm_sec = false`): nothing is
    /// downloaded and the transport runs without token checks. With security
    /// enabled every failure is an error, so the caller refuses to start.
    pub(crate) async fn from_config(config: &Config) -> Result<Option<Self>, ServerError> {
        if !config.security_enabled() {
            return Ok(None);
        }
        let auth = &config.auth;
        let (Some(issuer), Some(audience), Some(jwks_url)) =
            (&auth.issuer, &auth.audience, &auth.jwks_url)
        else {
            return Err(ServerError::AuthNotConfigured);
        };
        let fetcher = JwksFetcher::new(jwks_url).map_err(ServerError::Jwks)?;
        let jwks = fetcher.fetch().await.map_err(ServerError::Jwks)?;
        let settings = ValidatorSettings {
            issuer: issuer.clone(),
            audience: audience.clone(),
            required_scopes: auth.required_scopes.clone(),
        };
        let validator =
            RefreshingValidator::new(settings, &jwks, fetcher, JWKS_REFRESH_MIN_INTERVAL)
                .map_err(ServerError::Validator)?;
        let resource = ResourceServer::new(audience, issuer, &auth.required_scopes)
            .map_err(ServerError::Resource)?;
        Ok(Some(Self {
            validator,
            resource,
        }))
    }

    /// The resource server description (metadata path, challenges).
    pub(crate) fn resource(&self) -> &ResourceServer {
        &self.resource
    }

    /// Why `headers` do not authorize the request, or `None` if they do.
    async fn failure(&self, headers: &HeaderMap) -> Option<AuthFailure> {
        let Some(value) = headers.get(header::AUTHORIZATION) else {
            return Some(AuthFailure::MissingToken);
        };
        let Ok(value) = value.to_str() else {
            return Some(AuthFailure::MalformedRequest);
        };
        match bearer_token(Some(value)) {
            Err(BearerError::Missing) => Some(AuthFailure::MissingToken),
            Err(BearerError::Malformed) => Some(AuthFailure::MalformedRequest),
            Ok(token) => self
                .validator
                .validate(token)
                .await
                .err()
                .map(|err| AuthFailure::from(&err)),
        }
    }
}

/// The challenge as an HTTP response with an empty body; the outer layer adds
/// the security headers.
fn challenge_response(challenge: &Challenge) -> Response {
    let status = StatusCode::from_u16(challenge.status).unwrap_or(StatusCode::UNAUTHORIZED);
    let mut response = status.into_response();
    // Scopes are checked when `ResourceServer` is built, so the value is always
    // a valid header; a bare `Bearer` is the safe fallback.
    let value = HeaderValue::from_str(&challenge.www_authenticate)
        .unwrap_or_else(|_| HeaderValue::from_static("Bearer"));
    response
        .headers_mut()
        .insert(header::WWW_AUTHENTICATE, value);
    response
}

/// Middleware on `/mcp`: the request goes on only with a valid bearer token.
///
/// A rejection is logged with its status only: never the token, its claims or
/// the request headers (SEC-09, SEC-14).
pub(crate) async fn require_token(
    State(auth): State<Arc<HttpAuth>>,
    req: Request,
    next: Next,
) -> Response {
    match auth.failure(req.headers()).await {
        None => next.run(req).await,
        Some(failure) => {
            let challenge = auth.resource().challenge(failure);
            tracing::debug!(target: "nxm_server::http", status = challenge.status, "request rejected");
            challenge_response(&challenge)
        }
    }
}

/// `GET` handler of the Protected Resource Metadata document (RFC 9728).
///
/// Public, but with the same `Origin` and `Host` checks as `/mcp` (SEC-17):
/// a foreign value, or a missing `Host`, gets `403`.
pub(crate) async fn metadata(State(auth): State<Arc<HttpAuth>>, headers: HeaderMap) -> Response {
    let origin_ok = headers
        .get(header::ORIGIN)
        .is_none_or(|value| value.to_str().is_ok_and(is_allowed_origin));
    let host_ok = headers
        .get(header::HOST)
        .is_some_and(|value| value.to_str().is_ok_and(is_allowed_host));
    if !origin_ok || !host_ok {
        return StatusCode::FORBIDDEN.into_response();
    }
    (
        [(header::CONTENT_TYPE, "application/json")],
        auth.resource().metadata_json().to_string(),
    )
        .into_response()
}

/// `http://localhost:<port>` or `http://127.0.0.1:<port>`, port made of digits.
fn is_allowed_origin(origin: &str) -> bool {
    ["http://localhost:", "http://127.0.0.1:"]
        .iter()
        .any(|prefix| {
            origin
                .strip_prefix(prefix)
                .is_some_and(|port| !port.is_empty() && port.bytes().all(|b| b.is_ascii_digit()))
        })
}

/// `localhost`, `127.0.0.1` or `[::1]`, with or without `:<port>`.
fn is_allowed_host(host: &str) -> bool {
    let name = if host.starts_with('[') {
        host.split_inclusive(']').next().unwrap_or(host)
    } else {
        host.split(':').next().unwrap_or(host)
    };
    matches!(name, "localhost" | "127.0.0.1" | "[::1]")
}

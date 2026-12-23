//! Streamable HTTP transport for `nxm_server`.
//!
//! Serves MCP over HTTP on `POST /mcp` without sessions, with JSON responses
//! and Origin/Host/body-size defences, request timeout, and security headers.

use std::future::Future;
use std::net::SocketAddr;
use std::pin::Pin;
use std::sync::Arc;
use std::time::Duration;

use axum::{
    Router,
    extract::Request,
    http::{HeaderValue, StatusCode, header},
    middleware::{self, Next},
    response::{IntoResponse, Response},
    routing::get,
};
use hyper_util::rt::{TokioIo, TokioTimer};
use hyper_util::server::graceful::GracefulShutdown;
use hyper_util::service::TowerToHyperService;
use nxm_config::Config;
use rmcp::transport::streamable_http_server::session::never::NeverSessionManager;
use rmcp::transport::streamable_http_server::{StreamableHttpServerConfig, StreamableHttpService};
use tokio::net::TcpListener;
use tokio::sync::Semaphore;
use tracing::warn;

use crate::error::ServerError;
use crate::http_auth::{self, HttpAuth};
use crate::server::StdServer;
use crate::shutdown;
/// Path of the MCP endpoint.
pub const MCP_PATH: &str = "/mcp";

/// Maximum request body size in bytes (1 MiB).
pub const MAX_HTTP_BODY_BYTES: usize = 1024 * 1024;

/// Request timeout for HTTP requests (10 seconds).
pub const REQUEST_TIMEOUT: Duration = Duration::from_secs(10);

/// Timeout for reading the headers of a new HTTP connection (5 seconds).
///
/// A connection that does not complete its request headers within this time
/// is closed without a response.
pub const HEADER_READ_TIMEOUT: Duration = Duration::from_secs(5);

/// Maximum number of simultaneous HTTP connections.
///
/// A connection beyond this limit is closed immediately, without a response.
pub const MAX_CONNECTIONS: usize = 64;
/// Middleware that enforces a request timeout.
///
/// If the request does not complete within `REQUEST_TIMEOUT`, returns `408 Request Timeout`
/// and logs a warning. The log line does not contain the URI, headers, or body.
async fn request_timeout(req: Request, next: Next) -> Response {
    match tokio::time::timeout(REQUEST_TIMEOUT, next.run(req)).await {
        Ok(resp) => resp,
        Err(_) => {
            warn!(target: "nxm_server::http", "request timed out");
            (StatusCode::REQUEST_TIMEOUT, "Request Timeout").into_response()
        }
    }
}

/// Middleware that adds security headers to every response.
///
/// Adds `X-Content-Type-Options: nosniff` and `Cache-Control: no-store`.
async fn security_headers(mut resp: Response) -> Response {
    resp.headers_mut().insert(
        header::X_CONTENT_TYPE_OPTIONS,
        HeaderValue::from_static("nosniff"),
    );
    resp.headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    resp
}

/// Builds the MCP router: the `POST /mcp` service plus the request-timeout and
/// security-header layers (the outermost layer is the last one added).
///
/// With `auth`, `/mcp` requires a valid bearer token and the public
/// Protected Resource Metadata route is added; without it (security disabled)
/// the router is the plain `/mcp` service.
fn http_router(auth: Option<Arc<HttpAuth>>) -> Router {
    let config = StreamableHttpServerConfig::default()
        .with_legacy_session_mode(false)
        .with_json_response(true)
        .with_sse_keep_alive(None)
        .with_allowed_hosts(["localhost", "127.0.0.1", "::1"])
        .with_allowed_origins(["http://localhost:*", "http://127.0.0.1:*"])
        .enforce_origin_validation()
        .with_max_request_body_bytes(MAX_HTTP_BODY_BYTES);

    let service = StreamableHttpService::new(
        || Ok::<StdServer, std::io::Error>(StdServer::new()),
        Arc::new(NeverSessionManager::default()),
        config,
    );

    // Build the /mcp route; it is always present.
    let mcp = Router::new().route_service(MCP_PATH, service);

    // If auth is configured: protect /mcp with require_token and add the
    // metadata route; if None: /mcp is public, no metadata route.
    let mcp = if let Some(auth) = auth {
        mcp.route_layer(middleware::from_fn_with_state(
            auth.clone(),
            http_auth::require_token,
        ))
        .merge(
            Router::new()
                .route(auth.resource().metadata_path(), get(http_auth::metadata))
                .with_state(auth),
        )
    } else {
        mcp
    };

    // Request timeout and security headers are the outermost layers
    mcp.layer(middleware::from_fn(request_timeout))
        .layer(middleware::map_response(security_headers))
}

/// Accepts connections on `listener` until `shutdown_signal` resolves.
///
/// Each connection needs one permit from a semaphore of `MAX_CONNECTIONS`:
/// beyond the limit the connection is closed immediately, without a response.
/// A connection that does not complete its headers within `HEADER_READ_TIMEOUT`
/// is closed by hyper itself, without a response.
async fn accept_loop(
    listener: &TcpListener,
    router: Router,
    graceful: &GracefulShutdown,
    mut shutdown_signal: Pin<&mut dyn Future<Output = &'static str>>,
) {
    let mut builder = hyper::server::conn::http1::Builder::new();
    builder
        .timer(TokioTimer::new())
        .header_read_timeout(HEADER_READ_TIMEOUT);
    let permits = Arc::new(Semaphore::new(MAX_CONNECTIONS));

    loop {
        let accepted = tokio::select! {
            accepted = listener.accept() => accepted,
            _ = &mut shutdown_signal => break,
        };
        let Ok((stream, _peer)) = accepted else {
            tracing::debug!(target: "nxm_server::http", "accept error, continuing");
            continue;
        };
        let Ok(permit) = permits.clone().try_acquire_owned() else {
            warn!(target: "nxm_server::http", "connection limit reached");
            drop(stream);
            continue;
        };
        let conn = builder.serve_connection(
            TokioIo::new(stream),
            TowerToHyperService::new(router.clone()),
        );
        let watcher = graceful.watcher();
        tokio::spawn(async move {
            // A connection error (client disconnect, header timeout) is the
            // normal way a connection ends: debug, never warn.
            if let Err(err) = watcher.watch(conn).await {
                tracing::debug!(target: "nxm_server::http", error = %err, "connection error");
            }
            drop(permit);
        });
    }
}

/// Serves MCP over Streamable HTTP on `addr` until the process stops.
///
/// With security enabled (the default) the `[auth]` section must be complete
/// and its JWKS must download and contain a usable key, otherwise an error is
/// returned before binding: the server never listens without being able to
/// validate tokens. Then `/mcp` requires a valid bearer token and the
/// Protected Resource Metadata (RFC 9728) is served publicly.
///
/// After binding, logs `INFO nxm_server::http: listening addr=<addr>`. On a
/// shutdown signal no new connection is accepted and the open ones are waited
/// for at most [`SHUTDOWN_GRACE`](crate::SHUTDOWN_GRACE).
///
/// ```no_run
/// // Not run: it would download a JWKS and listen until a signal arrives.
/// async fn serve(config: &nxm_config::Config) -> Result<(), nxm_server::ServerError> {
///     let addr = std::net::SocketAddr::from(([127, 0, 0, 1], 8080));
///     nxm_server::serve_http(addr, config).await
/// }
/// ```
pub async fn serve_http(addr: SocketAddr, config: &Config) -> Result<(), ServerError> {
    // Install shutdown signal BEFORE binding, so it's ready when `listening` is logged.
    let shutdown = shutdown::ShutdownSignal::install().map_err(ServerError::Signal)?;

    // With security enabled the JWKS is downloaded and checked before the
    // bind: a server that cannot validate tokens never starts listening.
    let auth = HttpAuth::from_config(config).await?.map(Arc::new);

    let listener = TcpListener::bind(addr).await.map_err(ServerError::Bind)?;
    let local = listener.local_addr().map_err(ServerError::Bind)?;
    tracing::info!(target: "nxm_server::http", addr = %local, "listening");

    let router = http_router(auth);
    let graceful = GracefulShutdown::new();
    let shutdown_signal = std::pin::pin!(shutdown.recv());
    accept_loop(&listener, router, &graceful, shutdown_signal).await;

    // No new connections; wait for the open ones, at most SHUTDOWN_GRACE
    // (a connection stuck on half-sent headers never finishes on its own).
    drop(listener);
    tokio::select! {
        _ = graceful.shutdown() => Ok(()),
        _ = tokio::time::sleep(shutdown::SHUTDOWN_GRACE) => Ok(()),
    }
}

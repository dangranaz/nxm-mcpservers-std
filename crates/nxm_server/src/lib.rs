/// MCP server over stdio and Streamable HTTP with a single simulated `echo` tool.
///
/// Built on the official `rmcp` SDK (MCP 2026-07-28, also serving legacy
/// `initialize` clients). On stdio, stdout carries only JSON-RPC messages.
///
/// ```
/// use nxm_server::{MAX_LINE_BYTES, StdServer};
///
/// let _server = StdServer::new();
/// assert_eq!(MAX_LINE_BYTES, 1024 * 1024);
/// ```
mod error;
mod http;
mod http_auth;
mod server;
mod shutdown;
pub mod startup;
mod transport;

use std::net::SocketAddr;
use std::process::ExitCode;

use rmcp::RoleServer;
use rmcp::ServiceExt;
use rmcp::service::{QuitReason, ServerInitializeError};
use rmcp::transport::async_rw::AsyncRwTransport;

pub use error::ServerError;
pub use http::{
    HEADER_READ_TIMEOUT, MAX_CONNECTIONS, MAX_HTTP_BODY_BYTES, MCP_PATH, REQUEST_TIMEOUT,
    serve_http,
};
pub use server::{MAX_MESSAGE_CHARS, StdServer};
pub use shutdown::SHUTDOWN_GRACE;
pub use transport::{Transport, from_args};

/// Maximum size of one incoming JSON-RPC line on stdio (1 MiB).
pub const MAX_LINE_BYTES: usize = 1024 * 1024;

/// Serves MCP over stdin/stdout until stdin is closed.
///
/// Returns `Ok(())` when stdin reaches end of file, at any point of the session.
pub async fn serve_stdio() -> Result<(), ServerError> {
    tracing::debug!(target: "nxm_server::stdio", "ENTER serve_stdio");
    let shutdown = shutdown::ShutdownSignal::install().map_err(ServerError::Signal)?;
    let (stdin, stdout) = rmcp::transport::stdio();
    let transport = AsyncRwTransport::<RoleServer, _, _>::new_server(stdin, stdout)
        .with_max_line_length(MAX_LINE_BYTES);
    // Graceful shutdown: select! fra l'intera sessione (serve + waiting) e il segnale.
    let result = tokio::select! {
        biased;
        res = async {
            let running = match StdServer::new().serve(transport).await {
                Ok(running) => running,
                // stdin closed before the first request: a clean shutdown, not an error.
                Err(ServerInitializeError::ConnectionClosed(_)) => return Ok(QuitReason::Closed),
                Err(e) => return Err(ServerError::Initialize(Box::new(e))),
            };
            running.waiting().await.map_err(ServerError::Task)
        } => match res? {
            QuitReason::Closed | QuitReason::Cancelled => Ok(()),
            QuitReason::JoinError(e) => Err(ServerError::Task(e)),
            // `QuitReason` is non-exhaustive: a reason added by a newer rmcp is a stop
            // without a task failure, so it is treated like a normal close.
            _ => {
                tracing::debug!(target: "nxm_server::stdio", "service stopped (unknown reason)");
                Ok(())
            }
        },
        _ = shutdown.recv() => Ok(()),
    };
    tracing::debug!(target: "nxm_server::stdio", ok = result.is_ok(), "EXIT serve_stdio");
    result
}

/// Runs [`serve_stdio`] or [`serve_http`] on a Tokio runtime: exit code 0 on
/// success, 1 on error.
///
/// Before serving, it prepares the environment via [`startup::prepare`]: it
/// opens (or creates) the log file, opens the configuration store, applies
/// its `logging.level`, ensures the working directory and its `.nxmignore`
/// exist, and starts the watcher plus the thread that applies later valid
/// `logging.level` changes while the server runs. If any step fails, the
/// error is logged and the process exits with code 1. Nothing is printed: on
/// stdio, stdout belongs to the protocol.
///
/// With no arguments (or `--transport stdio`) it serves stdio. With
/// `--transport http` it serves Streamable HTTP on `http.bind` from the
/// configuration.
///
/// ```no_run
/// // `run` serves the current process's stdin/stdout, so it is not run here.
/// fn main() -> std::process::ExitCode {
///     nxm_server::run()
/// }
/// ```
pub fn run() -> ExitCode {
    let runtime = match startup::prepare() {
        Ok(runtime) => runtime,
        Err(err) => {
            tracing::error!(target: "nxm_server::startup", error = %err, "startup failed");
            return ExitCode::FAILURE;
        }
    };

    let transport = match from_args(std::env::args_os().skip(1)) {
        Ok(t) => t,
        Err(err) => {
            tracing::error!(target: "nxm_server::startup", error = %err, "startup failed");
            return ExitCode::FAILURE;
        }
    };

    let result = match transport {
        Transport::Stdio => run_stdio(),
        Transport::Http => run_http(&runtime),
    };
    drop(runtime);
    result
}

/// Serves stdio on a Tokio runtime.
fn run_stdio() -> ExitCode {
    let tokio_rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(err) => {
            tracing::error!(target: "nxm_server::startup", error = %err, "startup failed");
            return ExitCode::FAILURE;
        }
    };
    let result = tokio_rt.block_on(serve_stdio());
    // Shut down the runtime with a timeout to avoid waiting for the blocking stdin thread.
    tokio_rt.shutdown_timeout(std::time::Duration::from_millis(100));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

/// Serves Streamable HTTP on a Tokio runtime using the address from the
/// current configuration.
fn run_http(runtime: &startup::Runtime) -> ExitCode {
    let addr: SocketAddr = match runtime.config().http.bind.parse() {
        Ok(addr) => addr,
        Err(err) => {
            tracing::error!(target: "nxm_server::startup", error = %err, "startup failed");
            return ExitCode::FAILURE;
        }
    };
    let tokio_rt = match tokio::runtime::Runtime::new() {
        Ok(rt) => rt,
        Err(err) => {
            tracing::error!(target: "nxm_server::startup", error = %err, "startup failed");
            return ExitCode::FAILURE;
        }
    };
    let result = tokio_rt.block_on(serve_http(addr, &runtime.config()));
    if let Err(err) = &result {
        tracing::error!(target: "nxm_server::startup", error = %crate::error::error_chain(err), "startup failed");
    }
    // Shut down the same runtime that served HTTP, with a timeout.
    tokio_rt.shutdown_timeout(std::time::Duration::from_millis(100));
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(_) => ExitCode::FAILURE,
    }
}

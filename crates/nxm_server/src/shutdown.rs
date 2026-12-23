//! Graceful shutdown on SIGTERM/SIGINT.

use std::io;
use std::time::Duration;

use tokio::signal::unix::{SignalKind, signal};

/// Maximum time to wait for in-flight connections to finish after a shutdown signal.
pub const SHUTDOWN_GRACE: Duration = Duration::from_secs(2);

/// Signal that triggers graceful shutdown.
pub(crate) struct ShutdownSignal {
    sigterm: tokio::signal::unix::Signal,
    sigint: tokio::signal::unix::Signal,
}

impl ShutdownSignal {
    /// Registers SIGTERM and SIGINT handlers.
    pub fn install() -> io::Result<Self> {
        let sigterm = signal(SignalKind::terminate())?;
        let sigint = signal(SignalKind::interrupt())?;
        Ok(Self { sigterm, sigint })
    }

    /// Waits for a shutdown signal and returns its name.
    pub async fn recv(self) -> &'static str {
        let ShutdownSignal {
            mut sigterm,
            mut sigint,
        } = self;
        tokio::select! {
            biased;
            _ = sigterm.recv() => {
                let name = "SIGTERM";
                tracing::info!(target: "nxm_server::shutdown", signal = %name, "shutdown signal received");
                name
            }
            _ = sigint.recv() => {
                let name = "SIGINT";
                tracing::info!(target: "nxm_server::shutdown", signal = %name, "shutdown signal received");
                name
            }
        }
    }
}

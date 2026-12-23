//! R1: HTTP after `listening`, SIGTERM/SIGINT -> exit 0 well before
//! `SHUTDOWN_GRACE` (no connection is open, so graceful shutdown ends at once),
//! log with `shutdown signal received signal=SIGTERM` or `signal=SIGINT`,
//! stdout/stderr empty.

mod common;

use common::http::HttpChild;
use common::{TestResult, log_path, write_config_with_bind};
use nxm_server::SHUTDOWN_GRACE;
use std::process::Command;
use std::time::{Duration, Instant};

/// Upper bound for the wait; a server that never exits fails here.
const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(3);

fn test_shutdown_signal(signal: &str, signal_arg: &str) -> TestResult {
    let home = tempfile::tempdir()?;
    write_config_with_bind(home.path(), "info", "127.0.0.1:0")?;

    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let _addr = child.addr()?;

    // Send the signal
    let pid = child.pid();
    let _ = Command::new("kill")
        .args([signal_arg, &pid.to_string()])
        .status();

    // Wait for exit with timeout
    let started = Instant::now();
    let output = child.wait_exit(SHUTDOWN_TIMEOUT)?;
    let elapsed = started.elapsed();

    assert_eq!(
        output.status.code(),
        Some(0),
        "exit code should be 0, got {:?}: {:?}",
        output.status.code(),
        output
    );
    // Without graceful shutdown the server would only stop after the whole grace period.
    assert!(
        elapsed < SHUTDOWN_GRACE / 2,
        "idle shutdown must not wait for SHUTDOWN_GRACE: {:?}",
        elapsed
    );

    // Check log for shutdown signal line
    let log = std::fs::read_to_string(log_path(home.path()))?;
    assert!(
        log.contains(&format!("shutdown signal received signal={signal}")),
        "log should contain shutdown signal line: {log}"
    );

    // stdout/stderr should be empty (only log file has the line)
    assert!(
        output.stdout.is_empty(),
        "stdout should be empty: {:?}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(
        output.stderr.is_empty(),
        "stderr should be empty: {:?}",
        String::from_utf8_lossy(&output.stderr)
    );

    Ok(())
}

#[test]
fn http_sigterm_after_listening_exits_zero() -> TestResult {
    test_shutdown_signal("SIGTERM", "-TERM")
}

#[test]
fn http_sigint_after_listening_exits_zero() -> TestResult {
    test_shutdown_signal("SIGINT", "-INT")
}

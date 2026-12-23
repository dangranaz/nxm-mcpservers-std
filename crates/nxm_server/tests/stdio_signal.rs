//! R3: stdio after a response to `server/discover`, SIGTERM with stdin open ->
//! exit 0 within 2s and the `signal=SIGTERM` line in the log.

mod common;

use common::{LiveSession, TestResult, log_path, modern, write_config};
use std::process::Command;
use std::time::{Duration, Instant};

const SHUTDOWN_TIMEOUT: Duration = Duration::from_secs(2);

#[test]
fn stdio_sigterm_after_discover_with_stdin_open_exits_zero() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config(home.path(), "info")?;

    let mut session = LiveSession::start(home.path())?;

    // Send server/discover request (modern protocol)
    let req = modern(1, "server/discover", serde_json::json!({}));
    session.send(&req)?;

    // Wait for response
    let _resp = session.response(1)?;

    // Now send SIGTERM while stdin is still open
    let pid = session.pid();
    let _ = Command::new("kill")
        .args(["-TERM", &pid.to_string()])
        .status();

    // Wait for the process to exit by polling try_wait
    let started = Instant::now();
    let status = loop {
        if let Some(status) = session.try_wait() {
            break status;
        }
        if started.elapsed() >= SHUTDOWN_TIMEOUT {
            let _ = Command::new("kill").arg("-9").arg(pid.to_string()).status();
            return Err("server did not exit in time".into());
        }
        std::thread::sleep(Duration::from_millis(50));
    };
    let elapsed = started.elapsed();

    assert_eq!(
        status.code(),
        Some(0),
        "exit code should be 0, got {:?}",
        status.code()
    );
    assert!(
        elapsed <= SHUTDOWN_TIMEOUT,
        "shutdown took too long: {:?}",
        elapsed
    );

    // Check log for shutdown signal line
    let log = std::fs::read_to_string(log_path(home.path()))?;
    assert!(
        log.contains("shutdown signal received signal=SIGTERM"),
        "log should contain shutdown signal line: {log}"
    );

    Ok(())
}

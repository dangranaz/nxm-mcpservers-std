//! R4: a bad `--transport` argument exits 1 without leaking it; a busy port
//! exits 1; stdio with closed stdin exits 0.

mod common;

use common::http::HttpChild;
use common::{TestResult, log_path, write_config, write_config_with_bind};

#[test]
fn invalid_transport_argument_exits_one_without_repeating_it() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config(home.path(), "info")?;
    let child = HttpChild::spawn(home.path(), &["--transport", "ftp"])?;
    let output = child.finish(false)?;
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let log = std::fs::read_to_string(log_path(home.path()))?;
    assert!(
        log.contains("ERROR nxm_server::startup: startup failed"),
        "log:\n{log}"
    );
    assert!(!log.contains("ftp"), "log:\n{log}");
    Ok(())
}

#[test]
fn occupied_port_exits_one_with_startup_failed_log() -> TestResult {
    let home = tempfile::tempdir()?;
    let listener = std::net::TcpListener::bind("127.0.0.1:0")?;
    let occupied = listener.local_addr()?.port();
    write_config_with_bind(home.path(), "info", &format!("127.0.0.1:{occupied}"))?;
    let child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let output = child.finish(false)?;
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    let log = std::fs::read_to_string(log_path(home.path()))?;
    assert!(
        log.contains("ERROR nxm_server::startup: startup failed"),
        "log:\n{log}"
    );
    // The error chain should include the OS error (e.g., "Address already in use")
    assert!(
        log.contains("Address already in use") || log.contains("address already in use"),
        "log should contain the OS error cause: {log}"
    );
    Ok(())
}

#[test]
fn stdio_with_closed_stdin_exits_zero() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config(home.path(), "info")?;
    let child = HttpChild::spawn(home.path(), &["--transport", "stdio"])?;
    let output = child.finish(false)?;
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    Ok(())
}

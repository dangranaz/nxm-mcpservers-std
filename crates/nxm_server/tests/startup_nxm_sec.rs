//! Tests for the `nxm_sec` development flag in server startup.

mod common;
use common::{TestResult, echo, run_session, write_config};
use std::path::Path;
const LOG_REL: &str = ".nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log";

fn read_log(home: &Path) -> Result<String, Box<dyn std::error::Error>> {
    Ok(std::fs::read_to_string(home.join(LOG_REL))?)
}

#[test]
fn nxm_sec_false_logs_warning_on_startup() -> TestResult {
    // nxm_sec = false in config -> WARN log on startup
    let home = tempfile::tempdir()?;
    write_config(home.path(), "info")?;

    // Add nxm_sec = false to the config file
    let config_file = home
        .path()
        .join(".nxm")
        .join("config")
        .join("nxm-mcpservers-std.toml");
    let mut contents = std::fs::read_to_string(&config_file)?;
    contents = format!("nxm_sec = false\n\n{}", contents);
    std::fs::write(&config_file, contents)?;

    let session = run_session(&[echo(1, "hi")], home.path())?;
    assert_eq!(session.status.code(), Some(0), "{:?}", session.status);

    let log = read_log(home.path())?;
    assert!(
        log.contains(
            "WARN nxm_server::startup: security disabled (nxm_sec=false), development only"
        ),
        "missing WARN log line:\n{}",
        log
    );
    Ok(())
}

#[test]
fn default_config_no_security_disabled_log() -> TestResult {
    // Default config (no nxm_sec) -> no security disabled log
    let home = tempfile::tempdir()?;
    write_config(home.path(), "info")?;

    let session = run_session(&[echo(1, "hi")], home.path())?;
    assert_eq!(session.status.code(), Some(0), "{:?}", session.status);

    let log = read_log(home.path())?;
    assert!(
        !log.contains("security disabled"),
        "unexpected security disabled log:\n{}",
        log
    );
    Ok(())
}

#[test]
fn nxm_sec_true_no_security_disabled_log() -> TestResult {
    // nxm_sec = true explicitly -> no security disabled log
    let home = tempfile::tempdir()?;
    write_config(home.path(), "info")?;

    // Add nxm_sec = true to the config file
    let config_file = home
        .path()
        .join(".nxm")
        .join("config")
        .join("nxm-mcpservers-std.toml");
    let mut contents = std::fs::read_to_string(&config_file)?;
    contents = format!("nxm_sec = true\n\n{}", contents);
    std::fs::write(&config_file, contents)?;

    let session = run_session(&[echo(1, "hi")], home.path())?;
    assert_eq!(session.status.code(), Some(0), "{:?}", session.status);

    let log = read_log(home.path())?;
    assert!(
        !log.contains("security disabled"),
        "unexpected security disabled log:\n{}",
        log
    );
    Ok(())
}

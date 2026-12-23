//! R1: with security on, `--transport http` refuses to start when it could not
//! validate tokens: exit 1 before `listening`, with the cause in the log.
//! The stdio transport does not use OAuth (SEC-27).

mod common;

use std::path::Path;
use std::time::Duration;

use common::auth::{JwksStub, closed_port_url, write_auth_config, write_default_http_config};
use common::http::HttpChild;
use common::{TestResult, log_path, modern, run_session};

/// Starts the HTTP transport, expects exit code 1 within 5 s, returns the log.
fn failed_start_log(home: &Path) -> Result<String, Box<dyn std::error::Error>> {
    let child = HttpChild::spawn(home, &["--transport", "http"])?;
    let output = child.wait_exit(Duration::from_secs(5))?;
    assert_eq!(output.status.code(), Some(1), "{output:?}");
    assert!(
        output.stdout.is_empty() && output.stderr.is_empty(),
        "{output:?}"
    );
    let log = std::fs::read_to_string(log_path(home))?;
    assert!(!log.contains("listening"), "the server listened:\n{log}");
    Ok(log)
}

#[test]
fn missing_auth_section_blocks_the_start() -> TestResult {
    let home = tempfile::tempdir()?;
    write_default_http_config(home.path())?;
    let log = failed_start_log(home.path())?;
    let expected = "ERROR nxm_server::startup: startup failed \
                    error=HTTP security is enabled but [auth] is not fully configured";
    assert!(log.lines().any(|l| l.ends_with(expected)), "log:\n{log}");
    Ok(())
}

#[test]
fn unreachable_jwks_blocks_the_start_without_logging_the_url() -> TestResult {
    let home = tempfile::tempdir()?;
    let url = closed_port_url()?;
    // At the default level: at `trace`, hyper-util itself logs the address it
    // fails to connect to; our error line never carries it.
    write_auth_config(home.path(), true, &url, "info")?;
    let log = failed_start_log(home.path())?;
    assert!(
        log.contains("ERROR nxm_server::startup: startup failed error=cannot download the JWKS: jwks unavailable"),
        "log:\n{log}"
    );
    let authority = url.trim_start_matches("http://").trim_end_matches("/keys");
    assert!(
        !log.contains(authority),
        "the JWKS URL is in the log:\n{log}"
    );
    Ok(())
}

#[test]
fn jwks_without_usable_keys_blocks_the_start() -> TestResult {
    let home = tempfile::tempdir()?;
    let stub = JwksStub::start(r#"{"keys":[]}"#.to_owned())?;
    write_auth_config(home.path(), true, &stub.url(), "info")?;
    let log = failed_start_log(home.path())?;
    assert!(
        log.contains(
            "ERROR nxm_server::startup: startup failed error=no usable signing key in the JWKS"
        ),
        "log:\n{log}"
    );
    assert_eq!(stub.hits(), 1, "the JWKS must be downloaded exactly once");
    Ok(())
}

#[test]
fn stdio_starts_with_the_same_configuration() -> TestResult {
    let home = tempfile::tempdir()?;
    write_default_http_config(home.path())?;
    let session = run_session(
        &[modern(1, "server/discover", serde_json::json!({}))],
        home.path(),
    )?;
    assert_eq!(session.status.code(), Some(0), "{:?}", session.status);
    assert!(session.result(1)?["supportedVersions"].is_array());
    Ok(())
}

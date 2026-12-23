//! R1–R4: startup prepares logs, configuration and working directory before
//! serving stdio; a failure exits with code 1 and leaves stdout/stderr clean.

mod common;

use std::path::Path;

use common::{TestResult, echo, modern, run_session, write_config};

const CONFIG_REL: &str = ".nxm/config/nxm-mcpservers-std.toml";
const NXMIGNORE_REL: &str = ".nxm/ignore/nxm-mcpservers-std/.nxmignore";
const LOG_REL: &str = ".nxm/logs/nxm-mcpservers-std/nxm-mcpservers-std.log";

fn read_log(home: &Path) -> Result<String, Box<dyn std::error::Error>> {
    Ok(std::fs::read_to_string(home.join(LOG_REL))?)
}

#[test]
fn first_start_creates_config_workspace_and_log() -> TestResult {
    let home = tempfile::tempdir()?;
    let session = run_session(&[echo(1, "hi")], home.path())?;

    assert_eq!(session.status.code(), Some(0), "{:?}", session.status);
    assert!(session.result(1).is_ok());

    let home = home.path();
    assert!(home.join(CONFIG_REL).is_file(), "config file not created");
    assert!(home.join(NXMIGNORE_REL).is_file(), ".nxmignore not created");
    let log = read_log(home)?;
    let expected = format!(
        " INFO nxm_server::startup: server started version=\"{}\"",
        env!("CARGO_PKG_VERSION")
    );
    assert!(
        log.contains(&expected),
        "missing {expected:?} in log:\n{log}"
    );
    Ok(())
}

#[test]
fn log_level_comes_from_config() -> TestResult {
    for (level, expect_debug) in [("debug", true), ("info", false)] {
        let home = tempfile::tempdir()?;
        write_config(home.path(), level)?;

        let session = run_session(&[echo(1, "ping")], home.path())?;
        assert_eq!(session.status.code(), Some(0), "{:?}", session.status);

        let log = read_log(home.path())?;
        // The event is emitted inside rmcp's `serve_inner` span, so the line is
        // prefixed with the span name (`DEBUG serve_inner: nxm_server::echo: ...`);
        // check level and target separately instead of one literal prefix.
        let has_debug = log
            .lines()
            .any(|line| line.contains("DEBUG") && line.contains("nxm_server::echo"));
        assert_eq!(
            has_debug, expect_debug,
            "level={level}: unexpected DEBUG presence in log:\n{log}"
        );
    }
    Ok(())
}

#[test]
fn invalid_config_is_logged_and_exits_1() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config(home.path(), "verbose")?;
    let config_path = home.path().join(CONFIG_REL);
    let before = std::fs::read(&config_path)?;

    let session = run_session(&[], home.path())?;

    assert_eq!(session.status.code(), Some(1), "{:?}", session.status);
    assert!(
        session.stdout_lines.is_empty(),
        "{:?}",
        session.stdout_lines
    );
    assert!(
        session.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&session.stderr)
    );
    assert_eq!(
        std::fs::read(&config_path)?,
        before,
        "config file was modified"
    );

    let log = read_log(home.path())?;
    assert!(
        log.contains("ERROR nxm_server::startup"),
        "missing ERROR line in log:\n{log}"
    );
    assert!(
        log.contains("logging.level"),
        "missing field name in log:\n{log}"
    );
    assert!(
        !log.contains("verbose"),
        "log leaks the rejected value:\n{log}"
    );
    Ok(())
}

#[test]
fn stdout_stays_protocol_only_with_trace_logs() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config(home.path(), "trace")?;

    let lines = vec![
        modern(1, "server/discover", serde_json::json!({})),
        modern(2, "tools/list", serde_json::json!({})),
        echo(3, "trace check"),
    ];
    let session = run_session(&lines, home.path())?;

    assert_eq!(session.status.code(), Some(0), "{:?}", session.status);
    assert!(
        session.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&session.stderr)
    );
    assert_eq!(session.stdout_lines.len(), 3, "{:?}", session.stdout_lines);
    for line in &session.stdout_lines {
        let value: serde_json::Value = serde_json::from_str(line)?;
        assert_eq!(value["jsonrpc"], "2.0", "not a JSON-RPC 2.0 line: {line}");
        assert!(
            value
                .get("id")
                .and_then(serde_json::Value::as_u64)
                .is_some()
        );
    }
    Ok(())
}

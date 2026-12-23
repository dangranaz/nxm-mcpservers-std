//! R1–R4: the log level follows the configuration file while the server runs,
//! without a restart; an invalid change keeps the level and the server serving.

mod common;

use std::time::Duration;

use common::{LiveSession, TestResult, echo, write_config};

const CONFIG_REL: &str = ".nxm/config/nxm-mcpservers-std.toml";

/// Number of `DEBUG` lines of the `echo` tool in the log. The event is emitted
/// inside rmcp's `serve_inner` span, so the line is prefixed with the span name
/// (`DEBUG serve_inner: nxm_server::echo: …`); level and target are checked
/// separately instead of one literal prefix.
fn debug_echo_lines(log: &str) -> usize {
    log.lines()
        .filter(|line| line.contains("DEBUG") && line.contains("nxm_server::echo"))
        .count()
}

#[test]
fn raising_the_level_applies_without_restart() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config(home.path(), "info")?;
    let mut session = LiveSession::start(home.path())?;

    session.send(&echo(1, "before"))?;
    assert!(session.response(1)?.get("result").is_some());
    let log = session.read_log()?;
    assert_eq!(debug_echo_lines(&log), 0, "info must not log DEBUG:\n{log}");

    write_config(home.path(), "debug")?;
    session.wait_log("log level changed level=\"debug\"")?;

    session.send(&echo(2, "after"))?;
    assert!(session.response(2)?.get("result").is_some());
    // The DEBUG event is written synchronously to the file before the response
    // is sent, so once the response arrived the log is already up to date.
    let log = session.read_log()?;
    assert!(
        debug_echo_lines(&log) > 0,
        "debug must log DEBUG after the change:\n{log}"
    );

    let shutdown = session.shutdown()?;
    assert_eq!(shutdown.status.code(), Some(0), "{:?}", shutdown.status);
    Ok(())
}

#[test]
fn lowering_the_level_applies_without_restart() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config(home.path(), "debug")?;
    let mut session = LiveSession::start(home.path())?;

    session.send(&echo(1, "verbose"))?;
    assert!(session.response(1)?.get("result").is_some());
    let before = debug_echo_lines(&session.read_log()?);
    assert!(before > 0, "debug must log DEBUG:\n{}", session.read_log()?);

    write_config(home.path(), "info")?;
    session.wait_log("log level changed level=\"info\"")?;

    session.send(&echo(2, "quiet"))?;
    assert!(session.response(2)?.get("result").is_some());
    let log = session.read_log()?;
    let after = debug_echo_lines(&log);
    assert_eq!(after, before, "info must not add DEBUG lines:\n{log}");

    let shutdown = session.shutdown()?;
    assert_eq!(shutdown.status.code(), Some(0), "{:?}", shutdown.status);
    Ok(())
}

#[test]
fn invalid_change_keeps_level_and_keeps_serving() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config(home.path(), "info")?;
    let config_path = home.path().join(CONFIG_REL);
    let mut session = LiveSession::start(home.path())?;

    // Prove the server is up and serving with `info` before touching the file.
    session.send(&echo(1, "up"))?;
    assert!(session.response(1)?.get("result").is_some());
    assert_eq!(
        debug_echo_lines(&session.read_log()?),
        0,
        "info must not log DEBUG:\n{}",
        session.read_log()?
    );

    write_config(home.path(), "verbose")?; // not a valid level
    let written = std::fs::read(&config_path)?;
    session.wait_log("WARN nxm_config::watch")?;

    session.send(&echo(2, "still alive"))?;
    assert!(session.response(2)?.get("result").is_some());

    let log = session.read_log()?;
    assert_eq!(
        debug_echo_lines(&log),
        0,
        "the level must stay info after an invalid change:\n{log}"
    );
    assert_eq!(
        std::fs::read(&config_path)?,
        written,
        "the server modified the configuration file"
    );

    let shutdown = session.shutdown()?;
    assert_eq!(shutdown.status.code(), Some(0), "{:?}", shutdown.status);
    Ok(())
}

#[test]
fn shutdown_is_clean_with_watcher_running() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config(home.path(), "info")?;
    let mut session = LiveSession::start(home.path())?;

    session.send(&echo(1, "one"))?;
    assert!(session.response(1)?.get("result").is_some());
    // Make the watcher and the notification thread do real work before EOF.
    write_config(home.path(), "debug")?;
    session.wait_log("log level changed level=\"debug\"")?;
    session.send(&echo(2, "two"))?;
    assert!(session.response(2)?.get("result").is_some());

    let shutdown = session.shutdown()?;
    assert_eq!(shutdown.status.code(), Some(0), "{:?}", shutdown.status);
    assert!(
        shutdown.elapsed <= Duration::from_secs(5),
        "exit after EOF took {:?}",
        shutdown.elapsed
    );
    assert!(
        shutdown.stderr.is_empty(),
        "{}",
        String::from_utf8_lossy(&shutdown.stderr)
    );
    for line in &shutdown.stdout_lines {
        let value: serde_json::Value = serde_json::from_str(line)?;
        assert_eq!(value["jsonrpc"], "2.0", "not a JSON-RPC 2.0 line: {line}");
        assert!(
            value
                .get("id")
                .and_then(serde_json::Value::as_u64)
                .is_some(),
            "stdout line without id: {line}"
        );
    }
    Ok(())
}

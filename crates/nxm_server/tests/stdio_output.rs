//! R7: on stdio, stdout carries only JSON-RPC 2.0 and stderr stays empty.

mod common;

use common::{TestResult, echo, modern, run_session};
use serde_json::Value;

#[test]
fn stdout_is_only_json_rpc() -> TestResult {
    let home = tempfile::tempdir()?;
    let session = run_session(
        &[
            modern(1, "server/discover", serde_json::json!({})),
            modern(2, "tools/list", serde_json::json!({})),
            echo(3, "ciao"),
            echo(4, ""),
        ],
        home.path(),
    )?;

    assert_eq!(session.stdout_lines.len(), 4, "{:?}", session.stdout_lines);
    for line in &session.stdout_lines {
        let value: Value = serde_json::from_str(line)?;
        assert_eq!(value["jsonrpc"], "2.0", "{line}");
        assert!(
            value.get("result").is_some() || value.get("error").is_some(),
            "{line}"
        );
    }
    assert!(
        session.stderr.is_empty(),
        "stderr: {}",
        String::from_utf8_lossy(&session.stderr)
    );
    Ok(())
}

//! R8: an oversized line is refused, a malformed line is skipped, the session goes on.

mod common;

use common::{TestResult, echo, modern, run_session};
use nxm_server::MAX_LINE_BYTES;

#[test]
fn oversized_and_malformed_lines_do_not_stop_the_session() -> TestResult {
    let oversized = echo(1, &"x".repeat(MAX_LINE_BYTES + 1));
    assert!(oversized.len() > MAX_LINE_BYTES);

    let home = tempfile::tempdir()?;
    let session = run_session(
        &[
            oversized,
            modern(2, "tools/list", serde_json::json!({})),
            "{not valid json".to_owned(),
            echo(3, "still alive"),
        ],
        home.path(),
    )?;

    assert_eq!(
        session.response(1)?["error"]["code"],
        -32600,
        "oversized line must be refused"
    );
    assert!(session.result(2)?["tools"].is_array());
    assert_eq!(session.result(3)?["content"][0]["text"], "still alive");
    assert!(session.status.success(), "{:?}", session.status);
    Ok(())
}

//! R6: a legacy client (`initialize`, 2025-11-25) is still served.

mod common;

use common::{TestResult, run_session};

#[test]
fn legacy_initialize_still_works() -> TestResult {
    let home = tempfile::tempdir()?;
    let session = run_session(
        &[
            serde_json::json!({ "jsonrpc": "2.0", "id": 1, "method": "initialize", "params": {
            "protocolVersion": "2025-11-25", "capabilities": {},
            "clientInfo": { "name": "legacy-client", "version": "0.0.0" } } })
            .to_string(),
            serde_json::json!({ "jsonrpc": "2.0", "method": "notifications/initialized" })
                .to_string(),
            serde_json::json!({ "jsonrpc": "2.0", "id": 2, "method": "tools/call",
            "params": { "name": "echo", "arguments": { "message": "legacy" } } })
            .to_string(),
        ],
        home.path(),
    )?;

    let init = session.result(1)?;
    assert_eq!(init["protocolVersion"], "2025-11-25", "{init}");
    assert_eq!(init["serverInfo"]["name"], "nxm-mcpservers-std", "{init}");
    let call = session.result(2)?;
    assert_eq!(call["content"][0]["text"], "legacy", "{call}");
    Ok(())
}

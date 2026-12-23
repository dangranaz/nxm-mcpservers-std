//! R1, R5: `server/discover` and protocol version negotiation.

mod common;

use common::{TestResult, modern, run_session};

#[test]
fn discover_reports_versions_and_server_info() -> TestResult {
    let home = tempfile::tempdir()?;
    let session = run_session(
        &[modern(1, "server/discover", serde_json::json!({}))],
        home.path(),
    )?;
    let result = session.result(1)?;

    let versions = result["supportedVersions"]
        .as_array()
        .ok_or("supportedVersions is not an array")?;
    assert!(versions.iter().any(|v| v == "2026-07-28"), "{result}");
    assert!(result["capabilities"]["tools"].is_object(), "{result}");
    let info = &result["_meta"]["io.modelcontextprotocol/serverInfo"];
    assert_eq!(info["name"], "nxm-mcpservers-std", "{result}");
    assert_eq!(info["version"], env!("CARGO_PKG_VERSION"), "{result}");
    Ok(())
}

#[test]
fn unknown_version_is_rejected() -> TestResult {
    let mut request: serde_json::Value =
        serde_json::from_str(&modern(1, "tools/list", serde_json::json!({})))?;
    request["params"]["_meta"]["io.modelcontextprotocol/protocolVersion"] =
        serde_json::json!("1900-01-01");
    let home = tempfile::tempdir()?;
    let session = run_session(&[request.to_string()], home.path())?;
    let error = &session.response(1)?["error"];

    assert_eq!(error["code"], -32022, "{error}");
    let supported = error["data"]["supported"]
        .as_array()
        .ok_or("data.supported is not an array")?;
    assert!(supported.iter().any(|v| v == "2026-07-28"), "{error}");
    Ok(())
}

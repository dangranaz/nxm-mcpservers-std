//! R1: `--transport http` serves MCP over Streamable HTTP: discover 200, echo,
//! legacy initialize; no session id; empty stdout and stderr.

mod common;

use common::http::{HttpChild, modern_headers, request};
use common::{TestResult, log_path, modern, write_config_with_bind};

#[test]
fn http_transport_serves_modern_and_legacy_clients() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config_with_bind(home.path(), "info", "127.0.0.1:0")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;
    let host = addr.to_string();

    let log = std::fs::read_to_string(log_path(home.path()))?;
    assert!(
        log.contains("INFO nxm_server::http: listening addr=127.0.0.1:"),
        "log:\n{log}"
    );

    // discover: 200, JSON, supportedVersions 2026-07-28, serverInfo nxm-mcpservers-std.
    let body = modern(1, "server/discover", serde_json::json!({}));
    let response = request(
        addr,
        "POST",
        "/mcp",
        &modern_headers(&host, "server/discover", None),
        body.as_bytes(),
    )?;
    assert_eq!(response.status, 200, "{:?}", response);
    assert!(
        response
            .content_type()
            .is_some_and(|ct| ct.contains("application/json")),
        "content-type: {:?}",
        response.content_type()
    );
    assert!(
        response.header("mcp-session-id").is_none(),
        "headers: {:?}",
        response.headers
    );
    let result = response.json()?;
    let result = result.get("result").ok_or("no result")?;
    let versions = result["supportedVersions"]
        .as_array()
        .ok_or("supportedVersions is not an array")?;
    assert!(versions.iter().any(|v| v == "2026-07-28"), "{result}");
    let info = &result["_meta"]["io.modelcontextprotocol/serverInfo"];
    assert_eq!(info["name"], "nxm-mcpservers-std", "{result}");

    // echo: 200 with the message back.
    let body = modern(
        2,
        "tools/call",
        serde_json::json!({ "name": "echo", "arguments": { "message": "ciao" } }),
    );
    let response = request(
        addr,
        "POST",
        "/mcp",
        &modern_headers(&host, "tools/call", Some("echo")),
        body.as_bytes(),
    )?;
    assert_eq!(response.status, 200, "{:?}", response);
    let result = response.json()?;
    let result = result.get("result").ok_or("no result")?;
    assert_eq!(result["content"][0]["text"], "ciao", "{result}");

    // legacy initialize (no MCP-Protocol-Version, no Mcp-Method/Mcp-Name): 200.
    let body = serde_json::json!({ "jsonrpc": "2.0", "id": 3, "method": "initialize", "params": {
        "protocolVersion": "2025-11-25", "capabilities": {},
        "clientInfo": { "name": "legacy-client", "version": "0.0.0" } } })
    .to_string();
    let legacy_headers = vec![
        ("Host".to_owned(), host.clone()),
        ("Content-Type".to_owned(), "application/json".to_owned()),
        (
            "Accept".to_owned(),
            "application/json, text/event-stream".to_owned(),
        ),
    ];
    let response = request(addr, "POST", "/mcp", &legacy_headers, body.as_bytes())?;
    assert_eq!(response.status, 200, "{:?}", response);
    let result = response.json()?;
    assert_eq!(
        result["result"]["protocolVersion"], "2025-11-25",
        "{result}"
    );

    let output = child.finish(true)?;
    assert!(
        output.stdout.is_empty(),
        "stdout: {}",
        String::from_utf8_lossy(&output.stdout)
    );
    assert!(
        output.stderr.is_empty(),
        "stderr: {}",
        String::from_utf8_lossy(&output.stderr)
    );
    Ok(())
}

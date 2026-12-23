use nxm_auth::ResourceServer;
use serde_json::json;

#[test]
fn test_metadata_json_with_scopes() -> Result<(), Box<dyn std::error::Error>> {
    let server = ResourceServer::new(
        "https://mcp.example.com/mcp",
        "https://AS.Example.com",
        &["mcp:tools".to_string(), "mcp:read".to_string()],
    )?;

    let metadata = server.metadata_json();
    let expected = json!({
        "resource": "https://mcp.example.com/mcp",
        "authorization_servers": ["https://AS.Example.com"],
        "scopes_supported": ["mcp:tools", "mcp:read"],
        "bearer_methods_supported": ["header"]
    });
    assert_eq!(metadata, expected);
    Ok(())
}

#[test]
fn test_metadata_json_without_scopes() -> Result<(), Box<dyn std::error::Error>> {
    let server = ResourceServer::new("https://mcp.example.com/mcp", "https://as.example.com", &[])?;

    let metadata = server.metadata_json();
    let expected = json!({
        "resource": "https://mcp.example.com/mcp",
        "authorization_servers": ["https://as.example.com"],
        "bearer_methods_supported": ["header"]
    });
    // scopes_supported deve essere omesso quando vuoto
    assert!(
        metadata
            .as_object()
            .map(|o| !o.contains_key("scopes_supported"))
            .unwrap_or(false)
    );
    assert_eq!(metadata, expected);
    Ok(())
}

#[test]
fn test_metadata_json_preserves_issuer_case() -> Result<(), Box<dyn std::error::Error>> {
    let server = ResourceServer::new("https://mcp.example.com/mcp", "https://AS.Example.com", &[])?;

    let metadata = server.metadata_json();
    assert_eq!(
        metadata["authorization_servers"][0]
            .as_str()
            .unwrap_or_default(),
        "https://AS.Example.com"
    );
    Ok(())
}

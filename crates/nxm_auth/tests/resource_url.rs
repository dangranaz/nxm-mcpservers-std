use nxm_auth::{ResourceError, ResourceServer};

#[test]
fn test_new_valid_urls() -> Result<(), Box<dyn std::error::Error>> {
    // https://mcp.example.com/mcp → https://mcp.example.com/.well-known/oauth-protected-resource/mcp
    let server = ResourceServer::new("https://mcp.example.com/mcp", "https://as.example.com", &[])?;
    assert_eq!(
        server.metadata_url(),
        "https://mcp.example.com/.well-known/oauth-protected-resource/mcp"
    );
    assert_eq!(
        server.metadata_path(),
        "/.well-known/oauth-protected-resource/mcp"
    );

    // https://mcp.example.com → …/.well-known/oauth-protected-resource
    let server = ResourceServer::new("https://mcp.example.com", "https://as.example.com", &[])?;
    assert_eq!(
        server.metadata_url(),
        "https://mcp.example.com/.well-known/oauth-protected-resource"
    );
    assert_eq!(
        server.metadata_path(),
        "/.well-known/oauth-protected-resource"
    );

    // https://mcp.example.com/ → …/.well-known/oauth-protected-resource
    let server = ResourceServer::new("https://mcp.example.com/", "https://as.example.com", &[])?;
    assert_eq!(
        server.metadata_url(),
        "https://mcp.example.com/.well-known/oauth-protected-resource"
    );
    assert_eq!(
        server.metadata_path(),
        "/.well-known/oauth-protected-resource"
    );

    // http://127.0.0.1:8080/mcp → http://127.0.0.1:8080/.well-known/oauth-protected-resource/mcp
    let server = ResourceServer::new("http://127.0.0.1:8080/mcp", "https://as.example.com", &[])?;
    assert_eq!(
        server.metadata_url(),
        "http://127.0.0.1:8080/.well-known/oauth-protected-resource/mcp"
    );
    assert_eq!(
        server.metadata_path(),
        "/.well-known/oauth-protected-resource/mcp"
    );

    // https://mcp.example.com/public/mcp/ → …/oauth-protected-resource/public/mcp/
    let server = ResourceServer::new(
        "https://mcp.example.com/public/mcp/",
        "https://as.example.com",
        &[],
    )?;
    assert_eq!(
        server.metadata_url(),
        "https://mcp.example.com/.well-known/oauth-protected-resource/public/mcp/"
    );
    assert_eq!(
        server.metadata_path(),
        "/.well-known/oauth-protected-resource/public/mcp/"
    );

    // https://MCP.Example.com/mcp → host in minuscolo
    let server = ResourceServer::new("https://MCP.Example.com/mcp", "https://as.example.com", &[])?;
    assert_eq!(
        server.metadata_url(),
        "https://mcp.example.com/.well-known/oauth-protected-resource/mcp"
    );
    assert_eq!(
        server.metadata_path(),
        "/.well-known/oauth-protected-resource/mcp"
    );

    // …/a%20b → percorso conservato codificato
    let server = ResourceServer::new(
        "https://mcp.example.com/a%20b",
        "https://as.example.com",
        &[],
    )?;
    assert_eq!(
        server.metadata_url(),
        "https://mcp.example.com/.well-known/oauth-protected-resource/a%20b"
    );
    assert_eq!(
        server.metadata_path(),
        "/.well-known/oauth-protected-resource/a%20b"
    );
    Ok(())
}

#[test]
fn test_new_invalid_urls() {
    // ftp://…
    assert!(matches!(
        ResourceServer::new("ftp://example.com/mcp", "https://as.example.com", &[]),
        Err(ResourceError::InvalidResource)
    ));

    // https://u:p@h/mcp (credenziali)
    assert!(matches!(
        ResourceServer::new("https://user:pass@host/mcp", "https://as.example.com", &[]),
        Err(ResourceError::InvalidResource)
    ));

    // https://:p@h/mcp (solo password)
    assert!(matches!(
        ResourceServer::new("https://:pass@host/mcp", "https://as.example.com", &[]),
        Err(ResourceError::InvalidResource)
    ));

    // …/mcp?x=1 (query)
    assert!(matches!(
        ResourceServer::new("https://example.com/mcp?x=1", "https://as.example.com", &[]),
        Err(ResourceError::InvalidResource)
    ));

    // …/mcp#f (frammento)
    assert!(matches!(
        ResourceServer::new("https://example.com/mcp#f", "https://as.example.com", &[]),
        Err(ResourceError::InvalidResource)
    ));

    // URL relativo
    assert!(matches!(
        ResourceServer::new("/mcp", "https://as.example.com", &[]),
        Err(ResourceError::InvalidResource)
    ));

    // URL relativo senza schema
    assert!(matches!(
        ResourceServer::new("example.com/mcp", "https://as.example.com", &[]),
        Err(ResourceError::InvalidResource)
    ));
}

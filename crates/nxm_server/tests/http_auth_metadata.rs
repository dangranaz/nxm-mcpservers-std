//! R2: with security on, the Protected Resource Metadata (RFC 9728) is
//! served without a token, only on GET, with the Origin/Host checks.

mod common;

use std::net::SocketAddr;

use common::TestResult;
use common::auth::{JwksStub, METADATA_PATH, write_auth_config};
use common::http::{HttpChild, HttpResponse, request};
use common::jwt::{AUDIENCE, ISSUER, SCOPE, jwks_json};
use serde_json::json;

/// A running secured server and the JWKS stub it downloaded from.
struct Secured {
    child: HttpChild,
    addr: SocketAddr,
    _stub: JwksStub,
    _home: tempfile::TempDir,
}

fn start() -> Result<Secured, Box<dyn std::error::Error>> {
    let home = tempfile::tempdir()?;
    let stub = JwksStub::start(jwks_json()?)?;
    write_auth_config(home.path(), true, &stub.url(), "info")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let addr = child.addr()?;
    Ok(Secured {
        child,
        addr,
        _stub: stub,
        _home: home,
    })
}

fn get(
    addr: SocketAddr,
    extra: &[(&str, &str)],
    method: &str,
) -> Result<HttpResponse, Box<dyn std::error::Error>> {
    let mut headers = vec![("Host".to_owned(), addr.to_string())];
    for (name, value) in extra {
        headers.retain(|(n, _)| !n.eq_ignore_ascii_case(name));
        headers.push(((*name).to_owned(), (*value).to_owned()));
    }
    request(addr, method, METADATA_PATH, &headers, b"")
}

#[test]
fn metadata_document_is_served_without_a_token() -> TestResult {
    let server = start()?;
    let response = get(server.addr, &[], "GET")?;
    assert_eq!(response.status, 200, "{response:?}");
    assert_eq!(response.content_type(), Some("application/json"));
    assert_eq!(response.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(response.header("cache-control"), Some("no-store"));
    let expected = json!({
        "resource": AUDIENCE,
        "authorization_servers": [ISSUER],
        "scopes_supported": [SCOPE],
        "bearer_methods_supported": ["header"],
    });
    assert_eq!(response.json()?, expected);
    server.child.finish(true)?;
    Ok(())
}

#[test]
fn metadata_route_checks_method_origin_and_host() -> TestResult {
    let server = start()?;
    let addr = server.addr;
    assert_eq!(get(addr, &[], "POST")?.status, 405);
    assert_eq!(
        get(addr, &[("Origin", "http://evil.example")], "GET")?.status,
        403
    );
    assert_eq!(
        get(addr, &[("Origin", "http://localhost:")], "GET")?.status,
        403
    );
    assert_eq!(get(addr, &[("Host", "evil.example")], "GET")?.status, 403);
    assert_eq!(
        get(addr, &[("Origin", "http://localhost:3000")], "GET")?.status,
        200
    );
    assert_eq!(get(addr, &[("Host", "localhost")], "GET")?.status, 200);
    assert_eq!(get(addr, &[("Host", "[::1]:8080")], "GET")?.status, 200);
    // The token check covers `/mcp` only: any other path is a plain 404.
    let headers = vec![("Host".to_owned(), addr.to_string())];
    assert_eq!(request(addr, "POST", "/other", &headers, b"")?.status, 404);
    server.child.finish(true)?;
    Ok(())
}

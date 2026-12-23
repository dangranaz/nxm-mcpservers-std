use nxm_config::Config;

#[test]
fn defaults_match_documented_values() {
    let config = Config::default();

    assert_eq!(config.server.name, "nxm-mcpservers-std");
    assert_eq!(config.workspace.dir, "~/.nxm/ignore/nxm-mcpservers-std");
    assert_eq!(config.http.bind, "127.0.0.1:8080");
    assert_eq!(config.logging.level, "info");
    assert!(config.nxm_sec);
    assert!(config.security_enabled());
}

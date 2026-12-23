use std::error::Error;

use nxm_config::{Config, ConfigError};

#[test]
fn missing_sections_use_defaults() -> Result<(), Box<dyn Error>> {
    let source = "[server]\nname = \"nxm-mcpservers-std\"\n";

    let parsed = source.parse::<Config>()?;

    assert_eq!(parsed, Config::default());
    Ok(())
}

#[test]
fn unknown_field_is_rejected() {
    let cases = [
        "[server]\nname = \"nxm-mcpservers-std\"\nunexpected = true",
        "[workspace]\ndir = \"~/.nxm/ignore/nxm-mcpservers-std\"\nunexpected = true",
        "[http]\nbind = \"127.0.0.1:8080\"\nunexpected = true",
        "[logging]\nlevel = \"info\"\nunexpected = true",
        "[auth]\nunexpected = true",
    ];

    for source in cases {
        let result = source.parse::<Config>();
        assert!(
            matches!(result, Err(ConfigError::InvalidToml(_))),
            "unknown field was accepted: {source}"
        );
    }
}

#[test]
fn unknown_top_level_section_is_rejected() {
    // Unknown top-level section [bogus] should be rejected
    let source = "[bogus]\nx = 1";
    let result = source.parse::<Config>();
    assert!(
        matches!(result, Err(ConfigError::InvalidToml(_))),
        "unknown top-level section was accepted: {source}"
    );
}

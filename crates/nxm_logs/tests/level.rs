//! R4, R5: runtime level changes and invalid levels.

mod common;

use common::{TestResult, emit_and_read, open};
use nxm_logs::{LogError, LogManager};

#[test]
fn set_level_changes_filter_at_runtime() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;
    assert_eq!(manager.level(), "info");

    let before = emit_and_read(&manager, || {
        tracing::debug!(target: "probe::mod", "hidden at info");
    })?;
    assert!(!before.contains("hidden at info"), "{before:?}");

    manager.set_level("debug")?;
    assert_eq!(manager.level(), "debug");
    let after = emit_and_read(&manager, || {
        tracing::debug!(target: "probe::mod", "shown at debug");
    })?;
    assert!(
        after.contains("DEBUG probe::mod: shown at debug"),
        "{after:?}"
    );
    Ok(())
}

#[test]
fn level_change_applies_to_existing_dispatch() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "warn")?;
    let dispatch = manager.dispatch();

    manager.set_level("info")?;
    tracing::dispatcher::with_default(&dispatch, || {
        tracing::info!(target: "probe::mod", "after change");
    });

    let content = std::fs::read_to_string(manager.log_path())?;
    assert!(content.contains("after change"), "{content:?}");
    Ok(())
}

#[test]
fn invalid_level_is_rejected() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;

    assert!(matches!(
        manager.set_level("verbose"),
        Err(LogError::InvalidLevel)
    ));
    assert_eq!(manager.level(), "info");
    assert!(matches!(
        manager.set_level("INFO"),
        Err(LogError::InvalidLevel)
    ));

    let other = tempfile::tempdir()?;
    assert!(matches!(
        open(other.path(), "verbose"),
        Err(LogError::InvalidLevel)
    ));
    assert!(
        !other.path().join("test.log").exists(),
        "invalid level must not create the file"
    );
    Ok(())
}

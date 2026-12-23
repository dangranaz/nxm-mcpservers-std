//! R1, R6: events reach the file immediately; existing content is kept.

mod common;

use common::{TestResult, emit_and_read, open};

#[test]
fn event_is_written_immediately() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(&dir.path().join("logs"), "info")?;

    let content = emit_and_read(&manager, || {
        tracing::info!(target: "probe::mod", "first event");
    })?;

    assert!(
        content.contains(" INFO probe::mod: first event"),
        "{content:?}"
    );
    Ok(())
}

#[test]
fn existing_file_is_appended_not_truncated() -> TestResult {
    let dir = tempfile::tempdir()?;
    std::fs::write(dir.path().join("test.log"), "previous line\n")?;
    let manager = open(dir.path(), "info")?;

    let content = emit_and_read(&manager, || {
        tracing::info!(target: "probe::mod", "new event");
    })?;

    let mut lines = content.lines();
    assert_eq!(lines.next(), Some("previous line"), "{content:?}");
    assert!(
        lines
            .next()
            .is_some_and(|l| l.ends_with("probe::mod: new event")),
        "{content:?}"
    );
    assert_eq!(lines.next(), None, "{content:?}");
    Ok(())
}

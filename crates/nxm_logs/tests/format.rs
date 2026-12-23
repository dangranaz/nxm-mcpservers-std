//! R2, R3: one human-readable line per event.

mod common;

use common::{TestResult, emit_and_read, open, starts_with_timestamp};

#[test]
fn line_is_human_readable() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;

    let content = emit_and_read(&manager, || {
        tracing::info!(target: "probe::mod", key = "value", n = 3, "hello world");
    })?;

    let line = content.lines().next().unwrap_or_default();
    assert!(starts_with_timestamp(line), "timestamp: {line:?}");
    assert!(
        line.ends_with(" INFO probe::mod: hello world key=\"value\" n=3"),
        "level, target, message, fields: {line:?}"
    );
    assert!(
        !content.contains('\u{1b}'),
        "no ANSI escape codes: {content:?}"
    );
    Ok(())
}

#[test]
fn one_line_per_event() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;

    let content = emit_and_read(&manager, || {
        for n in 0..5 {
            tracing::info!(target: "probe::mod", n, "event");
        }
    })?;

    let lines: Vec<&str> = content.lines().collect();
    assert_eq!(lines.len(), 5, "{content:?}");
    assert!(
        lines.iter().all(|l| starts_with_timestamp(l)),
        "{content:?}"
    );
    Ok(())
}

//! R1-R7: size-based rotation with retention of the rotated files.

mod common;

use std::os::unix::fs::PermissionsExt;
use std::path::Path;

use common::TestResult;
use nxm_logs::{DEFAULT_MAX_FILE_BYTES, DEFAULT_MAX_FILES, FileLogManager, LogError, LogSettings};

fn rotation_settings(dir: &Path, max_file_bytes: u64, max_files: u32) -> LogSettings {
    let mut settings = LogSettings::new(dir, "test.log", "info");
    settings.max_file_bytes = max_file_bytes;
    settings.max_files = max_files;
    settings
}

fn emit_event(manager: &FileLogManager, message: &str) {
    tracing::dispatcher::with_default(&manager.dispatch(), || {
        tracing::info!(target: "probe::mod", "{message}");
    });
}

/// Checks every line of every rotated file plus the current one: each line
/// must be a complete log line. A line split across a rotation boundary shows
/// up here as a fragment without the full `probe::mod: event NN` marker or not
/// starting with a timestamp digit.
fn assert_all_lines_whole(dir: &Path) -> std::io::Result<()> {
    for name in ["test.log.2", "test.log.1", "test.log"] {
        let path = dir.join(name);
        if !path.exists() {
            continue;
        }
        let content = std::fs::read_to_string(&path)?;
        for line in content.lines() {
            assert!(
                line.starts_with(|c: char| c.is_ascii_digit()),
                "line in {name} does not start with a timestamp: {line:?}"
            );
            assert!(
                line.contains("probe::mod: event "),
                "line in {name} is not a complete event line: {line:?}"
            );
        }
    }
    Ok(())
}

/// Reads `test.log.2`, `test.log.1`, `test.log` in that order, skipping the
/// files that do not exist: the chronological order of the events.
fn concatenated_log(dir: &Path) -> std::io::Result<String> {
    let mut content = String::new();
    for name in ["test.log.2", "test.log.1", "test.log"] {
        let path = dir.join(name);
        if path.exists() {
            content.push_str(&std::fs::read_to_string(path)?);
        }
    }
    Ok(content)
}

#[test]
fn rotates_when_size_exceeded() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = FileLogManager::open(&rotation_settings(dir.path(), 200, 5))?;

    for i in 0..30 {
        emit_event(
            &manager,
            &format!("event {i:02} padding padding padding padding"),
        );
    }

    let current = dir.path().join("test.log");
    let size = std::fs::metadata(&current)?.len();
    assert!(size <= 200, "current file is {size} bytes, expected <= 200");
    assert!(
        dir.path().join("test.log.1").exists(),
        "expected a rotated file"
    );
    Ok(())
}

#[test]
fn keeps_at_most_max_files() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = FileLogManager::open(&rotation_settings(dir.path(), 100, 2))?;

    for i in 0..10 {
        emit_event(&manager, &format!("event {i:02} padding padding padding"));
    }

    assert!(dir.path().join("test.log").exists());
    assert!(dir.path().join("test.log.1").exists());
    assert!(dir.path().join("test.log.2").exists());
    assert!(
        !dir.path().join("test.log.3").exists(),
        "more than max_files rotated files kept"
    );
    Ok(())
}

#[test]
fn no_line_lost_or_split_across_files() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = FileLogManager::open(&rotation_settings(dir.path(), 200, 2))?;

    for i in 0..6 {
        emit_event(&manager, &format!("event {i:02}"));
    }

    assert_all_lines_whole(dir.path())?;

    let combined = concatenated_log(dir.path())?;
    let lines: Vec<&str> = combined.lines().collect();
    assert_eq!(lines.len(), 6, "expected 6 lines, got: {combined:?}");
    for (i, line) in lines.iter().enumerate() {
        assert!(
            line.contains(&format!("event {i:02}")),
            "line {i} out of order or mangled: {line:?}"
        );
    }
    Ok(())
}

#[test]
fn rotated_file_is_0600() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = FileLogManager::open(&rotation_settings(dir.path(), 100, 2))?;

    for i in 0..4 {
        emit_event(&manager, &format!("event {i:02} padding padding padding"));
    }

    let mode = std::fs::metadata(dir.path().join("test.log.1"))?
        .permissions()
        .mode()
        & 0o777;
    assert_eq!(mode, 0o600, "rotated file mode is {mode:o}");
    Ok(())
}

#[test]
fn oversized_line_is_written_whole() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = FileLogManager::open(&rotation_settings(dir.path(), 10, 2))?;

    let long = "x".repeat(500);
    emit_event(&manager, &long);

    let content = std::fs::read_to_string(dir.path().join("test.log"))?;
    assert_eq!(
        content.matches('\n').count(),
        1,
        "expected exactly one line"
    );
    assert!(content.contains(&long), "oversized line was truncated");
    Ok(())
}

#[test]
fn invalid_rotation_settings_are_rejected() -> TestResult {
    let dir = tempfile::tempdir()?;

    let mut no_bytes = LogSettings::new(dir.path().join("a"), "a.log", "info");
    no_bytes.max_file_bytes = 0;
    assert!(matches!(
        FileLogManager::open(&no_bytes),
        Err(LogError::InvalidRotation)
    ));

    let mut no_files = LogSettings::new(dir.path().join("b"), "b.log", "info");
    no_files.max_files = 0;
    assert!(matches!(
        FileLogManager::open(&no_files),
        Err(LogError::InvalidRotation)
    ));

    let defaults = LogSettings::new(dir.path().join("c"), "c.log", "info");
    assert_eq!(defaults.max_file_bytes, DEFAULT_MAX_FILE_BYTES);
    assert_eq!(defaults.max_files, DEFAULT_MAX_FILES);
    assert_eq!(DEFAULT_MAX_FILE_BYTES, 10 * 1024 * 1024);
    assert_eq!(DEFAULT_MAX_FILES, 5);
    Ok(())
}

#[test]
fn rotation_failure_keeps_writing() -> TestResult {
    let dir = tempfile::tempdir()?;
    let logs = dir.path().join("logs");
    let manager = FileLogManager::open(&rotation_settings(&logs, 100, 2))?;

    emit_event(&manager, "before rotation");

    std::fs::set_permissions(&logs, std::fs::Permissions::from_mode(0o500))?;
    // Where read-only directories are not enforced (e.g. running as root),
    // rotation cannot be made to fail: probe it, and skip the scenario there.
    let rotation_blocked = std::fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(logs.join(".probe"))
        .is_err();
    if !rotation_blocked {
        let _ = std::fs::remove_file(logs.join(".probe"));
    }
    for i in 0..6 {
        emit_event(&manager, &format!("after {i}"));
    }
    // Restore permissions before any assertion so the temp dir stays cleanable.
    std::fs::set_permissions(&logs, std::fs::Permissions::from_mode(0o700))?;

    if !rotation_blocked {
        // Rotation cannot be made to fail here (e.g. running as root), so the
        // scenario cannot be exercised; nothing more to assert.
        return Ok(());
    }

    let content = std::fs::read_to_string(logs.join("test.log"))?;
    for i in 0..6 {
        assert!(
            content.contains(&format!("after {i}")),
            "event after {i} is missing from the log"
        );
    }
    Ok(())
}

//! R3: con dispatch() + with_default (nessun subscriber globale),
//! in un file con un solo test: R1 e poi R2 di seguito sullo stesso
//! punto di log -> righe attese esatte.

use std::path::Path;

use nxm_logs::{FileLogManager, LogManager, LogSettings};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn settings(dir: &Path, level: &str) -> LogSettings {
    LogSettings::new(dir, "test.log", level)
}

fn open(dir: &Path, level: &str) -> Result<FileLogManager, nxm_logs::LogError> {
    FileLogManager::open(&settings(dir, level))
}

fn emit() {
    tracing::debug!(target: "probe::scoped_same_callsite", "same callsite event");
}

fn same_callsite_count(manager: &FileLogManager) -> Result<usize, Box<dyn std::error::Error>> {
    let content = std::fs::read_to_string(manager.log_path())?;
    Ok(content
        .lines()
        .filter(|line| line.contains("same callsite event"))
        .count())
}

#[test]
fn scoped_dispatch_follows_level_changes() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;
    let dispatch = manager.dispatch();

    // R1: same callsite at info is not written, then at debug it is.
    tracing::dispatcher::with_default(&dispatch, emit);
    manager.set_level("debug")?;
    assert_eq!(manager.level(), "debug");
    tracing::dispatcher::with_default(&dispatch, emit);

    // R2: back to info, same callsite is not written again.
    manager.set_level("info")?;
    assert_eq!(manager.level(), "info");
    tracing::dispatcher::with_default(&dispatch, emit);

    assert_eq!(
        same_callsite_count(&manager)?,
        1,
        "scoped dispatch must write the same callsite exactly once"
    );
    Ok(())
}

//! R1: con install_global(), stesso punto di log a info (non scritto),
//! poi set_level("debug"), poi di nuovo -> esattamente 1 riga nel file.

use nxm_logs::{FileLogManager, LogManager, LogSettings};

type TestResult = Result<(), Box<dyn std::error::Error>>;

fn settings(dir: &std::path::Path, level: &str) -> LogSettings {
    LogSettings::new(dir, "test.log", level)
}

fn open(dir: &std::path::Path, level: &str) -> Result<FileLogManager, nxm_logs::LogError> {
    FileLogManager::open(&settings(dir, level))
}

fn emit() {
    tracing::debug!(target: "probe::same_callsite", "same callsite event");
}

fn same_callsite_count(manager: &FileLogManager) -> Result<usize, Box<dyn std::error::Error>> {
    let content = std::fs::read_to_string(manager.log_path())?;
    Ok(content
        .lines()
        .filter(|line| line.contains("same callsite event"))
        .count())
}

#[test]
fn same_callsite_follows_level_up() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;
    manager.install_global()?;

    // Same callsite at info: not written.
    emit();

    manager.set_level("debug")?;
    assert_eq!(manager.level(), "debug");

    // Same callsite at debug: written exactly once.
    emit();

    assert_eq!(
        same_callsite_count(&manager)?,
        1,
        "level up must write the same callsite exactly once"
    );
    Ok(())
}

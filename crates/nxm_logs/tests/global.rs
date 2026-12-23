//! R11: a second global install fails. Only test in this file: each file in
//! `tests/` is a separate process, so the global subscriber starts unset.

mod common;

use common::{TestResult, open};
use nxm_logs::LogError;

#[test]
fn second_install_fails() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;

    manager.install_global()?;
    assert!(matches!(
        manager.install_global(),
        Err(LogError::AlreadyInstalled)
    ));

    tracing::info!(target: "probe::mod", "through the global subscriber");
    let content = std::fs::read_to_string(nxm_logs::LogManager::log_path(&manager))?;
    assert!(
        content.contains("through the global subscriber"),
        "{content:?}"
    );
    Ok(())
}

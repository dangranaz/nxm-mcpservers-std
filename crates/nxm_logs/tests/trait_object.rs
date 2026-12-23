//! R10: `FileLogManager` is usable as `&dyn LogManager`.

mod common;

use common::{TestResult, open};
use nxm_logs::LogManager;

#[test]
fn file_log_manager_as_dyn() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;
    let logs: &dyn LogManager = &manager;

    assert_eq!(logs.log_path(), dir.path().join("test.log"));
    assert!(logs.log_path().is_file());
    logs.set_level("trace")?;
    assert_eq!(logs.level(), "trace");
    Ok(())
}

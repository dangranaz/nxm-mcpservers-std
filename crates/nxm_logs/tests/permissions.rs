//! R7: created directory 0700, created file 0600.

mod common;

use std::os::unix::fs::MetadataExt;

use common::{TestResult, open};

#[test]
fn created_dir_0700_file_0600() -> TestResult {
    let dir = tempfile::tempdir()?;
    let log_dir = dir.path().join("logs");
    open(&log_dir, "info")?;

    let dir_mode = std::fs::metadata(&log_dir)?.mode() & 0o777;
    let file_mode = std::fs::metadata(log_dir.join("test.log"))?.mode() & 0o777;
    assert_eq!(dir_mode, 0o700, "dir mode {dir_mode:o}");
    assert_eq!(file_mode, 0o600, "file mode {file_mode:o}");
    Ok(())
}

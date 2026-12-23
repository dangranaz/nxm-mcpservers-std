//! R8: symlinked log file or directory is rejected; the target is untouched.

mod common;

use std::os::unix::fs::symlink;

use common::{TestResult, open};
use nxm_logs::{FileLogManager, LogError, LogSettings};

#[test]
fn symlinked_log_file_is_rejected() -> TestResult {
    let dir = tempfile::tempdir()?;
    let victim = dir.path().join("victim.txt");
    std::fs::write(&victim, "untouched\n")?;
    let log_dir = dir.path().join("logs");
    std::fs::create_dir(&log_dir)?;
    symlink(&victim, log_dir.join("test.log"))?;

    assert!(matches!(open(&log_dir, "info"), Err(LogError::Symlink)));
    assert_eq!(std::fs::read_to_string(&victim)?, "untouched\n");
    Ok(())
}

#[test]
fn symlinked_log_dir_is_rejected() -> TestResult {
    let dir = tempfile::tempdir()?;
    let real = dir.path().join("real");
    std::fs::create_dir(&real)?;
    let link = dir.path().join("link");
    symlink(&real, &link)?;

    assert!(matches!(open(&link, "info"), Err(LogError::Symlink)));
    assert!(!real.join("test.log").exists());
    Ok(())
}

#[test]
fn file_name_with_path_is_rejected() -> TestResult {
    let dir = tempfile::tempdir()?;
    for file_name in ["../escape.log", "sub/app.log", "", ".."] {
        let result = FileLogManager::open(&LogSettings::new(
            dir.path().join("logs"),
            file_name,
            "info",
        ));
        assert!(
            matches!(result, Err(LogError::InvalidFileName)),
            "accepted {file_name:?}"
        );
    }
    assert!(!dir.path().join("escape.log").exists());
    Ok(())
}

//! R4–R5: invalid content and deletion keep the current configuration.

mod common;

use std::sync::mpsc::RecvTimeoutError;
use std::time::Duration;

use nxm_config::{ConfigStore, FileConfigStore, watch};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn invalid_change_keeps_current_and_watcher_survives() -> TestResult {
    let home = tempfile::tempdir()?;
    let store = std::sync::Arc::new(FileConfigStore::open(home.path())?);
    let rx = store.subscribe();
    let _watcher = watch(store.clone(), home.path())?;

    std::fs::write(common::config_file(home.path()), "not = = toml")?;

    assert!(
        matches!(
            rx.recv_timeout(Duration::from_millis(1500)),
            Err(RecvTimeoutError::Timeout)
        ),
        "no notification may be sent for an invalid file"
    );
    assert_eq!(store.current().logging.level, "info");

    common::write_config_with_level(home.path(), "warn")?;

    let notified = rx.recv_timeout(Duration::from_secs(5))?;
    assert_eq!(notified.logging.level, "warn");
    assert_eq!(store.current().logging.level, "warn");
    Ok(())
}

#[test]
fn deleted_file_is_not_recreated_and_recreation_reloads() -> TestResult {
    let home = tempfile::tempdir()?;
    let store = std::sync::Arc::new(FileConfigStore::open(home.path())?);
    let rx = store.subscribe();
    let _watcher = watch(store.clone(), home.path())?;

    let path = common::config_file(home.path());
    std::fs::remove_file(&path)?;

    assert!(
        matches!(
            rx.recv_timeout(Duration::from_millis(1500)),
            Err(RecvTimeoutError::Timeout)
        ),
        "no notification may be sent for a missing file"
    );
    assert_eq!(store.current().logging.level, "info");
    assert!(!path.exists(), "the watcher must not recreate the file");

    common::write_config_with_level(home.path(), "debug")?;

    let notified = rx.recv_timeout(Duration::from_secs(5))?;
    assert_eq!(notified.logging.level, "debug");
    assert_eq!(store.current().logging.level, "debug");
    Ok(())
}

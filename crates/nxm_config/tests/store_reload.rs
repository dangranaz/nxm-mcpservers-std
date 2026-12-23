mod common;

use nxm_config::{Config, ConfigError, ConfigStore, FileConfigStore, ReloadOutcome};
use std::fs;
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

#[test]
fn changed_file_notifies_once() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let store = FileConfigStore::open(tmp.path())?;
    let rx = store.subscribe();

    common::write_config_with_level(tmp.path(), "debug")?;
    let outcome = store.reload()?;

    assert_eq!(outcome, ReloadOutcome::Changed);
    assert_eq!(store.current().logging.level, "debug");
    let notified = rx.recv_timeout(Duration::from_secs(5))?;
    assert_eq!(notified.logging.level, "debug");
    assert!(
        matches!(rx.try_recv(), Err(TryRecvError::Empty)),
        "exactly one notification expected"
    );

    Ok(())
}

#[test]
fn unchanged_file_does_not_notify() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let store = FileConfigStore::open(tmp.path())?;
    let rx = store.subscribe();

    // Rewrite the file with the same content as the current configuration.
    let path = common::config_file(tmp.path());
    fs::write(&path, toml::to_string(&Config::default())?)?;
    let outcome = store.reload()?;

    assert_eq!(outcome, ReloadOutcome::Unchanged);
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));

    Ok(())
}

#[test]
fn invalid_file_keeps_current() -> Result<(), Box<dyn std::error::Error>> {
    // Case 1: broken TOML
    let tmp = tempfile::tempdir()?;
    let store = FileConfigStore::open(tmp.path())?;
    let rx = store.subscribe();
    fs::write(common::config_file(tmp.path()), "not = = toml")?;
    let result = store.reload();
    assert!(
        matches!(&result, Err(ConfigError::InvalidToml(_))),
        "got {result:?}"
    );
    assert_eq!(*store.current(), Config::default());
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));

    // Case 2: valid TOML that fails validation
    let tmp = tempfile::tempdir()?;
    let store = FileConfigStore::open(tmp.path())?;
    let rx = store.subscribe();
    common::write_config_with_level(tmp.path(), "verbose")?;
    let result = store.reload();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "logging.level"),
        "got {result:?}"
    );
    assert_eq!(*store.current(), Config::default());
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));

    Ok(())
}

#[test]
fn deleted_file_keeps_current_and_is_not_recreated() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let store = FileConfigStore::open(tmp.path())?;
    let rx = store.subscribe();

    let path = common::config_file(tmp.path());
    fs::remove_file(&path)?;
    let result = store.reload();
    assert!(
        matches!(&result, Err(ConfigError::Io { source, .. }) if source.kind() == std::io::ErrorKind::NotFound),
        "got {result:?}"
    );
    assert_eq!(*store.current(), Config::default());
    assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
    assert!(!path.exists(), "reload must not recreate the deleted file");

    Ok(())
}

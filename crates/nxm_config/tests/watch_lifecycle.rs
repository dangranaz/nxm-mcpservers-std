//! R7–R9: drop semantics, missing directory, and custom stores.

mod common;

use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use nxm_config::{Config, ConfigError, ConfigStore, FileConfigStore, watch};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn drop_stops_watching() -> TestResult {
    let home = tempfile::tempdir()?;
    let store = std::sync::Arc::new(FileConfigStore::open(home.path())?);
    let rx = store.subscribe();
    let watcher = watch(store.clone(), home.path())?;

    // Drop on another thread and wait with a deadline: a drop that never returns
    // must fail this test, not hang the whole suite.
    let (done_tx, done_rx) = std::sync::mpsc::channel();
    std::thread::spawn(move || {
        drop(watcher);
        let _ = done_tx.send(());
    });
    assert!(
        done_rx.recv_timeout(Duration::from_secs(2)).is_ok(),
        "dropping the watcher did not return within 2 s"
    );

    common::write_config_with_level(home.path(), "debug")?;

    assert!(
        matches!(
            rx.recv_timeout(Duration::from_millis(1500)),
            Err(RecvTimeoutError::Timeout)
        ),
        "no notification may arrive after the watcher is dropped"
    );
    Ok(())
}

#[test]
fn missing_directory_is_an_error() -> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::tempdir()?; // no .nxm/config inside
    let store = std::sync::Arc::new(common::CountingStore::new(Config::default()));
    let result = watch(store, home.path());
    assert!(matches!(result, Err(ConfigError::Watch(_))));
    assert!(
        !home.path().join(".nxm").exists(),
        "watch must not create any directory"
    );
    Ok(())
}

#[test]
fn works_with_any_config_store() -> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::tempdir()?;
    common::write_config_with_level(home.path(), "info")?;
    let store = std::sync::Arc::new(common::CountingStore::new(Config::default()));

    let watcher = watch(store.clone(), home.path())?;

    common::write_config_with_level(home.path(), "debug")?;

    let deadline = Instant::now() + Duration::from_secs(5);
    while store.calls() == 0 {
        assert!(
            Instant::now() < deadline,
            "the watcher never called reload within 5 s"
        );
        std::thread::sleep(Duration::from_millis(20));
    }
    drop(watcher);
    Ok(())
}

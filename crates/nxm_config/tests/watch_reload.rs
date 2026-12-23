//! R1–R3: reload on in-place change, atomic save, and debounce of bursts.

mod common;

use std::time::Duration;

use nxm_config::{Config, ConfigStore, FileConfigStore, watch};

type TestResult = Result<(), Box<dyn std::error::Error>>;

#[test]
fn in_place_change_is_reloaded() -> TestResult {
    let home = tempfile::tempdir()?;
    let store = std::sync::Arc::new(FileConfigStore::open(home.path())?);
    assert_eq!(store.current().logging.level, "info");
    let rx = store.subscribe();
    let _watcher = watch(store.clone(), home.path())?;

    common::write_config_with_level(home.path(), "debug")?;

    let notified = rx.recv_timeout(Duration::from_secs(5))?;
    assert_eq!(notified.logging.level, "debug");
    assert_eq!(store.current().logging.level, "debug");
    Ok(())
}

#[test]
fn atomic_save_is_reloaded() -> TestResult {
    let home = tempfile::tempdir()?;
    let store = std::sync::Arc::new(FileConfigStore::open(home.path())?);
    let rx = store.subscribe();
    let _watcher = watch(store.clone(), home.path())?;

    let path = common::config_file(home.path());
    let tmp = path.with_file_name("nxm-mcpservers-std.toml.tmp");
    std::fs::write(&tmp, common::config_contents("warn"))?;
    std::fs::rename(&tmp, &path)?;

    let notified = rx.recv_timeout(Duration::from_secs(5))?;
    assert_eq!(notified.logging.level, "warn");
    assert_eq!(store.current().logging.level, "warn");
    Ok(())
}

#[test]
fn burst_ends_with_the_last_written_value() -> TestResult {
    let home = tempfile::tempdir()?;
    let store = std::sync::Arc::new(FileConfigStore::open(home.path())?);
    let rx = store.subscribe();
    let _watcher = watch(store.clone(), home.path())?;

    // Writes are spaced (pacing of the stimulus, not synchronization) so the first
    // events arrive mid-burst: a watcher that reloads early and then drops the rest
    // of the burst ends with a stale value.
    for i in 0..20 {
        common::write_config_with_server_name(home.path(), &format!("name-{i:02}"))?;
        std::thread::sleep(Duration::from_millis(50));
    }

    // Notifications may be several; the last one received must carry the last write.
    let mut last = rx.recv_timeout(Duration::from_secs(5))?;
    while let Ok(next) = rx.recv_timeout(Duration::from_millis(1500)) {
        last = next;
    }
    assert_eq!(last.server.name, "name-19");
    assert_eq!(store.current().server.name, "name-19");
    Ok(())
}

#[test]
fn burst_is_debounced_and_last_wins() -> TestResult {
    let home = tempfile::tempdir()?;
    std::fs::create_dir_all(home.path().join(".nxm").join("config"))?;
    let store = std::sync::Arc::new(common::CountingStore::new(Config::default()));
    let _watcher = watch(store.clone(), home.path())?;

    for i in 0..20 {
        common::write_config_with_server_name(home.path(), &format!("name-{i:02}"))?;
        std::thread::sleep(Duration::from_millis(50));
    }

    // Il debounce (200 ms) deve raggruppare il burst in una sola reload.
    std::thread::sleep(Duration::from_secs(1));

    let calls = store.calls();
    assert_eq!(
        calls, 1,
        "expected exactly one reload after the burst, got {calls}"
    );
    Ok(())
}

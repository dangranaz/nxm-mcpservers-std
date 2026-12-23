//! R6: events for other files in the watched directory are ignored.

mod common;

use std::sync::mpsc::RecvTimeoutError;
use std::time::{Duration, Instant};

use nxm_config::{Config, ConfigStore, FileConfigStore, watch};

#[test]
fn other_files_are_ignored() -> Result<(), Box<dyn std::error::Error>> {
    let home = tempfile::tempdir()?;
    let store = std::sync::Arc::new(FileConfigStore::open(home.path())?);
    let rx = store.subscribe();
    let _watcher = watch(store.clone(), home.path())?;

    let dir = home.path().join(".nxm").join("config");
    let other = dir.join("other.toml");
    std::fs::write(&other, "answer = 1\n")?;
    std::fs::write(&other, "answer = 2\n")?;
    std::fs::remove_file(&other)?;

    assert!(
        matches!(
            rx.recv_timeout(Duration::from_millis(1500)),
            Err(RecvTimeoutError::Timeout)
        ),
        "events for other files must not trigger a reload"
    );
    assert_eq!(store.current().logging.level, "info");
    Ok(())
}

#[test]
fn other_files_do_not_trigger_reload() -> Result<(), Box<dyn std::error::Error>> {
    // With no observable notification channel, an unrelated write could still
    // trigger a silent reload; count reload calls with a fake store instead.
    let home = tempfile::tempdir()?;
    common::write_config_with_level(home.path(), "info")?;
    let store = std::sync::Arc::new(common::CountingStore::new(Config::default()));
    let _watcher = watch(store.clone(), home.path())?;

    // FSEvents may deliver the config write that happened before the watch
    // started; wait for that one reload (or 3 s) so the baseline below only
    // covers the foreign-file window.
    let historical = Instant::now() + Duration::from_secs(3);
    while store.calls() == 0 && Instant::now() < historical {
        std::thread::sleep(Duration::from_millis(20));
    }
    let baseline = store.calls();

    let dir = home.path().join(".nxm").join("config");
    let other = dir.join("other.toml");
    std::fs::write(&other, "answer = 1\n")?;
    std::fs::write(&other, "answer = 2\n")?;
    std::fs::remove_file(&other)?;

    // A 1.5 s observation window (same budget as the notification test).
    let deadline = Instant::now() + Duration::from_millis(1500);
    while Instant::now() < deadline {
        assert_eq!(store.calls(), baseline, "unrelated file triggered a reload");
        std::thread::sleep(Duration::from_millis(10));
    }
    Ok(())
}

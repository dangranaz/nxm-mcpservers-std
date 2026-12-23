mod common;

use nxm_config::{ConfigStore, FileConfigStore, ReloadOutcome};
use std::sync::mpsc::TryRecvError;
use std::time::Duration;

#[test]
fn all_live_subscribers_are_notified() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let store = FileConfigStore::open(tmp.path())?;
    let rx1 = store.subscribe();
    let rx2 = store.subscribe();
    let rx3 = store.subscribe();
    drop(rx3); // dead subscriber: must not cause errors

    common::write_config_with_level(tmp.path(), "debug")?;
    let outcome = store.reload()?;
    assert_eq!(outcome, ReloadOutcome::Changed);

    for rx in [&rx1, &rx2] {
        let notified = rx.recv_timeout(Duration::from_secs(5))?;
        assert_eq!(notified.logging.level, "debug");
        assert!(matches!(rx.try_recv(), Err(TryRecvError::Empty)));
    }

    Ok(())
}

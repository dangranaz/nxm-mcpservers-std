mod common;

use nxm_config::{Config, ConfigStore, FileConfigStore};
use std::fs;
use std::sync::Arc;
use std::sync::atomic::{AtomicBool, Ordering};

#[test]
fn concurrent_reload_and_read() -> Result<(), Box<dyn std::error::Error>> {
    let tmp = tempfile::tempdir()?;
    let store = Arc::new(FileConfigStore::open(tmp.path())?);
    let stop = Arc::new(AtomicBool::new(false));
    let path = common::config_file(tmp.path());

    std::thread::scope(|s| {
        let mut readers = Vec::new();
        for _ in 0..4 {
            let store = Arc::clone(&store);
            let stop = Arc::clone(&stop);
            readers.push(s.spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let current = store.current();
                    assert!(
                        current.logging.level == "info" || current.logging.level == "debug",
                        "unexpected level: {}",
                        current.logging.level
                    );
                }
            }));
        }

        let mut reloaders = Vec::new();
        for _ in 0..4 {
            let store = Arc::clone(&store);
            let stop = Arc::clone(&stop);
            reloaders.push(s.spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    let _ = store.reload();
                }
            }));
        }

        // Alternate the file between two valid configurations.
        for i in 0..50 {
            let level = if i % 2 == 0 { "debug" } else { "info" };
            common::write_config_with_level(tmp.path(), level)?;
        }

        stop.store(true, Ordering::Relaxed);
        for handle in readers.into_iter().chain(reloaders) {
            if handle.join().is_err() {
                return Err(Box::<dyn std::error::Error>::from(
                    "a worker thread panicked",
                ));
            }
        }
        Ok(())
    })?;

    // After the concurrent phase, a final reload makes current match the file.
    let _ = store.reload()?;
    let expected: Config = fs::read_to_string(&path)?.parse()?;
    assert_eq!(*store.current(), expected);

    Ok(())
}

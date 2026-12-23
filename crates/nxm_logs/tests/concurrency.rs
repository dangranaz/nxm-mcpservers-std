//! R9: concurrent events never interleave.

mod common;

use std::collections::HashSet;
use std::sync::{Arc, Barrier};

use common::{TestResult, open, starts_with_timestamp};
use nxm_logs::LogManager;

const THREADS: u32 = 8;
const EVENTS: u32 = 100;

#[test]
fn concurrent_events_do_not_interleave() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;
    let dispatch = manager.dispatch();
    let barrier = Arc::new(Barrier::new(THREADS as usize));

    let handles: Vec<_> = (0..THREADS)
        .map(|thread| {
            let dispatch = dispatch.clone();
            let barrier = Arc::clone(&barrier);
            std::thread::spawn(move || {
                barrier.wait();
                tracing::dispatcher::with_default(&dispatch, || {
                    for seq in 0..EVENTS {
                        tracing::info!(target: "probe::mod", thread, seq, "event");
                    }
                });
            })
        })
        .collect();
    for handle in handles {
        handle.join().map_err(|_| "writer thread panicked")?;
    }

    let content = std::fs::read_to_string(manager.log_path())?;
    let mut seen = HashSet::new();
    for line in content.lines() {
        assert!(starts_with_timestamp(line), "broken line: {line:?}");
        let fields = line
            .split_once("probe::mod: event ")
            .map(|(_, fields)| fields.to_owned())
            .ok_or("missing message")?;
        assert!(seen.insert(fields.clone()), "duplicate line: {line:?}");
    }
    assert_eq!(seen.len(), (THREADS * EVENTS) as usize);
    for thread in 0..THREADS {
        for seq in 0..EVENTS {
            assert!(seen.contains(&format!("thread={thread} seq={seq}")));
        }
    }
    Ok(())
}

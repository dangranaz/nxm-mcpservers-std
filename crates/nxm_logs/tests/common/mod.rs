//! Shared helpers for the `nxm_logs` tests.
#![allow(dead_code)] // each test file uses a different subset of these helpers

use std::path::Path;

use nxm_logs::{FileLogManager, LogSettings};

pub type TestResult = Result<(), Box<dyn std::error::Error>>;

pub fn settings(dir: &Path, level: &str) -> LogSettings {
    LogSettings::new(dir, "test.log", level)
}

pub fn open(dir: &Path, level: &str) -> Result<FileLogManager, nxm_logs::LogError> {
    FileLogManager::open(&settings(dir, level))
}

/// Runs `emit` with the manager's subscriber, then returns the file content.
pub fn emit_and_read(manager: &FileLogManager, emit: impl FnOnce()) -> std::io::Result<String> {
    tracing::dispatcher::with_default(&manager.dispatch(), emit);
    std::fs::read_to_string(nxm_logs::LogManager::log_path(manager))
}

/// True if `line` starts with an RFC 3339 UTC timestamp like
/// `2026-12-09T11:11:00.941024Z` followed by a space.
pub fn starts_with_timestamp(line: &str) -> bool {
    let Some((stamp, _)) = line.split_once(' ') else {
        return false;
    };
    let bytes = stamp.as_bytes();
    let digit = |i: usize| bytes.get(i).is_some_and(u8::is_ascii_digit);
    let is = |i: usize, c: u8| bytes.get(i) == Some(&c);
    (0..4).all(digit)
        && is(4, b'-')
        && (5..7).all(digit)
        && is(7, b'-')
        && (8..10).all(digit)
        && is(10, b'T')
        && (11..13).all(digit)
        && is(13, b':')
        && (14..16).all(digit)
        && is(16, b':')
        && (17..19).all(digit)
        && stamp.ends_with('Z')
}

//! SEC-14/SEC-15 under hostile input: generated messages mixing multi-byte
//! characters, keywords, quotes, backslashes and control characters must never
//! panic, must stay one line per event, and must never leak the sentinel value.

mod common;

use common::{TestResult, open};

const SENTINEL: &str = "s3cret-v4lue-f00dcafe";
const EVENTS: usize = 3000;
const PARTS: [&str; 21] = [
    "é",
    "à",
    "€",
    "😀",
    "bearer",
    "Bearer ",
    "eyJ",
    ".",
    "=",
    "\"",
    "\\",
    " ",
    "token",
    "password",
    "\n",
    "\r",
    "\u{7}",
    "x",
    "\t",
    "set_cookie",
    "città",
];

/// Deterministic pseudo-random generator (fixed seed: failures are reproducible).
struct Lcg(u64);

impl Lcg {
    fn next(&mut self) -> usize {
        self.0 = self
            .0
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (self.0 >> 33) as usize
    }
}

#[test]
fn hostile_messages_stay_one_line_and_never_leak() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;
    let dispatch = manager.dispatch();
    let mut rng = Lcg(42);

    for _ in 0..EVENTS {
        let mut message = String::new();
        for _ in 0..(rng.next() % 12 + 1) {
            message.push_str(PARTS[rng.next() % PARTS.len()]);
        }
        tracing::dispatcher::with_default(&dispatch, || {
            tracing::info!(target: "probe::mod", f = %message, password = SENTINEL, "{message}");
        });
    }

    let content = std::fs::read_to_string(dir.path().join("test.log"))?;
    assert_eq!(content.lines().count(), EVENTS, "one line per event");
    assert!(content.ends_with('\n'));
    assert!(!content.contains(SENTINEL), "sentinel leaked");
    Ok(())
}

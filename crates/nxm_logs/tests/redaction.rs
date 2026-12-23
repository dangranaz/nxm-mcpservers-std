//! R8-R11: redaction of sensitive values and escaping of control characters.

mod common;

use common::{TestResult, open};
use nxm_logs::FileLogManager;

const SENTINEL: &str = "s3cret-v4lue-f00dcafe";
const JWT: &str = "eyJhbGciOiJIUzI1NiIsInR5cCI6IkpXVCJ9.eyJzdWIiOiIxMjM0NTY3ODkwIiwibmFtZSI6IkpvaG4gRG9lIiwiaWF0IjoxNTE2MjM5MDIyfQ.SflKxwRJSMeKKF2QT4fwpMeJf36POk6yJV_adQss5c";

const SENSITIVE_KEYS: [&str; 13] = [
    "authorization",
    "token",
    "access_token",
    "refresh_token",
    "id_token",
    "password",
    "passwd",
    "secret",
    "client_secret",
    "api_key",
    "apikey",
    "cookie",
    "set_cookie",
];

fn emit(manager: &FileLogManager, message: &str) {
    tracing::dispatcher::with_default(&manager.dispatch(), || {
        tracing::info!(target: "probe::mod", "{message}");
    });
}

fn read_log(dir: &std::path::Path) -> std::io::Result<String> {
    std::fs::read_to_string(dir.join("test.log"))
}

#[test]
fn sensitive_fields_are_redacted() -> TestResult {
    for key in SENSITIVE_KEYS {
        for variant in [key.to_string(), key.to_uppercase()] {
            for quoted in [false, true] {
                let dir = tempfile::tempdir()?;
                let manager = open(dir.path(), "info")?;
                let raw = if quoted {
                    // The embedded \" must not terminate the quoted value.
                    format!("{variant}=\"pre\\\"{SENTINEL}\"")
                } else {
                    format!("{variant}={SENTINEL}")
                };
                emit(&manager, &raw);
                let log = read_log(dir.path())?;
                assert!(
                    log.contains(&format!("{variant}=[REDACTED]")),
                    "key {variant} not redacted in {log:?}"
                );
                assert!(
                    !log.contains(SENTINEL),
                    "sentinel leaked for {variant}: {log:?}"
                );
            }
        }
    }
    Ok(())
}

#[test]
fn bearer_and_jwt_are_redacted() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;

    emit(&manager, &format!("calling api with Bearer {JWT} done"));
    emit(&manager, &format!("note={JWT} end"));
    // An opaque (non-JWT) token: only the Bearer rule can catch it.
    emit(&manager, &format!("header bearer opaque.{SENTINEL} sent"));

    let log = read_log(dir.path())?;
    assert!(
        !log.contains(SENTINEL),
        "opaque bearer token leaked: {log:?}"
    );
    assert!(
        log.contains("header bearer [REDACTED] sent"),
        "opaque bearer token not redacted: {log:?}"
    );
    assert!(!log.contains(JWT), "JWT leaked: {log:?}");
    assert!(
        log.contains("Bearer [REDACTED]"),
        "bearer not redacted: {log:?}"
    );
    assert!(
        log.contains("calling api with Bearer [REDACTED] done"),
        "rest of the line changed: {log:?}"
    );
    assert!(
        log.contains("note=[REDACTED] end"),
        "jwt field not redacted: {log:?}"
    );
    Ok(())
}

#[test]
fn similar_keys_are_not_redacted() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;

    emit(
        &manager,
        "author=\"x\" tokens_used=3 secretary=1 passwords_checked=2 tokenization=abc",
    );

    let log = read_log(dir.path())?;
    for expected in [
        "author=\"x\"",
        "tokens_used=3",
        "secretary=1",
        "passwords_checked=2",
        "tokenization=abc",
    ] {
        assert!(log.contains(expected), "expected {expected:?} in {log:?}");
    }
    assert!(
        !log.contains("[REDACTED]"),
        "unexpected redaction in {log:?}"
    );
    Ok(())
}

#[test]
fn control_characters_are_escaped() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;

    // Note: tracing-subscriber pre-escapes BEL (and the other C0/C1 controls
    // except \n, \r, \t) to "\x07" before the writer sees it; the raw
    // newline/carriage return reach the writer and are escaped by the sink.
    emit(&manager, "a\n2026-12-09T00:00:00Z ERROR forged\rb\u{7}c\td");

    let log = read_log(dir.path())?;
    assert_eq!(
        log.matches('\n').count(),
        1,
        "expected exactly one line: {log:?}"
    );
    assert!(!log.contains('\r'), "raw carriage return in {log:?}");
    assert!(!log.contains('\u{7}'), "raw bell in {log:?}");
    assert!(
        log.contains("a\\n2026-12-09T00:00:00Z ERROR forged\\rb\\x07c\td"),
        "escaped line mismatch: {log:?}"
    );
    Ok(())
}

/// Non-ASCII text (multi-byte characters right where a key could start) must
/// neither panic nor stop the redaction of the sensitive values that follow.
#[test]
fn non_ascii_text_is_kept_and_does_not_panic() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;
    emit(
        &manager,
        &format!("città abcdé verità tokén=x password=\"{SENTINEL}\" fine"),
    );

    let content = std::fs::read_to_string(dir.path().join("test.log"))?;
    assert_eq!(content.lines().count(), 1, "{content:?}");
    assert!(
        content.contains("città abcdé verità tokén=x"),
        "{content:?}"
    );
    assert!(content.contains("password=[REDACTED] fine"), "{content:?}");
    assert!(!content.contains(SENTINEL), "{content:?}");
    Ok(())
}

/// A sensitive unquoted value at the very end of the message must not swallow
/// the line terminator: the next event still starts on its own line.
#[test]
fn value_at_end_of_line_keeps_the_line_break() -> TestResult {
    let dir = tempfile::tempdir()?;
    let manager = open(dir.path(), "info")?;
    emit(&manager, &format!("first token={SENTINEL}"));
    emit(&manager, "second");

    let content = std::fs::read_to_string(dir.path().join("test.log"))?;
    let lines: Vec<&str> = content.lines().collect();
    assert_eq!(lines.len(), 2, "{content:?}");
    assert!(lines[0].ends_with("first token=[REDACTED]"), "{content:?}");
    assert!(lines[1].ends_with("second"), "{content:?}");
    assert!(!content.contains(SENTINEL));
    Ok(())
}

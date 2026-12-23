//! R9: end of stdin is a clean exit (code 0, nothing on stderr), with or without requests.

mod common;

use common::{TestResult, echo, run_session};

#[test]
fn eof_after_a_request_exits_with_zero() -> TestResult {
    let home = tempfile::tempdir()?;
    let session = run_session(&[echo(1, "bye")], home.path())?;

    assert_eq!(session.status.code(), Some(0), "{:?}", session.status);
    assert!(session.result(1).is_ok());
    assert!(session.stderr.is_empty());
    Ok(())
}

#[test]
fn eof_before_any_request_exits_with_zero() -> TestResult {
    let home = tempfile::tempdir()?;
    let session = run_session(&[], home.path())?;

    assert_eq!(session.status.code(), Some(0), "{:?}", session.status);
    assert!(
        session.stdout_lines.is_empty(),
        "{:?}",
        session.stdout_lines
    );
    assert!(session.stderr.is_empty());
    Ok(())
}

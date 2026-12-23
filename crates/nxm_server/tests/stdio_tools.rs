//! R2, R3, R4: `tools/list` and the `echo` tool (modern requests).

mod common;

use common::{TestResult, echo, modern, run_session};
use serde_json::Value;

fn text_of(result: &Value) -> Option<&str> {
    result["content"][0]["text"].as_str()
}

#[test]
fn lists_only_echo() -> TestResult {
    let home = tempfile::tempdir()?;
    let session = run_session(
        &[modern(1, "tools/list", serde_json::json!({}))],
        home.path(),
    )?;
    let tools = session.result(1)?["tools"]
        .as_array()
        .ok_or("tools is not an array")?;

    assert_eq!(tools.len(), 1, "{tools:?}");
    let schema = &tools[0]["inputSchema"];
    assert_eq!(tools[0]["name"], "echo");
    assert_eq!(
        schema["properties"]["message"]["type"], "string",
        "{schema}"
    );
    assert!(
        schema["required"]
            .as_array()
            .is_some_and(|r| r.iter().any(|v| v == "message")),
        "{schema}"
    );
    Ok(())
}

#[test]
fn echo_returns_message() -> TestResult {
    let home = tempfile::tempdir()?;
    let session = run_session(
        &[echo(1, "ciao"), echo(2, "hello\tworld\nbye")],
        home.path(),
    )?;

    for (id, expected) in [(1, "ciao"), (2, "hello\tworld\nbye")] {
        let result = session.result(id)?;
        assert_eq!(result["isError"], false, "{result}");
        assert_eq!(text_of(result), Some(expected), "{result}");
    }
    Ok(())
}

#[test]
fn length_limit_counts_characters_not_bytes() -> TestResult {
    let ascii_max = "a".repeat(1024);
    let multibyte_max = "é".repeat(1024); // 2048 bytes, 1024 characters
    let home = tempfile::tempdir()?;
    let session = run_session(
        &[
            echo(1, &ascii_max),
            echo(2, &multibyte_max),
            echo(3, &"é".repeat(1025)),
        ],
        home.path(),
    )?;

    assert_eq!(session.result(1)?["isError"], false);
    assert_eq!(text_of(session.result(2)?), Some(multibyte_max.as_str()));
    assert_eq!(session.result(3)?["isError"], true);
    Ok(())
}

#[test]
fn invalid_message_is_tool_error() -> TestResult {
    let too_long = "SECRET-INPUT".repeat(100); // 1200 characters
    let bad = [
        "",
        too_long.as_str(),
        "bell\u{7}SECRET-INPUT",
        "cr\rSECRET-INPUT",
    ];
    let lines: Vec<String> = bad
        .iter()
        .zip(1u64..)
        .map(|(message, id)| echo(id, message))
        .collect();
    let home = tempfile::tempdir()?;
    let session = run_session(&lines, home.path())?;

    for id in 1..=bad.len() as u64 {
        let result = session.result(id)?;
        assert_eq!(result["isError"], true, "case {id}: {result}");
        let text = text_of(result).ok_or("missing error text")?;
        assert!(
            !text.contains("SECRET-INPUT"),
            "error repeats the input: {text}"
        );
    }
    Ok(())
}

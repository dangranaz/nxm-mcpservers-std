//! Line sanitizing for the log file (SEC-14, SEC-15).
//!
//! [`sanitize_line`] applies, in order:
//!
//! 1. **Escape** — every control character in the line is replaced by a
//!    visible escape. `\n` becomes `\\n`, `\r` becomes `\\r`, any other
//!    control character becomes `\\u{XX}`. The tab character and the final
//!    trailing `\n` (if any) are kept, so one event stays one line.
//! 2. **Redaction** — sensitive values are replaced with `[REDACTED]`:
//!    - `Bearer <token>` (case-insensitive);
//!    - JWT-shaped strings (three base64url segments separated by `.`, the
//!      first starting with `eyJ`);
//!    - the value of a `key=value` pair whose key (compared case-insensitively,
//!      only a whole key at the start of the line or after a space) is one of
//!      `authorization`, `token`, `access_token`, `refresh_token`, `id_token`,
//!      `password`, `passwd`, `secret`, `client_secret`, `api_key`, `apikey`,
//!      `cookie`, `set_cookie`. The value is either a double-quoted string
//!      (honouring `\"` escapes) or runs until the first space or the end of
//!      the line.

const REDACTED: &str = "[REDACTED]";

/// Sensitive keys, lower-cased. Compared case-insensitively against the
/// whole key that precedes `=`.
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

/// Escapes control characters, then redacts sensitive values.
///
/// The returned string never contains a raw control character (other than a
/// tab and at most one trailing `\n`), so one log event is always exactly
/// one line.
pub(crate) fn sanitize_line(line: &str) -> String {
    // The trailing newline is set aside before redacting, so a value that runs
    // "to the end of the line" can never swallow it (one event = one line).
    let (body, trailing_newline) = match line.strip_suffix('\n') {
        Some(body) => (body, true),
        None => (line, false),
    };
    let escaped = escape_controls(body);
    let redacted = redact_bearer(&escaped);
    let redacted = redact_jwts(&redacted);
    let mut out = redact_keys(&redacted);
    if trailing_newline {
        out.push('\n');
    }
    out
}

/// Replaces control characters with visible escapes. A trailing `\n` is kept
/// as-is; a `\n` in the middle of the line is escaped like any other control
/// character.
fn escape_controls(line: &str) -> String {
    let (body, trailing_newline) = match line.strip_suffix('\n') {
        Some(body) => (body, true),
        None => (line, false),
    };
    let mut out = String::with_capacity(body.len() + 16);
    for ch in body.chars() {
        match ch {
            '\t' => out.push('\t'),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            _ if ch.is_control() => {
                use std::fmt::Write;
                let _ = write!(out, "\\u{{{:x}}}", ch as u32);
            }
            _ => out.push(ch),
        }
    }
    if trailing_newline {
        out.push('\n');
    }
    out
}

/// True for bytes that may appear inside a base64url segment.
fn is_base64url(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_'
}

/// True for bytes that start a token boundary check: an ASCII alphanumeric or
/// `_` (the key alphabet).
fn is_key_byte(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || byte == b'_'
}

/// Finds `needle` (ASCII) in `haystack` starting at `from`, case-insensitively.
fn find_ascii_ci(haystack: &str, needle: &str, from: usize) -> Option<usize> {
    let bytes = haystack.as_bytes();
    let n = needle.as_bytes();
    if n.len() > bytes.len() {
        return None;
    }
    let mut i = from;
    while i + n.len() <= bytes.len() {
        if bytes[i..i + n.len()].eq_ignore_ascii_case(n) {
            return Some(i);
        }
        i += 1;
    }
    None
}

/// Replaces `Bearer <token>` (any case) with `Bearer [REDACTED]`. The token is
/// the run of non-whitespace characters after the keyword. The keyword keeps
/// the casing used in the line.
fn redact_bearer(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + 16);
    let mut cursor = 0;
    while let Some(at) = find_ascii_ci(line, "bearer", cursor) {
        let before_ok = at == 0 || !is_key_byte(line.as_bytes()[at - 1]);
        let after_keyword = at + "bearer".len();
        let bytes = line.as_bytes();
        let mut token_start = after_keyword;
        while token_start < bytes.len()
            && (bytes[token_start] == b' ' || bytes[token_start] == b'\t')
        {
            token_start += 1;
        }
        let has_token = token_start < bytes.len()
            && !bytes[token_start].is_ascii_whitespace()
            && after_keyword < token_start;
        if before_ok && has_token {
            let mut token_end = token_start;
            while token_end < bytes.len() && !bytes[token_end].is_ascii_whitespace() {
                token_end += 1;
            }
            out.push_str(&line[cursor..at]);
            out.push_str(&line[at..after_keyword]);
            out.push(' ');
            out.push_str(REDACTED);
            cursor = token_end;
        } else {
            // Not a `Bearer <token>` occurrence: copy up to the end of the
            // keyword and keep scanning after it.
            out.push_str(&line[cursor..after_keyword]);
            cursor = after_keyword;
        }
    }
    out.push_str(&line[cursor..]);
    out
}

/// Replaces JWT-shaped tokens (three base64url segments separated by `.`,
/// the first starting with `eyJ`) with `[REDACTED]`.
fn redact_jwts(line: &str) -> String {
    let bytes = line.as_bytes();
    let mut out = String::with_capacity(line.len() + 16);
    let mut cursor = 0;
    let mut i = 0;
    while i + 3 <= bytes.len() {
        let is_start = &bytes[i..i + 3] == b"eyJ" && (i == 0 || !is_base64url(bytes[i - 1]));
        if is_start && let Some(end) = match_jwt(line, i) {
            out.push_str(&line[cursor..i]);
            out.push_str(REDACTED);
            cursor = end;
            i = end;
            continue;
        }
        i += 1;
    }
    out.push_str(&line[cursor..]);
    out
}

/// If a JWT starts at `start` in `line`, returns the index just past its end.
fn match_jwt(line: &str, start: usize) -> Option<usize> {
    let bytes = line.as_bytes();
    let mut i = start;
    // Segment 1: starts with "eyJ", base64url chars.
    let seg1_start = i;
    while i < bytes.len() && is_base64url(bytes[i]) {
        i += 1;
    }
    if i == seg1_start || i >= bytes.len() || bytes[i] != b'.' {
        return None;
    }
    // Segment 2.
    i += 1;
    let seg2_start = i;
    while i < bytes.len() && is_base64url(bytes[i]) {
        i += 1;
    }
    if i == seg2_start || i >= bytes.len() || bytes[i] != b'.' {
        return None;
    }
    // Segment 3.
    i += 1;
    let seg3_start = i;
    while i < bytes.len() && is_base64url(bytes[i]) {
        i += 1;
    }
    if i == seg3_start {
        return None;
    }
    Some(i)
}

/// If a sensitive `key=` pair starts at byte `start` in `line`, returns
/// `(key_len, value_end)` where `value_end` is the exclusive end of the value
/// to replace (the value itself is replaced by [REDACTED]).
fn match_sensitive_key(line: &str, start: usize) -> Option<(usize, usize)> {
    let bytes = line.as_bytes();
    for key in SENSITIVE_KEYS {
        let end = start + key.len();
        if end > bytes.len() {
            continue;
        }
        // Compare bytes, not `&str` slices: `end` may fall inside a multi-byte
        // character (e.g. `città`), and slicing a `&str` there would panic.
        if !bytes[start..end].eq_ignore_ascii_case(key.as_bytes()) {
            continue;
        }
        if bytes.get(end) != Some(&b'=') {
            continue;
        }
        let value_start = end + 1;
        let value_end = value_end(line, value_start);
        return Some((key.len(), value_end));
    }
    None
}

/// Exclusive end of an unquoted value (first space or end of line) or of a
/// double-quoted value (the closing quote, honouring `\"`).
fn value_end(line: &str, value_start: usize) -> usize {
    let bytes = line.as_bytes();
    if bytes.get(value_start) == Some(&b'"') {
        let mut i = value_start + 1;
        while i < bytes.len() {
            match bytes[i] {
                b'\\' => i += 2,
                b'"' => return i + 1,
                _ => i += 1,
            }
        }
        return line.len();
    }
    let mut i = value_start;
    while i < bytes.len() && bytes[i] != b' ' {
        let ch_len = line[i..].chars().next().map_or(1, char::len_utf8);
        i += ch_len;
    }
    i
}

/// Replaces the values of sensitive `key=value` pairs with `[REDACTED]`.
/// Only whole keys (compared case-insensitively) at the start of the line or
/// preceded by a space are considered.
fn redact_keys(line: &str) -> String {
    let mut out = String::with_capacity(line.len() + 16);
    let mut at_boundary = true;
    let mut i = 0;
    while i < line.len() {
        if at_boundary && let Some((key_len, value_end)) = match_sensitive_key(line, i) {
            out.push_str(&line[i..i + key_len]);
            out.push('=');
            out.push_str(REDACTED);
            i = value_end;
            at_boundary = false;
            continue;
        }
        let ch = match line[i..].chars().next() {
            Some(ch) => ch,
            None => break,
        };
        out.push_str(&line[i..i + ch.len_utf8()]);
        at_boundary = ch == ' ';
        i += ch.len_utf8();
    }
    out
}

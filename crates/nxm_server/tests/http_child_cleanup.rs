//! Test infrastructure: dropping an `HttpChild` (as a failing test does before
//! `finish`) kills and reaps the HTTP server, so no server is left running.

mod common;

use std::process::Command;
use std::time::{Duration, Instant};

use common::http::HttpChild;
use common::{TestResult, write_config_with_bind};

/// `kill -0 <pid>` succeeds only while the process exists.
fn alive(pid: u32) -> bool {
    Command::new("kill")
        .args(["-0", &pid.to_string()])
        .status()
        .is_ok_and(|status| status.success())
}

#[test]
fn dropping_http_child_stops_the_server() -> TestResult {
    let home = tempfile::tempdir()?;
    write_config_with_bind(home.path(), "info", "127.0.0.1:0")?;
    let mut child = HttpChild::spawn(home.path(), &["--transport", "http"])?;
    let _addr = child.addr()?;
    let pid = child.pid();
    assert!(alive(pid), "server should be running before the drop");

    drop(child);

    let deadline = Instant::now() + Duration::from_secs(2);
    while alive(pid) {
        if Instant::now() >= deadline {
            let _ = Command::new("kill").args(["-9", &pid.to_string()]).status();
            return Err(format!("server {pid} still running 2 s after the drop").into());
        }
        std::thread::sleep(Duration::from_millis(50));
    }
    Ok(())
}

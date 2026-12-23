//! Tests for `nxm_sec` validation in release builds (without debug_assertions).
//!
//! These tests run with `--config 'profile.dev.debug-assertions=false'` to simulate
//! a release build where `cfg!(debug_assertions) == false`.

use nxm_config::{Config, ConfigError};

#[cfg(not(debug_assertions))]
#[test]
fn nxm_sec_false_in_release_build_rejected() {
    // nxm_sec = false in release build -> rejected on nxm_sec
    let config = Config {
        nxm_sec: false,
        http: nxm_config::HttpConfig {
            bind: "127.0.0.1:8080".to_owned(),
        },
        ..Default::default()
    };
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "nxm_sec"),
        "error should name nxm_sec in release build"
    );
}

#[cfg(not(debug_assertions))]
#[test]
fn nxm_sec_true_in_release_build_ok() {
    // nxm_sec = true in release build -> ok
    let config = Config {
        nxm_sec: true,
        http: nxm_config::HttpConfig {
            bind: "127.0.0.1:8080".to_owned(),
        },
        ..Default::default()
    };
    assert!(config.validate().is_ok());
}

#[cfg(debug_assertions)]
#[test]
fn nxm_sec_false_in_debug_build_ok() {
    // nxm_sec = false in debug build with loopback -> ok
    let config = Config {
        nxm_sec: false,
        http: nxm_config::HttpConfig {
            bind: "127.0.0.1:8080".to_owned(),
        },
        ..Default::default()
    };
    assert!(config.validate().is_ok());
}

#[cfg(debug_assertions)]
#[test]
fn nxm_sec_false_non_loopback_rejected_in_debug_build() {
    // nxm_sec = false + non-loopback -> rejected on nxm_sec even in debug
    let config = Config {
        nxm_sec: false,
        http: nxm_config::HttpConfig {
            bind: "0.0.0.0:8080".to_owned(),
        },
        ..Default::default()
    };
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "nxm_sec"),
        "error should name nxm_sec for non-loopback"
    );
}

#[cfg(debug_assertions)]
#[test]
fn nxm_sec_true_non_loopback_rejected_in_debug_build() {
    // nxm_sec = true + non-loopback -> rejected on http.bind (OAuth not configured)
    let config = Config {
        nxm_sec: true,
        http: nxm_config::HttpConfig {
            bind: "0.0.0.0:8080".to_owned(),
        },
        ..Default::default()
    };
    let result = config.validate();
    assert!(
        matches!(&result, Err(ConfigError::Validation { field }) if field == "http.bind"),
        "error should name http.bind"
    );
}

#![allow(
    clippy::expect_used,
    clippy::unwrap_used,
    reason = "integration tests use explicit assertions and unwrap/expect"
)]

//! Subprocess integration tests for the `axum-example` binary CLI.
//!
//! Each test runs the compiled binary with a scrubbed environment so host shell
//! variables cannot influence flag parsing or startup validation.

use std::process::{Command, Output};

/// Build a command targeting the compiled `axum-example` binary with a cleared environment.
fn binary_command() -> Command {
    let mut command = Command::new(env!("CARGO_BIN_EXE_axum-example"));
    command.env_clear();
    command
}

/// Run the binary with the supplied arguments and environment overrides and return its output.
fn run_binary(args: &[&str], env_vars: &[(&str, &str)]) -> Output {
    let mut command = binary_command();
    command.args(args);
    for (key, value) in env_vars {
        command.env(key, value);
    }
    command.output().expect("axum-example binary should execute")
}

#[test]
fn version_flag_prints_package_version_and_exits_zero() {
    let output = run_binary(&["--version"], &[]);
    assert!(output.status.success(), "expected zero exit for --version");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains(env!("CARGO_PKG_NAME")));
    assert!(stdout.contains(env!("CARGO_PKG_VERSION")));
}

#[test]
fn help_flag_documents_log_and_log_format_flags() {
    let output = run_binary(&["--help"], &[]);
    assert!(output.status.success(), "expected zero exit for --help");
    let stdout = String::from_utf8_lossy(&output.stdout);
    assert!(stdout.contains("--log"));
    assert!(stdout.contains("--log-format"));
}

#[test]
fn invalid_api_env_exits_non_zero_without_echoing_value() {
    let output = run_binary(&[], &[("API_ENV", "not-a-real-environment-secret")]);
    assert!(!output.status.success(), "invalid API_ENV should fail startup");
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(!stderr.contains("not-a-real-environment-secret"));
}

#[test]
fn invalid_rust_log_directive_exits_non_zero() {
    let output = run_binary(&[], &[("RUST_LOG", "axum_example=[invalid")]);
    assert!(!output.status.success(), "invalid RUST_LOG should fail startup");
}

#[test]
fn invalid_log_format_flag_exits_non_zero() {
    let output = run_binary(&["--log-format", "yaml"], &[]);
    assert!(!output.status.success(), "invalid --log-format should fail");
}

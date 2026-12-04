//! Cargo build script, which runs automatically before compilation.
//!
//! Gathers build metadata and exposes it as compile-time env vars,
//! which source code reads with the `env!()` macro.
//! Explicit environment variables (`GIT_COMMIT`, `GIT_BRANCH`, `BUILD_TIME`, `DEPLOY_TAG`)
//! take precedence over shelling out to `git` or `date`, so Docker builds can pass
//! revision metadata via build arguments without copying `.git/` into the build context.

use std::path::Path;
use std::process::Command;

/// Gather build metadata and export it at compile time.
fn main() {
    let name = env!("CARGO_PKG_NAME");
    let version = env!("CARGO_PKG_VERSION");

    let git_hash = env_or_command("GIT_COMMIT", "git", &["rev-parse", "--short", "HEAD"]);
    let git_branch = env_or_command("GIT_BRANCH", "git", &["rev-parse", "--abbrev-ref", "HEAD"]);
    let build_time = env_or_command("BUILD_TIME", "date", &["-u", "+%Y-%m-%d_%H:%M:%S"]);
    let rust_version = command_output_or_unknown("rustc", &["--version"]);
    let tag = non_empty_env("DEPLOY_TAG").unwrap_or_else(|| "local".to_string());

    let version_string = format!("{name} {version} {build_time} {git_branch} {git_hash}");

    println!("cargo:rustc-env=BUILD_TIME={build_time}");
    println!("cargo:rustc-env=DEPLOY_TAG={tag}");
    println!("cargo:rustc-env=GIT_BRANCH={git_branch}");
    println!("cargo:rustc-env=GIT_COMMIT={git_hash}");
    println!("cargo:rustc-env=RUST_VERSION={rust_version}");
    println!("cargo:rustc-env=VERSION_STRING={version_string}");
    println!("cargo:rustc-env=VERSION={version}");

    println!("cargo:rerun-if-changed=build.rs");
    for env_var in ["BUILD_TIME", "DEPLOY_TAG", "GIT_BRANCH", "GIT_COMMIT"] {
        println!("cargo:rerun-if-env-changed={env_var}");
    }
    emit_git_rerun_hints();
}

/// Emit `rerun-if-changed` hints for `.git/HEAD` and its active ref when building inside a Git repo.
fn emit_git_rerun_hints() {
    let head_path = Path::new(".git/HEAD");
    if !head_path.exists() {
        return;
    }
    println!("cargo:rerun-if-changed=.git/HEAD");
    if let Ok(head) = std::fs::read_to_string(head_path)
        && let Some(ref_path) = head.trim().strip_prefix("ref: ")
    {
        let full_ref = Path::new(".git").join(ref_path);
        if full_ref.exists() {
            println!("cargo:rerun-if-changed={}", full_ref.display());
        }
    }
}

/// Read an environment variable, returning `None` when unset or blank.
fn non_empty_env(name: &str) -> Option<String> {
    std::env::var(name)
        .ok()
        .map(|value| value.trim().to_string())
        .filter(|value| !value.is_empty())
}

/// Prefer a non-empty environment variable over running an external command.
fn env_or_command(env_var: &str, program: &str, args: &[&str]) -> String {
    non_empty_env(env_var).unwrap_or_else(|| command_output_or_unknown(program, args))
}

/// Run a command and return its trimmed stdout, or `"unknown"` on failure or empty output.
fn command_output_or_unknown(program: &str, args: &[&str]) -> String {
    Command::new(program)
        .args(args)
        .output()
        .ok()
        .filter(|output| output.status.success())
        .map(|output| String::from_utf8_lossy(&output.stdout).trim().to_string())
        .filter(|value| !value.is_empty())
        .unwrap_or_else(|| "unknown".to_string())
}

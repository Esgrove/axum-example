//! Logging setup and structured logging helpers.
//!
//! The helper macros attach build metadata to each event,
//! so JSON logs can be tied to the exact binary version that emitted them.

use anyhow::{Context, Result};
use tracing_subscriber::EnvFilter;

use crate::types::{LogFormat, LogLevel};
use crate::utils::read_environment_variable;

/// Log at TRACE level with compile-time build metadata attached.
#[macro_export]
macro_rules! log_trace {
    (target: $target:expr, $($arg:tt)+) => {
        tracing::trace!(
            target: $target,
            build_time = $crate::version::BUILD_TIME,
            branch = $crate::version::GIT_BRANCH,
            commit = $crate::version::GIT_COMMIT,
            deploy_tag = $crate::version::DEPLOY_TAG,
            version = $crate::version::PACKAGE_VERSION,
            $($arg)+
        )
    };
    ($($arg:tt)+) => {
        tracing::trace!(
            build_time = $crate::version::BUILD_TIME,
            branch = $crate::version::GIT_BRANCH,
            commit = $crate::version::GIT_COMMIT,
            deploy_tag = $crate::version::DEPLOY_TAG,
            version = $crate::version::PACKAGE_VERSION,
            $($arg)+
        )
    };
}

/// Log at DEBUG level with compile-time build metadata attached.
#[macro_export]
macro_rules! log_debug {
    (target: $target:expr, $($arg:tt)+) => {
        tracing::debug!(
            target: $target,
            build_time = $crate::version::BUILD_TIME,
            branch = $crate::version::GIT_BRANCH,
            commit = $crate::version::GIT_COMMIT,
            deploy_tag = $crate::version::DEPLOY_TAG,
            version = $crate::version::PACKAGE_VERSION,
            $($arg)+
        )
    };
    ($($arg:tt)+) => {
        tracing::debug!(
            build_time = $crate::version::BUILD_TIME,
            branch = $crate::version::GIT_BRANCH,
            commit = $crate::version::GIT_COMMIT,
            deploy_tag = $crate::version::DEPLOY_TAG,
            version = $crate::version::PACKAGE_VERSION,
            $($arg)+
        )
    };
}

/// Log at INFO level with compile-time build metadata attached.
#[macro_export]
macro_rules! log_info {
    (target: $target:expr, $($arg:tt)+) => {
        tracing::info!(
            target: $target,
            build_time = $crate::version::BUILD_TIME,
            branch = $crate::version::GIT_BRANCH,
            commit = $crate::version::GIT_COMMIT,
            deploy_tag = $crate::version::DEPLOY_TAG,
            version = $crate::version::PACKAGE_VERSION,
            $($arg)+
        )
    };
    ($($arg:tt)+) => {
        tracing::info!(
            build_time = $crate::version::BUILD_TIME,
            branch = $crate::version::GIT_BRANCH,
            commit = $crate::version::GIT_COMMIT,
            deploy_tag = $crate::version::DEPLOY_TAG,
            version = $crate::version::PACKAGE_VERSION,
            $($arg)+
        )
    };
}

/// Log at WARN level with compile-time build metadata attached.
#[macro_export]
macro_rules! log_warn {
    (target: $target:expr, $($arg:tt)+) => {
        tracing::warn!(
            target: $target,
            build_time = $crate::version::BUILD_TIME,
            branch = $crate::version::GIT_BRANCH,
            commit = $crate::version::GIT_COMMIT,
            deploy_tag = $crate::version::DEPLOY_TAG,
            version = $crate::version::PACKAGE_VERSION,
            $($arg)+
        )
    };
    ($($arg:tt)+) => {
        tracing::warn!(
            build_time = $crate::version::BUILD_TIME,
            branch = $crate::version::GIT_BRANCH,
            commit = $crate::version::GIT_COMMIT,
            deploy_tag = $crate::version::DEPLOY_TAG,
            version = $crate::version::PACKAGE_VERSION,
            $($arg)+
        )
    };
}

/// Log at ERROR level with compile-time build metadata attached.
#[macro_export]
macro_rules! log_error {
    (target: $target:expr, $($arg:tt)+) => {
        tracing::error!(
            target: $target,
            build_time = $crate::version::BUILD_TIME,
            branch = $crate::version::GIT_BRANCH,
            commit = $crate::version::GIT_COMMIT,
            deploy_tag = $crate::version::DEPLOY_TAG,
            version = $crate::version::PACKAGE_VERSION,
            $($arg)+
        )
    };
    ($($arg:tt)+) => {
        tracing::error!(
            build_time = $crate::version::BUILD_TIME,
            branch = $crate::version::GIT_BRANCH,
            commit = $crate::version::GIT_COMMIT,
            deploy_tag = $crate::version::DEPLOY_TAG,
            version = $crate::version::PACKAGE_VERSION,
            $($arg)+
        )
    };
}

pub use crate::{log_debug, log_error, log_info, log_trace, log_warn};

/// Build an [`EnvFilter`] from an optional `RUST_LOG` value and optional CLI level override.
///
/// # Errors
///
/// Returns an error when the provided `RUST_LOG` filter expression is malformed.
pub fn build_env_filter(rust_log: Option<&str>, log_level: Option<LogLevel>) -> Result<EnvFilter> {
    let mut filter = match rust_log {
        Some(raw) => EnvFilter::try_new(raw).with_context(|| format!("invalid RUST_LOG filter `{raw}`"))?,
        None => EnvFilter::new("info"),
    };
    if let Some(level) = log_level {
        filter = filter.add_directive(level.to_filter().into());
    }
    Ok(filter)
}

/// Initialize global `tracing` subscriber.
///
/// JSON output is meant for log aggregators in deployed environments.
/// Local runs default to a colored, human-readable formatter unless overridden via `LOG_FORMAT`.
///
/// # Errors
///
/// Returns an error when `RUST_LOG` is malformed or a global subscriber is already installed.
pub fn initialize_logging(log_level: Option<LogLevel>, log_format: LogFormat) -> Result<()> {
    let rust_log = read_environment_variable(EnvFilter::DEFAULT_ENV);
    let filter = build_env_filter(rust_log.as_deref(), log_level)?;

    match log_format {
        LogFormat::Json => tracing_subscriber::fmt()
            .json()
            .flatten_event(true)
            .with_span_list(false)
            .with_env_filter(filter)
            .with_target(true)
            .with_level(true)
            .with_ansi(false)
            .without_time()
            .try_init()
            .map_err(|err| anyhow::anyhow!("failed to initialize JSON logging subscriber: {err}")),
        LogFormat::Pretty => tracing_subscriber::fmt()
            .with_env_filter(filter)
            .with_target(true)
            .with_ansi(true)
            .with_level(true)
            .with_file(true)
            .with_line_number(true)
            .try_init()
            .map_err(|err| anyhow::anyhow!("failed to initialize pretty logging subscriber: {err}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    use std::io::{self, Write};
    use std::sync::{Arc, Mutex};

    use serde_json::Value;
    use tracing_subscriber::fmt::MakeWriter;

    use crate::version;

    /// Shared log capture used only by an explicitly scoped tracing subscriber.
    #[derive(Clone, Default)]
    struct LogBuffer(Arc<Mutex<Vec<u8>>>);

    impl Write for LogBuffer {
        /// Append formatted log bytes without installing a global subscriber.
        fn write(&mut self, buffer: &[u8]) -> io::Result<usize> {
            self.0.lock().expect("log buffer lock").extend_from_slice(buffer);
            Ok(buffer.len())
        }

        /// In-memory buffer has no external sink to flush.
        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'writer> MakeWriter<'writer> for LogBuffer {
        type Writer = Self;

        /// Hand the formatter a cloned handle to the shared capture buffer.
        fn make_writer(&'writer self) -> Self::Writer {
            self.clone()
        }
    }

    #[test]
    fn build_env_filter_rejects_malformed_rust_log() {
        assert!(build_env_filter(None, Some(LogLevel::Debug)).is_ok());
        assert!(build_env_filter(Some("axum_example=debug,warn"), None).is_ok());
        assert!(build_env_filter(Some("invalid[directive"), None).is_err());
    }

    #[test]
    fn macros_attach_metadata_and_preserve_targets() {
        let buffer = LogBuffer::default();
        let subscriber = tracing_subscriber::fmt()
            .json()
            .flatten_event(true)
            .without_time()
            .with_max_level(tracing::Level::TRACE)
            .with_writer(buffer.clone())
            .finish();

        tracing::subscriber::with_default(subscriber, || {
            crate::log_trace!(target: "explicit", operation = "trace", "trace log");
            crate::log_debug!(target: "explicit", operation = "debug", "debug log");
            crate::log_info!(target: "explicit", operation = "info", "info log");
            crate::log_warn!(target: "explicit", operation = "warn", "warn log");
            crate::log_error!(target: "explicit", operation = "error", "error log");
            crate::log_trace!(operation = "trace", "default target");
            crate::log_debug!(operation = "debug", "default target");
            crate::log_info!(operation = "info", "default target");
            crate::log_warn!(operation = "warn", "default target");
            crate::log_error!(operation = "error", "default target");
        });

        let bytes = buffer.0.lock().expect("log buffer lock").clone();
        let output = String::from_utf8(bytes).expect("logs should be UTF-8");
        let entries: Vec<Value> = output
            .lines()
            .map(|line| serde_json::from_str(line).expect("JSON log"))
            .collect();
        assert_eq!(entries.len(), 10);
        for (index, entry) in entries.iter().enumerate() {
            assert_eq!(entry["build_time"], version::BUILD_TIME);
            assert_eq!(entry["branch"], version::GIT_BRANCH);
            assert_eq!(entry["commit"], version::GIT_COMMIT);
            assert_eq!(entry["deploy_tag"], version::DEPLOY_TAG);
            assert_eq!(entry["version"], version::PACKAGE_VERSION);
            assert!(entry["operation"].is_string());
            if index < 5 {
                assert_eq!(entry["target"], "explicit");
            }
        }
    }
}

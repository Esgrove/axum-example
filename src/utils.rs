//! Shared utility functions.
//!
//! Small cross-cutting helpers that do not belong to a specific route or service module,
//! such as socket address parsing, environment variable reading, saturating counters,
//! and shutdown signal handling.

use std::env;
use std::net::{IpAddr, Ipv4Addr, SocketAddr};
use std::sync::atomic::{AtomicU64, Ordering};
use std::time::Duration;

use anyhow::{Context, Result};
use tokio::signal;

/// Increment an atomic counter, saturating at [`u64::MAX`], and return the updated value.
///
/// `AtomicU64` has no built-in "add but stop at the maximum" operation,
/// so this uses a small compare-and-swap loop.
/// Use this for counters whose updated value the caller reads back,
/// where `fetch_add(1) + 1` would be an overflowing addition.
///
/// # Examples
///
/// ```rust
/// # use std::sync::atomic::AtomicU64;
/// # use axum_example::utils::increment_saturating;
/// let counter = AtomicU64::new(u64::MAX - 1);
/// assert_eq!(increment_saturating(&counter), u64::MAX);
/// assert_eq!(increment_saturating(&counter), u64::MAX);
/// ```
#[inline]
pub fn increment_saturating(counter: &AtomicU64) -> u64 {
    let mut current_value = counter.load(Ordering::Relaxed);
    loop {
        let next_value = current_value.saturating_add(1);
        match counter.compare_exchange_weak(current_value, next_value, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return next_value,
            Err(updated_value) => current_value = updated_value,
        }
    }
}

/// Decrement an atomic counter without allowing it to underflow, and return the updated value.
///
/// The returned value is the count this call published,
/// so callers reporting a gauge do not need a second load that another thread could have changed.
///
/// # Examples
///
/// ```rust
/// # use std::sync::atomic::AtomicU64;
/// # use axum_example::utils::decrement_saturating;
/// let counter = AtomicU64::new(2);
/// assert_eq!(decrement_saturating(&counter), 1);
/// assert_eq!(decrement_saturating(&counter), 0);
/// assert_eq!(decrement_saturating(&counter), 0);
/// ```
#[inline]
pub fn decrement_saturating(counter: &AtomicU64) -> u64 {
    let mut current_value = counter.load(Ordering::Relaxed);
    while current_value > 0 {
        let next_value = current_value.saturating_sub(1);
        match counter.compare_exchange_weak(current_value, next_value, Ordering::Relaxed, Ordering::Relaxed) {
            Ok(_) => return next_value,
            Err(updated_value) => current_value = updated_value,
        }
    }
    0
}

/// Convert a duration to whole milliseconds, saturating at [`u64::MAX`].
///
/// [`Duration::as_millis`] returns `u128`,
/// while logs, metrics, and public schemas in this crate use `u64`.
#[must_use]
#[inline]
pub fn duration_millis(duration: Duration) -> u64 {
    u64::try_from(duration.as_millis()).unwrap_or(u64::MAX)
}

/// Build the socket address the HTTP server should bind.
///
/// A missing host binds to `127.0.0.1`.
/// An explicitly provided host must parse as an IP address.
///
/// # Errors
///
/// Returns an error when `host` is set but is not a valid IPv4 or IPv6 address.
///
/// # Examples
///
/// ```rust
/// # use axum_example::utils::get_address;
/// let address = get_address(None, 3000).expect("default address should parse");
/// assert_eq!(address.to_string(), "127.0.0.1:3000");
/// assert!(get_address(Some("not-an-ip".to_string()), 3000).is_err());
/// ```
pub fn get_address(host: Option<String>, port: u16) -> Result<SocketAddr> {
    let ip = match host {
        Some(ip_string) => ip_string
            .trim()
            .parse::<IpAddr>()
            .with_context(|| format!("invalid host IP `{ip_string}`"))?,
        None => IpAddr::V4(Ipv4Addr::LOCALHOST),
    };
    Ok(SocketAddr::new(ip, port))
}

/// Read an environment variable.
///
/// Values are trimmed before returning.
/// Empty or whitespace-only strings are treated the same as missing values.
#[must_use]
pub fn read_environment_variable(name: &str) -> Option<String> {
    env::var(name).ok().and_then(|value| normalize_env_value(&value))
}

/// Trim an environment variable value and treat blank text as absent.
fn normalize_env_value(value: &str) -> Option<String> {
    let trimmed = value.trim();
    (!trimmed.is_empty()).then(|| trimmed.to_string())
}

/// Truncate the input to at most `limit` bytes without splitting a UTF-8 code point.
///
/// `marker` is appended only when something was actually removed.
/// The cut point walks back to the nearest character boundary,
/// which can land a few bytes below `limit` when multi-byte characters straddle it.
///
/// # Examples
///
/// ```rust
/// # use axum_example::utils::truncate_at_char_boundary;
/// assert_eq!(truncate_at_char_boundary("short", 10, "…"), "short");
/// assert_eq!(truncate_at_char_boundary("hello world", 5, "…"), "hello…");
/// assert_eq!(truncate_at_char_boundary("ååå", 3, "…"), "å…");
/// ```
#[must_use]
pub fn truncate_at_char_boundary(input: &str, limit: usize, marker: &str) -> String {
    if input.len() <= limit {
        return input.to_string();
    }
    let end = input.floor_char_boundary(limit);
    let mut truncated = input.get(..end).unwrap_or_default().to_string();
    truncated.push_str(marker);
    truncated
}

/// Register OS shutdown signal handlers eagerly and return a future that resolves on `SIGINT` or `SIGTERM`.
///
/// Eager registration surfaces signal-handler installation errors at startup
/// rather than panicking when the process tries to shut down.
///
/// # Errors
///
/// Returns an error if the platform `SIGTERM` handler cannot be installed.
pub fn shutdown_signal() -> Result<impl std::future::Future<Output = ()>> {
    #[cfg(unix)]
    let mut terminate = signal::unix::signal(signal::unix::SignalKind::terminate())
        .context("failed to install SIGTERM signal handler")?;

    Ok(async move {
        let ctrl_c = async {
            if let Err(error) = signal::ctrl_c().await {
                crate::logging::log_warn!(%error, "Ctrl+C signal listener failed");
                std::future::pending::<()>().await;
            }
        };

        #[cfg(unix)]
        let terminate_future = async {
            let _ = terminate.recv().await;
        };

        #[cfg(not(unix))]
        let terminate_future = std::future::pending::<()>();

        tokio::select! {
            () = ctrl_c => {},
            () = terminate_future => {},
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn get_address_defaults_to_loopback_when_host_missing() {
        let address = get_address(None, 3000).expect("default address should parse");
        assert_eq!(address.to_string(), "127.0.0.1:3000");
    }

    #[test]
    fn get_address_uses_explicit_ipv4_and_ipv6_hosts() {
        let address = get_address(Some("0.0.0.0".to_string()), 8080).expect("ipv4 host should parse");
        assert_eq!(address.to_string(), "0.0.0.0:8080");
        let address = get_address(Some(" ::1 ".to_string()), 4444).expect("ipv6 host should parse");
        assert_eq!(address.to_string(), "[::1]:4444");
    }

    #[test]
    fn get_address_rejects_non_ip_hosts() {
        for host in ["", "not-an-ip", "localhost"] {
            let error = get_address(Some(host.to_string()), 8080).expect_err("non-IP host should error");
            assert!(error.to_string().contains(host));
        }
    }

    #[test]
    fn saturating_counters_stop_at_bounds() {
        let counter = AtomicU64::new(1);
        assert_eq!(decrement_saturating(&counter), 0);
        assert_eq!(decrement_saturating(&counter), 0);

        let counter = AtomicU64::new(u64::MAX.saturating_sub(1));
        assert_eq!(increment_saturating(&counter), u64::MAX);
        assert_eq!(increment_saturating(&counter), u64::MAX);
    }

    #[test]
    fn duration_millis_converts_and_saturates() {
        assert_eq!(duration_millis(Duration::from_millis(1234)), 1234);
        assert_eq!(duration_millis(Duration::MAX), u64::MAX);
    }

    #[test]
    fn truncate_at_char_boundary_respects_limit_and_utf8() {
        assert_eq!(truncate_at_char_boundary("exact", 5, "…"), "exact");
        assert_eq!(truncate_at_char_boundary("äääää", 5, "…"), "ää…");
        assert_eq!(truncate_at_char_boundary("ä", 1, "…"), "…");
    }

    #[test]
    fn read_environment_variable_reads_existing_and_normalizes_values() {
        assert_eq!(
            read_environment_variable("CARGO_PKG_NAME").as_deref(),
            Some("axum-example")
        );
        assert_eq!(
            read_environment_variable("AXUM_EXAMPLE_DEFINITELY_UNSET_VAR_9911"),
            None
        );
        assert_eq!(normalize_env_value(""), None);
        assert_eq!(normalize_env_value("   \n\t "), None);
        assert_eq!(normalize_env_value(" value\n"), Some("value".to_string()));
    }

    mod proptests {
        use super::*;
        use proptest::prelude::*;
        use std::net::{IpAddr, Ipv4Addr, Ipv6Addr};

        proptest! {
            #![proptest_config(ProptestConfig {
                failure_persistence: None,
                ..ProptestConfig::default()
            })]

            #[test]
            fn truncate_at_char_boundary_preserves_utf8_prefix_and_bounds(
                input in "\\PC{0,128}",
                limit in 0_usize..=160,
                marker in ".{0,8}",
            ) {
                let output = truncate_at_char_boundary(&input, limit, &marker);
                if input.len() <= limit {
                    prop_assert_eq!(output, input);
                } else {
                    prop_assert!(output.ends_with(&marker));
                    let prefix_len = output.len().saturating_sub(marker.len());
                    let prefix = output.get(..prefix_len).expect("valid prefix slice");
                    prop_assert!(prefix.len() <= limit);
                    prop_assert!(input.starts_with(prefix));
                    if let Some(next_char) = input.get(prefix.len()..).and_then(|rest| rest.chars().next()) {
                        prop_assert!(prefix.len().saturating_add(next_char.len_utf8()) > limit);
                    }
                }
            }

            #[test]
            fn get_address_round_trips_any_ipv4_or_ipv6_with_padding(
                is_v6 in prop::bool::ANY,
                octets in any::<[u8; 4]>(),
                segments in any::<[u16; 8]>(),
                port in any::<u16>(),
                leading_spaces in 0_usize..=3,
                trailing_spaces in 0_usize..=3,
            ) {
                let ip = if is_v6 {
                    IpAddr::V6(Ipv6Addr::from(segments))
                } else {
                    IpAddr::V4(Ipv4Addr::from(octets))
                };
                let padded = format!("{}{}{}", " ".repeat(leading_spaces), ip, " ".repeat(trailing_spaces));
                let parsed = get_address(Some(padded), port).expect("valid IP should parse");
                prop_assert_eq!(parsed, SocketAddr::new(ip, port));
            }

            #[test]
            fn saturating_counters_match_u64_saturating_ops(initial in any::<u64>()) {
                let inc = AtomicU64::new(initial);
                prop_assert_eq!(increment_saturating(&inc), initial.saturating_add(1));

                let dec = AtomicU64::new(initial);
                prop_assert_eq!(decrement_saturating(&dec), initial.saturating_sub(1));
            }

            #[test]
            fn duration_millis_saturates_monotonically(secs in any::<u64>(), nanos in 0_u32..1_000_000_000) {
                let duration = Duration::new(secs, nanos);
                let millis = duration_millis(duration);
                let expected = u64::try_from(duration.as_millis()).unwrap_or(u64::MAX);
                prop_assert_eq!(millis, expected);
            }
        }
    }
}

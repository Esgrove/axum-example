//! Bounded route, rate-limit area, and error classifications shared by telemetry and logging.
//!
//! Mapping incoming paths and status codes into finite label sets prevents
//! unbounded metric cardinality and avoids leaking raw URLs into metrics.

/// Bounded route labels accepted by HTTP metrics and structured logs.
pub const ROUTE_LABELS: &[&str] = &[
    "/",
    "/health",
    "/status",
    "/metrics",
    "/version",
    "/item",
    "/items",
    "/items/{name}",
    "/admin/clear_items",
    "/admin/remove/{name}",
    "/api-docs/openapi.json",
    "/doc",
    "/docs",
    "/scalar",
    "/redoc",
    "/rapidoc",
    "unmatched",
];

/// Route label used when a request does not match a known endpoint.
pub const UNMATCHED_ROUTE: &str = "unmatched";

/// Bounded rate-limit area labels.
#[cfg(any(test, feature = "fuzzing"))]
pub const RATE_LIMIT_AREAS: &[&str] = &["admin", "mcp", "public"];

/// Generic operational HTTP failure category for error metrics and logs.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ErrorKind {
    /// Request exceeded the configured server timeout (`408` or `504`).
    Timeout,
    /// Request failed authentication or authorization (`401` or `403`).
    Auth,
    /// Request was rejected by the rate limiter (`429`).
    RateLimited,
    /// Other `4xx` client error.
    Client,
    /// Other `5xx` server error.
    Server,
}

impl ErrorKind {
    /// Classify an HTTP status code into an optional bounded error category.
    #[must_use]
    pub const fn from_status(status: u16) -> Option<Self> {
        match status {
            401 | 403 => Some(Self::Auth),
            408 | 504 => Some(Self::Timeout),
            429 => Some(Self::RateLimited),
            400..=499 => Some(Self::Client),
            500..=599 => Some(Self::Server),
            _ => None,
        }
    }

    /// Return the stable, low-cardinality label for this error kind.
    #[must_use]
    pub const fn as_label(self) -> &'static str {
        match self {
            Self::Timeout => "timeout",
            Self::Auth => "auth",
            Self::RateLimited => "rate_limited",
            Self::Client => "client",
            Self::Server => "server",
        }
    }
}

/// Classify a matched route pattern or request path into a fixed-cardinality route label.
///
/// Unmatched paths share [`UNMATCHED_ROUTE`], preventing unbounded metric series
/// and avoiding raw URL disclosure.
#[must_use]
pub fn classify_route(route_or_path: &str) -> &'static str {
    if let Some(exact) = ROUTE_LABELS.iter().copied().find(|label| *label == route_or_path) {
        return exact;
    }
    if matches_segment_prefix(route_or_path, "/doc") {
        return "/doc";
    }
    UNMATCHED_ROUTE
}

/// Classify a request path into a bounded rate-limit area label.
///
/// Uses whole-segment prefix matching so paths like `/administrator` or `/mcptest`
/// stay in `"public"` instead of colliding with `/admin` or `/mcp`.
#[must_use]
pub fn classify_rate_limit_area(path: &str) -> &'static str {
    if matches_segment_prefix(path, "/admin") {
        "admin"
    } else if matches_segment_prefix(path, "/mcp") {
        "mcp"
    } else {
        "public"
    }
}

/// Return `true` when `path` equals `prefix` or starts with `prefix` followed by `/`.
fn matches_segment_prefix(path: &str, prefix: &str) -> bool {
    path.strip_prefix(prefix)
        .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn known_routes_map_to_themselves() {
        for label in ROUTE_LABELS {
            assert_eq!(classify_route(label), *label);
        }
        assert_eq!(classify_route("/doc/swagger-ui.css"), "/doc");
    }

    #[test]
    fn unknown_and_prefix_colliding_paths_are_unmatched() {
        assert_eq!(classify_route("/private/user/123"), UNMATCHED_ROUTE);
        assert_eq!(classify_route("/docs-extra"), UNMATCHED_ROUTE);
        assert_eq!(classify_route("/health/extra"), UNMATCHED_ROUTE);
    }

    #[test]
    fn rate_limit_area_uses_whole_segment_matching() {
        assert_eq!(RATE_LIMIT_AREAS, &["admin", "mcp", "public"]);
        assert_eq!(classify_rate_limit_area("/admin"), "admin");
        assert_eq!(classify_rate_limit_area("/admin/clear_items"), "admin");
        assert_eq!(classify_rate_limit_area("/administrator"), "public");
        assert_eq!(classify_rate_limit_area("/mcp"), "mcp");
        assert_eq!(classify_rate_limit_area("/mcp/tools"), "mcp");
        assert_eq!(classify_rate_limit_area("/mcptest"), "public");
        assert_eq!(classify_rate_limit_area("/items"), "public");
    }

    #[test]
    fn error_kind_partitions_error_statuses() {
        assert_eq!(ErrorKind::from_status(200), None);
        assert_eq!(ErrorKind::from_status(302), None);
        assert_eq!(ErrorKind::from_status(401), Some(ErrorKind::Auth));
        assert_eq!(ErrorKind::from_status(403), Some(ErrorKind::Auth));
        assert_eq!(ErrorKind::from_status(408), Some(ErrorKind::Timeout));
        assert_eq!(ErrorKind::from_status(429), Some(ErrorKind::RateLimited));
        assert_eq!(ErrorKind::from_status(404), Some(ErrorKind::Client));
        assert_eq!(ErrorKind::from_status(503), Some(ErrorKind::Server));
        assert_eq!(ErrorKind::from_status(504), Some(ErrorKind::Timeout));
        assert_eq!(ErrorKind::from_status(600), None);
    }

    mod proptests {
        use super::*;
        use proptest::prelude::*;

        proptest! {
            #![proptest_config(ProptestConfig {
                failure_persistence: None,
                ..ProptestConfig::default()
            })]

            #[test]
            fn classify_route_always_returns_a_bounded_label(path in "\\PC{0,128}") {
                let label = classify_route(&path);
                prop_assert!(ROUTE_LABELS.contains(&label));
            }

            #[test]
            fn classify_rate_limit_area_always_returns_a_bounded_area(path in "\\PC{0,128}") {
                let area = classify_rate_limit_area(&path);
                prop_assert!(RATE_LIMIT_AREAS.contains(&area));
            }

            #[test]
            fn error_kind_matches_http_status_ranges(status in any::<u16>()) {
                let kind = ErrorKind::from_status(status);
                if (400..=599).contains(&status) {
                    prop_assert!(kind.is_some());
                } else {
                    prop_assert_eq!(kind, None);
                }
            }
        }
    }
}

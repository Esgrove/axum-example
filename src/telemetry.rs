//! OpenTelemetry metric export and provider lifecycle.
//!
//! A Prometheus reader is always attached so `/metrics` can scrape the same instruments that optional OTLP export uses.
//! OTLP push export is enabled only when a non-blank OTLP endpoint env var is present.

use std::collections::BTreeMap;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, RwLock};
use std::time::Duration;

use anyhow::{Context, Result};
use opentelemetry::KeyValue;
use opentelemetry::metrics::noop::NoopMeterProvider;
use opentelemetry::metrics::{Counter, Histogram, Meter, MeterProvider as _, ObservableGauge};
use opentelemetry_otlp::MetricExporter;
use opentelemetry_sdk::Resource;
use opentelemetry_sdk::metrics::SdkMeterProvider;
use prometheus::{Encoder, Registry, TextEncoder};

use crate::classification::{ErrorKind, classify_rate_limit_area};
use crate::logging::{log_info, log_warn};
use crate::types::Environment;
use crate::utils::{decrement_saturating, duration_millis, increment_saturating, read_environment_variable};
use crate::version;

/// Environment variable that points the app at an OTLP collector endpoint.
pub const OTEL_EXPORTER_OTLP_ENDPOINT_ENV_VAR: &str = "OTEL_EXPORTER_OTLP_ENDPOINT";

/// Signal-specific endpoint override for OTLP metrics.
pub const OTEL_EXPORTER_OTLP_METRICS_ENDPOINT_ENV_VAR: &str = "OTEL_EXPORTER_OTLP_METRICS_ENDPOINT";

const INSTRUMENTATION_SCOPE: &str = "axum-example";
const SERVICE_NAME: &str = "axum-example";
const UNKNOWN_METHOD: &str = "unknown";

/// OpenTelemetry provider lifecycle plus shared metric instruments.
#[derive(Debug)]
pub struct Telemetry {
    provider: Mutex<Option<SdkMeterProvider>>,
    registry: Registry,
    metrics: Arc<TelemetryMetrics>,
}

/// OpenTelemetry instruments used by the example API.
#[derive(Clone, Debug)]
pub struct TelemetryMetrics {
    requests_started: Counter<u64>,
    requests_completed: Counter<u64>,
    requests_cancelled: Counter<u64>,
    request_duration_ms: Histogram<u64>,
    #[expect(
        dead_code,
        reason = "the provider owns the callback, the handle documents and retains the observable instrument"
    )]
    in_progress_requests: ObservableGauge<u64>,
    in_progress_by_route: Arc<InProgressByRoute>,
    errors: Counter<u64>,
    rate_limited: Counter<u64>,
}

/// Fields recorded when a request completes.
#[derive(Debug, Clone, Copy)]
pub struct CompletedRequestMetric<'request> {
    /// Bounded route classification, never a raw incoming URL.
    pub route: &'static str,
    /// HTTP method used by the inbound request.
    pub method: &'request str,
    /// HTTP status returned to the caller.
    pub status: u16,
    /// End-to-end request latency observed by the middleware.
    pub latency: Duration,
    /// Optional bounded failure category for 4xx/5xx responses.
    pub error: Option<ErrorKind>,
}

/// Independent per-route in-flight counts retained after settling so the gauge publishes zero.
#[derive(Debug, Default)]
struct InProgressByRoute(RwLock<BTreeMap<&'static str, Arc<AtomicU64>>>);

impl Telemetry {
    /// Initialize OpenTelemetry metrics from environment configuration.
    ///
    /// Prometheus scrape export is always initialized for `/metrics`.
    /// OTLP push export is added only when `OTEL_EXPORTER_OTLP_ENDPOINT`
    /// or `OTEL_EXPORTER_OTLP_METRICS_ENDPOINT` is set to a non-blank value.
    ///
    /// # Errors
    ///
    /// Returns an error when an exporter cannot be built.
    pub fn from_env(environment: Environment) -> Result<Self> {
        Self::new(environment, otlp_metrics_enabled(read_environment_variable))
    }

    /// Build a telemetry handle without OTLP push export.
    ///
    /// Building the Prometheus exporter only fails if the registry rejects the collector,
    /// which cannot happen with a fresh registry.
    /// In that case, this falls back to a genuinely no-op provider so tests and tools still work.
    #[must_use]
    pub fn noop() -> Self {
        Self::new(Environment::Local, false).unwrap_or_else(|err| {
            log_warn!(error = %err, "failed to build Prometheus exporter, metrics will not be exported");
            let meter = NoopMeterProvider::new().meter(INSTRUMENTATION_SCOPE);
            Self {
                provider: Mutex::new(None),
                registry: Registry::new(),
                metrics: Arc::new(TelemetryMetrics::new(&meter)),
            }
        })
    }

    /// Return the shared metric instruments.
    #[must_use]
    pub fn metrics(&self) -> Arc<TelemetryMetrics> {
        Arc::clone(&self.metrics)
    }

    /// Render the current OpenTelemetry metrics as Prometheus text.
    ///
    /// # Errors
    ///
    /// Returns an error when encoding the gathered metric families fails.
    pub fn render_prometheus(&self) -> Result<(String, String)> {
        let encoder = TextEncoder::new();
        let metric_families = self.registry.gather();
        let mut buffer = Vec::new();
        encoder
            .encode(&metric_families, &mut buffer)
            .context("failed to encode Prometheus metrics")?;
        let body = String::from_utf8(buffer).context("Prometheus encoder returned non-UTF-8 data")?;
        Ok((body, encoder.format_type().to_string()))
    }

    /// Flush and shut down the configured provider without blocking a Tokio worker thread.
    ///
    /// Repeated calls are harmless because the provider is taken on the first call.
    /// Dropping without explicit shutdown uses a best-effort background thread instead.
    ///
    /// # Errors
    ///
    /// Returns an error if the blocking shutdown task fails or the SDK cannot flush and stop.
    pub async fn shutdown(&self) -> Result<()> {
        let Some(provider) = self.take_provider() else {
            return Ok(());
        };
        tokio::task::spawn_blocking(move || provider.shutdown())
            .await
            .context("OpenTelemetry shutdown task failed")?
            .context("failed to shut down OpenTelemetry metrics provider")
    }

    /// Claim provider ownership once without holding a lock across async or blocking work.
    fn take_provider(&self) -> Option<SdkMeterProvider> {
        self.provider
            .lock()
            .unwrap_or_else(|poisoned| {
                self.provider.clear_poison();
                poisoned.into_inner()
            })
            .take()
    }

    /// Build a meter provider with a Prometheus reader and optional OTLP periodic exporter.
    fn new(environment: Environment, enable_otlp: bool) -> Result<Self> {
        let registry = Registry::new();
        let prometheus_exporter = opentelemetry_prometheus::exporter()
            .with_registry(registry.clone())
            .without_counter_suffixes()
            .build()
            .context("failed to build Prometheus metric exporter")?;

        let resource = Resource::builder()
            .with_service_name(SERVICE_NAME)
            .with_attributes([
                KeyValue::new("service.version", version::PACKAGE_VERSION),
                KeyValue::new("deployment.environment.name", environment.to_string()),
            ])
            .build();

        let mut provider_builder = SdkMeterProvider::builder()
            .with_reader(prometheus_exporter)
            .with_resource(resource);

        if enable_otlp {
            let otlp_exporter = MetricExporter::builder()
                .with_tonic()
                .build()
                .context("failed to build OTLP metric exporter")?;
            provider_builder = provider_builder.with_periodic_exporter(otlp_exporter);
            log_info!(%environment, "OpenTelemetry OTLP metrics enabled");
        }

        let provider = provider_builder.build();
        let meter = provider.meter(INSTRUMENTATION_SCOPE);
        let metrics = Arc::new(TelemetryMetrics::new(&meter));

        Ok(Self {
            provider: Mutex::new(Some(provider)),
            registry,
            metrics,
        })
    }
}

impl Default for Telemetry {
    fn default() -> Self {
        Self::noop()
    }
}

impl Drop for Telemetry {
    /// Run last-resort provider cleanup on a dedicated OS thread without blocking an async executor.
    fn drop(&mut self) {
        let Some(provider) = self.take_provider() else {
            return;
        };
        let shutdown = std::thread::Builder::new()
            .name("otel-metrics-shutdown".to_string())
            .spawn(move || {
                if let Err(error) = provider.shutdown() {
                    log_warn!(%error, "best-effort OpenTelemetry metrics shutdown failed");
                }
            });
        if let Err(error) = shutdown {
            log_warn!(%error, "could not start best-effort OpenTelemetry metrics shutdown");
        }
    }
}

impl TelemetryMetrics {
    /// Build all metric instruments from the supplied meter.
    #[must_use]
    pub fn new(meter: &Meter) -> Self {
        let in_progress_by_route = Arc::new(InProgressByRoute::default());
        let observed_in_progress = Arc::clone(&in_progress_by_route);
        let in_progress_requests = meter
            .u64_observable_gauge("axum_example_http_in_progress_requests")
            .with_description("HTTP requests currently in progress.")
            .with_unit("1")
            .with_callback(move |observer| {
                for (route, count) in observed_in_progress.snapshot() {
                    observer.observe(count, &[KeyValue::new("route", route)]);
                }
            })
            .build();

        Self {
            requests_started: meter
                .u64_counter("axum_example_http_requests_started_total")
                .with_description("HTTP requests that started.")
                .with_unit("1")
                .build(),
            requests_completed: meter
                .u64_counter("axum_example_http_requests_completed_total")
                .with_description("HTTP requests that completed.")
                .with_unit("1")
                .build(),
            requests_cancelled: meter
                .u64_counter("axum_example_http_requests_cancelled_total")
                .with_description("HTTP requests dropped before producing a response.")
                .with_unit("1")
                .build(),
            request_duration_ms: meter
                .u64_histogram("axum_example_http_request_duration_ms")
                .with_description("HTTP request duration.")
                .with_unit("ms")
                .build(),
            in_progress_requests,
            in_progress_by_route,
            errors: meter
                .u64_counter("axum_example_http_errors_total")
                .with_description("Completed HTTP requests with error status codes.")
                .with_unit("1")
                .build(),
            rate_limited: meter
                .u64_counter("axum_example_http_rate_limited_total")
                .with_description("HTTP requests rejected by the rate limiter.")
                .with_unit("1")
                .build(),
        }
    }

    /// Record an HTTP request starting and increment the per-route in-flight gauge.
    pub fn record_request_started(&self, route: &'static str, method: &str) {
        self.requests_started.add(1, &request_attributes(route, method));
        increment_saturating(&self.in_progress_by_route.counter(route));
    }

    /// Record an HTTP request completing.
    ///
    /// Completion does not release its gauge slot because the middleware drop guard owns it.
    pub fn record_request_completed(&self, metric: CompletedRequestMetric<'_>) {
        let attributes = completed_request_attributes(metric.route, metric.method, metric.status);
        self.requests_completed.add(1, &attributes);
        self.request_duration_ms
            .record(duration_millis(metric.latency), &attributes);

        if let Some(error) = metric.error {
            let [route, method, status_class_attr, status_code] = attributes;
            self.errors.add(
                1,
                &[
                    route,
                    method,
                    status_class_attr,
                    status_code,
                    KeyValue::new("error_kind", error.as_label()),
                ],
            );
        }
    }

    /// Record a request that was cancelled before producing a response.
    pub fn record_request_cancelled(&self, route: &'static str, method: &str) {
        self.requests_cancelled.add(1, &request_attributes(route, method));
    }

    /// Release one per-route in-flight gauge slot, saturating at zero.
    pub fn record_request_settled(&self, route: &'static str) {
        decrement_saturating(&self.in_progress_by_route.counter(route));
    }

    /// Record a request rejected by the rate limiter using a bounded area label.
    pub fn record_rate_limited(&self, path: &str) {
        let area = classify_rate_limit_area(path);
        self.rate_limited.add(1, &[KeyValue::new("area", area)]);
    }
}

impl InProgressByRoute {
    /// Find or lazily allocate the in-flight atomic counter for a bounded route label.
    fn counter(&self, route: &'static str) -> Arc<AtomicU64> {
        let counters = self.0.read().unwrap_or_else(|poisoned| {
            self.0.clear_poison();
            poisoned.into_inner()
        });
        let existing = counters.get(route).map(Arc::clone);
        drop(counters);
        if let Some(counter) = existing {
            return counter;
        }
        let mut counters = self.0.write().unwrap_or_else(|poisoned| {
            self.0.clear_poison();
            poisoned.into_inner()
        });
        Arc::clone(counters.entry(route).or_default())
    }

    /// Snapshot current per-route counts without holding the lock during metric observation.
    fn snapshot(&self) -> Vec<(&'static str, u64)> {
        self.0
            .read()
            .unwrap_or_else(|poisoned| {
                self.0.clear_poison();
                poisoned.into_inner()
            })
            .iter()
            .map(|(route, counter)| (*route, counter.load(Ordering::Relaxed)))
            .collect()
    }
}

/// Return a bounded status-family label for standard and nonstandard status codes.
#[must_use]
pub const fn status_class(status: u16) -> &'static str {
    match status {
        100..=199 => "1xx",
        200..=299 => "2xx",
        300..=399 => "3xx",
        400..=499 => "4xx",
        500..=599 => "5xx",
        _ => "unknown",
    }
}

/// Bound HTTP method cardinality by allowlisting standard methods and mapping others to `"unknown"`.
#[must_use]
pub fn normalized_method(method: &str) -> &'static str {
    for known in [
        "GET", "HEAD", "POST", "PUT", "DELETE", "CONNECT", "OPTIONS", "TRACE", "PATCH",
    ] {
        if method.eq_ignore_ascii_case(known) {
            return known;
        }
    }
    UNKNOWN_METHOD
}

/// Detect explicit OTLP endpoint configuration using an injectable environment lookup.
pub fn otlp_metrics_enabled(read_variable: impl Fn(&str) -> Option<String>) -> bool {
    [
        OTEL_EXPORTER_OTLP_METRICS_ENDPOINT_ENV_VAR,
        OTEL_EXPORTER_OTLP_ENDPOINT_ENV_VAR,
    ]
    .iter()
    .filter_map(|name| read_variable(name))
    .any(|value| !value.trim().is_empty())
}

/// Build bounded route and method attributes shared by started and cancelled counters.
fn request_attributes(route: &'static str, method: &str) -> [KeyValue; 2] {
    [
        KeyValue::new("route", route),
        KeyValue::new("method", normalized_method(method)),
    ]
}

/// Extend request labels with status dimensions for completion counters and latency histograms.
fn completed_request_attributes(route: &'static str, method: &str, status: u16) -> [KeyValue; 4] {
    let [route, method] = request_attributes(route, method);
    [
        route,
        method,
        KeyValue::new("status_class", status_class(status)),
        KeyValue::new("status_code", i64::from(status)),
    ]
}

#[cfg(test)]
pub mod test_support {
    use super::*;

    use opentelemetry_sdk::metrics::data::{AggregatedMetrics, Metric, MetricData, ResourceMetrics, ScopeMetrics};
    use opentelemetry_sdk::metrics::{InMemoryMetricExporter, PeriodicReader};

    /// Build an isolated in-memory OpenTelemetry metrics pipeline for unit tests.
    pub fn test_metrics() -> (TelemetryMetrics, SdkMeterProvider, InMemoryMetricExporter) {
        let exporter = InMemoryMetricExporter::default();
        let provider = SdkMeterProvider::builder()
            .with_reader(PeriodicReader::builder(exporter.clone()).build())
            .build();
        let metrics = TelemetryMetrics::new(&provider.meter(INSTRUMENTATION_SCOPE));
        (metrics, provider, exporter)
    }

    /// Build a [`Telemetry`] handle backed by an [`InMemoryMetricExporter`].
    pub fn test_telemetry() -> (Telemetry, InMemoryMetricExporter) {
        let exporter = InMemoryMetricExporter::default();
        let provider = SdkMeterProvider::builder()
            .with_reader(PeriodicReader::builder(exporter.clone()).build())
            .build();
        let metrics = Arc::new(TelemetryMetrics::new(&provider.meter(INSTRUMENTATION_SCOPE)));
        let telemetry = Telemetry {
            provider: Mutex::new(Some(provider)),
            registry: Registry::new(),
            metrics,
        };
        (telemetry, exporter)
    }

    /// Return every exported metric matching `name`.
    pub fn metrics_named<'metrics>(metrics: &'metrics [ResourceMetrics], name: &str) -> Vec<&'metrics Metric> {
        metrics
            .iter()
            .flat_map(ResourceMetrics::scope_metrics)
            .flat_map(ScopeMetrics::metrics)
            .filter(|metric| metric.name() == name)
            .collect()
    }

    /// Require exactly one exported metric named `name`.
    pub fn metric_named<'metrics>(metrics: &'metrics [ResourceMetrics], name: &str) -> &'metrics Metric {
        let matching = metrics_named(metrics, name);
        assert_eq!(matching.len(), 1, "expected exactly one metric named {name}");
        matching[0]
    }

    /// Read a named attribute as a string, panicking when missing.
    pub fn string_attribute(attributes: &[KeyValue], key: &str) -> String {
        attributes
            .iter()
            .find(|attribute| attribute.key.as_str() == key)
            .map_or_else(
                || panic!("missing attribute {key}"),
                |attribute| attribute.value.to_string(),
            )
    }

    /// Read every data point's attribute list for unsigned integer instruments.
    pub fn u64_attribute_sets(metric: &Metric) -> Vec<Vec<KeyValue>> {
        match metric.data() {
            AggregatedMetrics::U64(MetricData::Gauge(gauge)) => gauge
                .data_points()
                .map(|point| point.attributes().cloned().collect())
                .collect(),
            AggregatedMetrics::U64(MetricData::Sum(sum)) => sum
                .data_points()
                .map(|point| point.attributes().cloned().collect())
                .collect(),
            AggregatedMetrics::U64(MetricData::Histogram(histogram)) => histogram
                .data_points()
                .map(|point| point.attributes().cloned().collect())
                .collect(),
            other => panic!("unexpected metric data for {}: {other:?}", metric.name()),
        }
    }

    /// Read the first data point's attributes for a non-empty instrument.
    pub fn first_u64_attributes(metric: &Metric) -> Vec<KeyValue> {
        u64_attribute_sets(metric)
            .into_iter()
            .next()
            .expect("metric should have a data point")
    }

    /// Read every gauge value paired with its `route` label.
    pub fn route_gauge_values(metric: &Metric) -> BTreeMap<String, u64> {
        let AggregatedMetrics::U64(MetricData::Gauge(gauge)) = metric.data() else {
            panic!("{} is not a u64 gauge", metric.name());
        };
        gauge
            .data_points()
            .map(|point| {
                let attributes: Vec<_> = point.attributes().cloned().collect();
                (string_attribute(&attributes, "route"), point.value())
            })
            .collect()
    }
}

#[cfg(test)]
mod tests {
    use std::sync::mpsc;

    use opentelemetry_sdk::error::OTelSdkResult;
    use opentelemetry_sdk::metrics::data::ResourceMetrics;
    use opentelemetry_sdk::metrics::exporter::PushMetricExporter;
    use opentelemetry_sdk::metrics::{PeriodicReader, Temporality};

    use super::test_support::{
        first_u64_attributes, metric_named, metrics_named, route_gauge_values, string_attribute, test_metrics,
        test_telemetry, u64_attribute_sets,
    };
    use super::*;

    /// Test exporter that blocks shutdown until released, verifying [`Telemetry::drop`] runs off-thread.
    #[derive(Debug)]
    struct GatedShutdownExporter {
        release_rx: Mutex<mpsc::Receiver<()>>,
        finished_tx: Mutex<Option<mpsc::Sender<bool>>>,
    }

    impl PushMetricExporter for GatedShutdownExporter {
        fn export(&self, _metrics: &ResourceMetrics) -> impl std::future::Future<Output = OTelSdkResult> + Send {
            std::future::ready(Ok(()))
        }

        fn force_flush(&self) -> OTelSdkResult {
            Ok(())
        }

        fn shutdown_with_timeout(&self, _timeout: Duration) -> OTelSdkResult {
            let released = self
                .release_rx
                .lock()
                .expect("release lock")
                .recv_timeout(Duration::from_millis(500))
                .is_ok();
            let finished_tx = self.finished_tx.lock().expect("finished lock").take();
            if let Some(tx) = finished_tx {
                let _ = tx.send(released);
            }
            Ok(())
        }

        fn temporality(&self) -> Temporality {
            Temporality::Cumulative
        }
    }

    #[test]
    fn endpoint_configuration_is_explicit_and_ignores_blanks() {
        assert!(!otlp_metrics_enabled(|_| None));
        assert!(!otlp_metrics_enabled(|_| Some("   ".to_string())));
        for endpoint in [
            OTEL_EXPORTER_OTLP_ENDPOINT_ENV_VAR,
            OTEL_EXPORTER_OTLP_METRICS_ENDPOINT_ENV_VAR,
        ] {
            assert!(otlp_metrics_enabled(
                |name| (name == endpoint).then(|| "http://localhost:4317".to_string())
            ));
        }
    }

    #[test]
    fn from_env_records_requested_deployment_environment_in_prometheus_output() {
        let telemetry = Telemetry::from_env(Environment::Production).expect("telemetry from env");
        telemetry.metrics().record_request_started("/health", "GET");
        let (body, _) = telemetry.render_prometheus().expect("metrics render");
        assert!(
            body.contains("deployment_environment_name=\"PRODUCTION\""),
            "expected PRODUCTION deployment environment in metrics: {body}"
        );
    }

    #[tokio::test]
    async fn shutdown_flushes_once_and_is_idempotent() {
        let (telemetry, exporter) = test_telemetry();
        telemetry.metrics().record_request_started("/health", "GET");

        telemetry.shutdown().await.expect("first shutdown");
        assert!(telemetry.provider.lock().expect("provider lock").is_none());
        telemetry.shutdown().await.expect("repeated shutdown");

        let resource_metrics = exporter.get_finished_metrics().expect("exported metrics");
        assert!(!metrics_named(&resource_metrics, "axum_example_http_requests_started_total").is_empty());
    }

    #[test]
    fn drop_flushes_provider_in_background_when_shutdown_was_not_called() {
        let (telemetry, exporter) = test_telemetry();
        telemetry.metrics().record_request_started("/health", "GET");
        drop(telemetry);

        let deadline = std::time::Instant::now() + Duration::from_secs(2);
        loop {
            let resource_metrics = exporter.get_finished_metrics().expect("exported metrics");
            if !metrics_named(&resource_metrics, "axum_example_http_requests_started_total").is_empty() {
                break;
            }
            assert!(
                std::time::Instant::now() < deadline,
                "dropping Telemetry must flush the configured provider on its background thread"
            );
            std::thread::sleep(Duration::from_millis(10));
        }
    }

    #[test]
    fn drop_offloads_provider_shutdown_without_blocking_caller_thread() {
        let (release_tx, release_rx) = mpsc::channel();
        let (finished_tx, finished_rx) = mpsc::channel();
        let exporter = GatedShutdownExporter {
            release_rx: Mutex::new(release_rx),
            finished_tx: Mutex::new(Some(finished_tx)),
        };
        let provider = SdkMeterProvider::builder()
            .with_reader(PeriodicReader::builder(exporter).build())
            .build();
        let metrics = Arc::new(TelemetryMetrics::new(&provider.meter(INSTRUMENTATION_SCOPE)));
        let telemetry = Telemetry {
            provider: Mutex::new(Some(provider)),
            registry: Registry::new(),
            metrics,
        };

        drop(telemetry);
        // Only reached after `drop(telemetry)` returns; synchronous drop would time out waiting for this signal.
        release_tx.send(()).expect("release background shutdown");

        let released_after_drop_returned = finished_rx
            .recv_timeout(Duration::from_secs(2))
            .expect("background shutdown must complete");
        assert!(
            released_after_drop_returned,
            "Telemetry::drop must offload provider shutdown to a background thread without blocking drop"
        );
    }

    #[test]
    fn status_class_labels_every_status_family() {
        for (status, expected) in [
            (101, "1xx"),
            (204, "2xx"),
            (302, "3xx"),
            (404, "4xx"),
            (503, "5xx"),
            (700, "unknown"),
        ] {
            assert_eq!(status_class(status), expected);
        }
    }

    #[test]
    fn normalized_method_bounds_arbitrary_values() {
        assert_eq!(normalized_method(""), UNKNOWN_METHOD);
        assert_eq!(normalized_method("post"), "POST");
        assert_eq!(normalized_method("EXTENSION-ARBITRARY-123"), UNKNOWN_METHOD);
    }

    #[test]
    fn renders_prometheus_metrics_from_shared_instruments() {
        let telemetry = Telemetry::noop();
        let metrics = telemetry.metrics();

        metrics.record_request_started("/items", "post");
        metrics.record_request_completed(CompletedRequestMetric {
            route: "/items",
            method: "post",
            status: 201,
            latency: Duration::from_millis(25),
            error: None,
        });
        metrics.record_request_settled("/items");

        let (body, content_type) = telemetry.render_prometheus().expect("metrics render");

        assert!(content_type.contains("text/plain"));
        assert!(body.contains("axum_example_http_requests_started_total"));
        assert!(body.contains("axum_example_http_requests_completed_total"));
        assert!(body.contains("axum_example_http_request_duration_ms"));
        assert!(body.contains("route=\"/items\""));
        assert!(body.contains("method=\"POST\""));
    }

    #[test]
    fn records_operational_instruments_and_independent_per_route_gauges() {
        let (metrics, provider, exporter) = test_metrics();
        metrics.record_request_started("/items", "post");
        metrics.record_request_started("/health", "get");
        metrics.record_request_completed(CompletedRequestMetric {
            route: "/items",
            method: "post",
            status: 504,
            latency: Duration::from_millis(123),
            error: Some(ErrorKind::Timeout),
        });
        metrics.record_request_settled("/items");
        metrics.record_request_settled("/items");
        metrics.record_request_cancelled("/health", "get");
        metrics.record_rate_limited("/admin/clear_items");

        provider.force_flush().expect("metrics flush");
        let resource_metrics = exporter.get_finished_metrics().expect("exported metrics");
        for name in [
            "axum_example_http_requests_started_total",
            "axum_example_http_requests_completed_total",
            "axum_example_http_requests_cancelled_total",
            "axum_example_http_request_duration_ms",
            "axum_example_http_errors_total",
            "axum_example_http_rate_limited_total",
        ] {
            assert!(!metrics_named(&resource_metrics, name).is_empty(), "missing {name}");
        }

        let gauge = metric_named(&resource_metrics, "axum_example_http_in_progress_requests");
        assert_eq!(
            route_gauge_values(gauge),
            BTreeMap::from([("/health".to_string(), 1), ("/items".to_string(), 0)])
        );
        assert!(u64_attribute_sets(gauge).iter().all(|attributes| attributes.len() == 1));

        let errors = first_u64_attributes(metric_named(&resource_metrics, "axum_example_http_errors_total"));
        assert_eq!(string_attribute(&errors, "route"), "/items");
        assert_eq!(string_attribute(&errors, "method"), "POST");
        assert_eq!(string_attribute(&errors, "error_kind"), "timeout");
        assert_eq!(string_attribute(&errors, "status_code"), "504");

        provider.shutdown().expect("metrics shutdown");
    }

    #[test]
    fn records_rate_limited_requests_by_whole_segment_area() {
        let telemetry = Telemetry::noop();
        let metrics = telemetry.metrics();

        metrics.record_rate_limited("/admin/clear_items");
        metrics.record_rate_limited("/items");

        let (body, _) = telemetry.render_prometheus().expect("metrics render");
        assert!(body.contains("axum_example_http_rate_limited_total"));
        assert!(body.contains("area=\"admin\""));
        assert!(body.contains("area=\"public\""));

        let prefix_telemetry = Telemetry::noop();
        let prefix_metrics = prefix_telemetry.metrics();
        prefix_metrics.record_rate_limited("/administrator");
        prefix_metrics.record_rate_limited("/mcptest");
        let (prefix_body, _) = prefix_telemetry.render_prometheus().expect("metrics render");
        assert!(!prefix_body.contains("area=\"admin\""));
        assert!(!prefix_body.contains("area=\"mcp\""));
        assert!(prefix_body.contains("area=\"public\""));
    }

    mod proptests {
        use super::*;
        use proptest::prelude::*;

        const ALLOWED_METHODS: &[&str] = &[
            "GET",
            "HEAD",
            "POST",
            "PUT",
            "DELETE",
            "CONNECT",
            "OPTIONS",
            "TRACE",
            "PATCH",
            UNKNOWN_METHOD,
        ];
        const ALLOWED_STATUS_CLASSES: &[&str] = &["1xx", "2xx", "3xx", "4xx", "5xx", "unknown"];

        proptest! {
            #![proptest_config(ProptestConfig {
                failure_persistence: None,
                ..ProptestConfig::default()
            })]

            #[test]
            fn normalized_method_is_always_bounded(method in "\\PC{0,64}") {
                let label = normalized_method(&method);
                prop_assert!(ALLOWED_METHODS.contains(&label));
            }

            #[test]
            fn status_class_is_always_bounded(status in any::<u16>()) {
                let class = status_class(status);
                prop_assert!(ALLOWED_STATUS_CLASSES.contains(&class));
            }

            #[test]
            fn otlp_metrics_enabled_iff_any_endpoint_has_non_whitespace(
                metrics_endpoint in prop::option::of("\\PC{0,48}"),
                generic_endpoint in prop::option::of("\\PC{0,48}"),
            ) {
                let expected = metrics_endpoint.as_deref().is_some_and(|value| !value.trim().is_empty())
                    || generic_endpoint.as_deref().is_some_and(|value| !value.trim().is_empty());
                let actual = otlp_metrics_enabled(|name| match name {
                    OTEL_EXPORTER_OTLP_METRICS_ENDPOINT_ENV_VAR => metrics_endpoint.clone(),
                    OTEL_EXPORTER_OTLP_ENDPOINT_ENV_VAR => generic_endpoint.clone(),
                    _ => None,
                });
                prop_assert_eq!(actual, expected);
            }
        }
    }
}

//! Axum API example library.
//!
//! The binary owns CLI parsing and process startup.
//! Implementation modules remain private, and this crate root re-exports only
//! the deliberate public contract needed by the binary, integration tests, and doctests.

pub mod logging;
pub mod utils;
pub mod version;

#[cfg(feature = "fuzzing")]
#[doc(hidden)]
pub mod fuzz_support;

mod classification;
mod config;
mod errors;
mod mcp;
mod middleware;
mod openapi;
mod rate_limit;
mod router;
mod routing;
mod schemas;
mod state;
mod status;
mod telemetry;
mod types;

pub use config::{Config, RateLimitConfig};
pub use errors::ConfigError;
pub use openapi::ApiDoc;
pub use router::{build_router, build_router_with_mcp};
pub use schemas::{ItemListResponse, VERSION_INFO};
pub use state::{AppState, SharedState};
pub use status::REPORTED_ENV_VARS;
pub use telemetry::Telemetry;
pub use types::{Environment, LogFormat, LogLevel};

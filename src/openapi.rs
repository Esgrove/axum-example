//! `OpenAPI` documentation assembly.
//!
//! Keeps the documentation derive, embedded Markdown descriptions, and security-scheme wiring
//! separate from router construction so route mounting stays focused on runtime behavior.

use axum::Json;
use utoipa::openapi::security::{ApiKey, ApiKeyValue, SecurityScheme};
use utoipa::{Modify, OpenApi, openapi};

use crate::router;
use crate::routing::{admin, routes};
use crate::schemas::ErrorResponse;
use crate::types::API_KEY_HEADER;

/// `OpenAPI` documentation for the example API.
#[derive(OpenApi)]
#[openapi(
    info(
        title = "axum-example",
        description = include_str!("../docs/openapi/overview.md")
    ),
    modifiers(&SecurityAddon),
    paths(
        routes::root,
        routes::health,
        routes::status,
        routes::metrics,
        routes::version,
        openapi_json,
        routes::query_item,
        routes::list_items,
        routes::get_item,
        routes::create_item,
        routes::update_item,
        admin::delete_all_items,
        admin::remove_item,
        router::not_found,
    ),
    tags(
        (name = "service", description = include_str!("../docs/openapi/service-description.md")),
        (name = "items", description = include_str!("../docs/openapi/items-description.md")),
        (name = "admin", description = include_str!("../docs/openapi/admin-description.md")),
    ),
)]
pub struct ApiDoc;

/// Document the API key in the `OpenAPI` spec.
struct SecurityAddon;

impl Modify for SecurityAddon {
    fn modify(&self, openapi: &mut openapi::OpenApi) {
        if let Some(components) = openapi.components.as_mut() {
            components.add_security_scheme(
                "api_key",
                SecurityScheme::ApiKey(ApiKey::Header(ApiKeyValue::new(API_KEY_HEADER))),
            );
        }
    }
}

/// Return the machine-readable generated `OpenAPI` specification as JSON.
#[utoipa::path(
    get,
    path = "/api-docs/openapi.json",
    tag = "service",
    responses(
        (
            status = OK,
            body = Object,
            content_type = "application/json",
            description = "Generated OpenAPI 3.1 document for the API"
        ),
        (status = METHOD_NOT_ALLOWED, body = ErrorResponse, description = "Only GET and HEAD are supported")
    )
)]
pub async fn openapi_json() -> Json<openapi::OpenApi> {
    Json(ApiDoc::openapi())
}

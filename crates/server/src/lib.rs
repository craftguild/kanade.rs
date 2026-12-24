//! Local receiver, streaming and recording services with shared Rust DSP.
#![forbid(unsafe_code)]
mod actor;
mod admission;
pub mod channel;
pub mod domain;
mod graphql;
mod graphql_capabilities;
mod graphql_fields;
mod graphql_mutations;
mod graphql_recording_fields;
mod graphql_recording_input;
mod graphql_recording_pages;
mod inventory;
mod iq_pool;
mod recordings;
mod relay;
mod session;
mod socket;
mod source;
#[cfg(feature = "test-source")]
mod test_source;

use axum::{body::Body, http::Request, middleware::Next, response::Response};
pub use chigiri::ShutdownOptions;
pub use relay::{Relay, relay_application};
pub use session::Radio;

pub fn application(
    radio: Radio,
    port: u16,
) -> Result<(axum::Router, chigiri::Endpoint<()>), Box<dyn std::error::Error + Send + Sync>> {
    application_with_admission(radio, admission::Admission::Browser(port))
}

pub fn source_application(
    radio: Radio,
    port: u16,
) -> Result<(axum::Router, chigiri::Endpoint<()>), Box<dyn std::error::Error + Send + Sync>> {
    application_with_admission(radio, admission::Admission::Source(port))
}

fn application_with_admission(
    radio: Radio,
    policy: admission::Admission,
) -> Result<(axum::Router, chigiri::Endpoint<()>), Box<dyn std::error::Error + Send + Sync>> {
    let graphql = graphql::endpoint(radio.clone())?;
    let app = axum::Router::new()
        .route("/runtime/config.json", axum::routing::get(ui_configuration))
        .route_service("/graphql", chigiri_axum::service(graphql.clone())?)
        .route("/stream/iq", axum::routing::get(socket::upgrade))
        .route(
            "/recordings/{id}/download",
            axum::routing::get(recordings::http::download),
        )
        .with_state(radio)
        .layer(axum::middleware::from_fn(move |request, next| {
            admission::guard(request, next, policy)
        }));
    Ok((app, graphql))
}

pub(crate) async fn ui_configuration() -> axum::Json<serde_json::Value> {
    axum::Json(serde_json::json!({"standalone": false}))
}

pub async fn isolation(request: Request<Body>, next: Next) -> Response {
    let mut response = next.run(request).await;
    let headers = response.headers_mut();
    headers.insert("cross-origin-opener-policy", "same-origin".parse().unwrap());
    headers.insert(
        "cross-origin-embedder-policy",
        "require-corp".parse().unwrap(),
    );
    headers.insert(
        "cross-origin-resource-policy",
        "same-origin".parse().unwrap(),
    );
    headers.insert("x-content-type-options", "nosniff".parse().unwrap());
    response
}

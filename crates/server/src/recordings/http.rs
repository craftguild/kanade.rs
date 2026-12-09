use crate::session::Radio;
use axum::{
    body::Body,
    extract::{Path, State},
    http::{Request, StatusCode, header},
    response::{IntoResponse, Response},
};
use futures_util::StreamExt;
use http_body_util::BodyExt;
use tower::ServiceExt;
use tower_http::services::ServeFile;
pub(crate) async fn download(
    State(radio): State<Radio>,
    Path(key): Path<String>,
    request: Request<Body>,
) -> Response {
    if uuid::Uuid::parse_str(&key).is_err() {
        return StatusCode::NOT_FOUND.into_response();
    }
    let path = match radio.recorder() {
        Ok(r) => r.store().download(&key).await,
        Err(_) => return StatusCode::SERVICE_UNAVAILABLE.into_response(),
    };
    let path = match path {
        Ok(path) => path,
        Err(_) => return StatusCode::NOT_FOUND.into_response(),
    };
    let extension = path
        .extension()
        .unwrap_or_default()
        .to_string_lossy()
        .to_string();
    match ServeFile::new(path).oneshot(request).await {
        Ok(response) => {
            let mut shutdown = radio.shutdown.subscribe();
            let (parts, body) = response.into_parts();
            let stream = body.into_data_stream().take_until(async move {
                let stopping = *shutdown.borrow();
                if !stopping {
                    let _ = shutdown.changed().await;
                }
            });
            let mut response = Response::from_parts(parts, Body::from_stream(stream));
            response.headers_mut().insert(
                header::CONTENT_DISPOSITION,
                format!("attachment; filename=\"kanade-{key}.{extension}\"")
                    .parse()
                    .unwrap(),
            );
            response
                .headers_mut()
                .insert(header::CACHE_CONTROL, "private, no-store".parse().unwrap());
            response
        }
        Err(error) => {
            tracing::warn!(%error,"recording download failed");
            StatusCode::INTERNAL_SERVER_ERROR.into_response()
        }
    }
}

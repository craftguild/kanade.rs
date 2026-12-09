use axum::{
    body::Body,
    http::{Request, StatusCode, header, uri::Authority},
    middleware::Next,
    response::{IntoResponse, Response},
};

#[derive(Clone, Copy)]
pub(crate) enum Admission {
    Browser(u16),
    Source(u16),
}

pub(crate) async fn guard(request: Request<Body>, next: Next, policy: Admission) -> Response {
    let host = request
        .headers()
        .get(header::HOST)
        .and_then(|value| value.to_str().ok());
    let origins = request.headers().get_all(header::ORIGIN);
    let hosts = match policy {
        Admission::Browser(port) => {
            let mut hosts = vec![format!("localhost:{port}"), format!("127.0.0.1:{port}")];
            if port == 80 {
                hosts.extend(["localhost".into(), "127.0.0.1".into()]);
            }
            if !hosts.iter().any(|allowed| Some(allowed.as_str()) == host) {
                return StatusCode::FORBIDDEN.into_response();
            }
            hosts
        }
        Admission::Source(port) => {
            let valid = host
                .and_then(|value| value.parse::<Authority>().ok())
                .is_some_and(|authority| {
                    !authority.host().is_empty()
                        && !authority.as_str().contains('@')
                        && authority.port_u16().unwrap_or(80) == port
                });
            if !valid || origins.iter().next().is_some() {
                return StatusCode::FORBIDDEN.into_response();
            }
            Vec::new()
        }
    };
    if origins.iter().count() > 1 {
        return StatusCode::FORBIDDEN.into_response();
    }
    if let Some(origin) = origins.iter().next()
        && !hosts
            .iter()
            .any(|host| origin.as_bytes() == format!("http://{host}").as_bytes())
    {
        return StatusCode::FORBIDDEN.into_response();
    }
    if request.uri().path() == "/graphql" && request.method() != axum::http::Method::POST {
        let websocket = request.method() == axum::http::Method::GET
            && request
                .headers()
                .get(header::UPGRADE)
                .is_some_and(|value| value.as_bytes().eq_ignore_ascii_case(b"websocket"))
            && request
                .headers()
                .get("sec-websocket-protocol")
                .and_then(|value| value.to_str().ok())
                .is_some_and(|value| {
                    value
                        .split(',')
                        .any(|value| value.trim() == "graphql-transport-ws")
                });
        if !websocket {
            return StatusCode::METHOD_NOT_ALLOWED.into_response();
        }
        if matches!(policy, Admission::Browser(_)) && origins.iter().next().is_none() {
            return StatusCode::FORBIDDEN.into_response();
        }
    }
    next.run(request).await
}

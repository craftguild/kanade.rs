//! Browser acceptance fixture: explicit synthetic RF, never a production mode.
use kanade_server::{
    Radio, ShutdownOptions, application, isolation, relay_application, source_application,
};

#[tokio::main]
async fn main() -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
    tracing_subscriber::fmt()
        .with_env_filter("kanade_server=warn,kanade_recording=warn")
        .with_writer(std::io::stderr)
        .init();
    let listener = tokio::net::TcpListener::bind("127.0.0.1:8877").await?;
    let radio = Radio::new(true);
    let storage = tempfile::tempdir()?;
    let store = kanade_recording::Store::open(
        &storage.path().join("config"),
        &storage.path().join("audio"),
    )
    .await?;
    radio.enable_recordings(store).await?;
    let remote = std::env::var_os("KANADE_TEST_REMOTE").is_some();
    let mut source_task = None;
    let mut relay = None;
    let (app, graphql) = if remote {
        let source = tokio::net::TcpListener::bind("127.0.0.1:0").await?;
        let port = source.local_addr()?.port();
        let (app, graphql) = source_application(radio.clone(), port)?;
        source_task = Some(tokio::spawn(async move {
            axum::serve(source, app).await.unwrap();
        }));
        let (app, connection) = relay_application(&format!("127.0.0.1:{port}"), 8877)?;
        relay = Some(connection);
        (app, graphql)
    } else {
        application(radio.clone(), 8877)?
    };
    let directory = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../../web/out");
    let fixture = radio.clone();
    let app = app
        .route(
            "/_test/devices",
            axum::routing::post(
                move |axum::Json(devices): axum::Json<Vec<kanade_server::domain::Device>>| {
                    let radio = fixture.clone();
                    async move {
                        radio.set_test_devices(devices);
                        axum::http::StatusCode::NO_CONTENT
                    }
                },
            ),
        )
        .fallback_service(tower_http::services::ServeDir::new(directory))
        .layer(axum::middleware::from_fn(isolation));
    let stop = async move {
        let _ = tokio::signal::ctrl_c().await;
        if let Some(relay) = relay {
            relay.shutdown();
        }
        radio.shutdown().await;
        if let Some(task) = source_task {
            task.abort();
        }
    };
    println!("Synthetic IQ fixture at http://127.0.0.1:8877");
    axum::serve(listener, app)
        .with_graceful_shutdown(graphql.shutdown_on(stop, ShutdownOptions::graceful()))
        .await?;
    Ok(())
}

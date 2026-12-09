use crate::{args::Command, assets};
use std::net::{IpAddr, Ipv4Addr};
type Error = Box<dyn std::error::Error + Send + Sync>;

pub fn run(command: Command) -> Result<(), Error> {
    tracing_subscriber::fmt()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| "info".into()),
        )
        .with_writer(std::io::stderr)
        .init();
    tokio::runtime::Builder::new_multi_thread()
        .enable_all()
        .build()?
        .block_on(start(command))
}

async fn start(command: Command) -> Result<(), Error> {
    let (bind, port, ui, upstream, standalone, storage) = match command {
        Command::Serve {
            bind,
            port,
            storage,
        } => (bind, port, false, None, false, storage),
        Command::Ui {
            upstream,
            standalone,
            port,
            storage,
        } => (
            IpAddr::V4(Ipv4Addr::LOCALHOST),
            port,
            true,
            upstream,
            standalone,
            storage,
        ),
        _ => unreachable!(),
    };
    let listener = tokio::net::TcpListener::bind((bind, port)).await?;
    let port = listener.local_addr()?.port();
    if standalone {
        let app = axum::Router::new()
            .fallback(assets::serve)
            .layer(axum::middleware::from_fn(kanade_server::isolation));
        println!("kanade.rs UI at http://localhost:{port} (standalone WebUSB; open in Chrome)");
        axum::serve(listener, app)
            .with_graceful_shutdown(shutdown_signal())
            .await?;
        return Ok(());
    }
    if let Some(upstream) = upstream {
        let (app, relay) = kanade_server::relay_application(&upstream, port)?;
        let app = app
            .fallback(assets::serve)
            .layer(axum::middleware::from_fn(kanade_server::isolation));
        println!("kanade.rs UI at http://localhost:{port} (upstream: {upstream})");
        axum::serve(listener, app)
            .with_graceful_shutdown(async move {
                shutdown_signal().await;
                relay.shutdown();
            })
            .await?;
    } else {
        let (config, recordings) = storage.resolve()?;
        let store = kanade_recording::Store::open(&config, &recordings).await?;
        let radio = kanade_server::Radio::new(false);
        radio.enable_recordings(store).await?;
        let (mut app, graphql) = if ui {
            kanade_server::application(radio.clone(), port)?
        } else {
            kanade_server::source_application(radio.clone(), port)?
        };
        if ui {
            app = app.fallback(assets::serve);
        }
        let app = app.layer(axum::middleware::from_fn(kanade_server::isolation));
        if ui {
            println!("kanade.rs UI at http://localhost:{port} (local USB)");
        } else {
            println!(
                "kanade.rs USB source at http://{} (no Web UI)",
                listener.local_addr()?
            );
        }
        let stop = async move {
            shutdown_signal().await;
            radio.shutdown().await;
        };
        axum::serve(listener, app)
            .with_graceful_shutdown(
                graphql.shutdown_on(stop, kanade_server::ShutdownOptions::graceful()),
            )
            .await?;
    }
    Ok(())
}

async fn shutdown_signal() {
    #[cfg(unix)]
    {
        let mut terminate =
            tokio::signal::unix::signal(tokio::signal::unix::SignalKind::terminate())
                .expect("install SIGTERM handler");
        tokio::select! { _ = tokio::signal::ctrl_c() => {}, _ = terminate.recv() => {} }
    }
    #[cfg(not(unix))]
    {
        let _ = tokio::signal::ctrl_c().await;
    }
}

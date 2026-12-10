//! Runs the pilot upstream. Configuration: see `config.rs` (all `PILOT_*` variables).

use std::sync::Arc;

use belajar_engine::config::Config;
use belajar_engine::key_store::KeyStore;
use belajar_engine::{App, router};

#[tokio::main]
async fn main() {
    tracing_subscriber::fmt()
        .json()
        .with_env_filter(
            tracing_subscriber::EnvFilter::try_from_default_env()
                .unwrap_or_else(|_| tracing_subscriber::EnvFilter::new("info")),
        )
        .init();
    let config = match Config::from_env() {
        Ok(config) => config,
        Err(error) => {
            eprintln!("belajar-engine: {error}");
            std::process::exit(2);
        }
    };
    let addr = config.addr.clone();
    // Without a database this is `None` and the engine runs on PILOT_CLIENT_KEYS alone. With one,
    // a database that is down logs an error and refuses only the stored keys.
    let keys = match config.database_url.as_deref() {
        Some(url) => {
            let store = match KeyStore::connect(url) {
                Ok(store) => store,
                Err(_) => {
                    eprintln!("belajar-engine: PILOT_DATABASE_URL is not a valid Postgres URL");
                    std::process::exit(2);
                }
            };
            if let Err(error) = store.migrate().await {
                tracing::error!(
                    %error,
                    "cannot apply the api key migrations; stored keys are refused"
                );
            }
            Some(store)
        }
        None => None,
    };
    let app = match App::with_keys(config, keys) {
        Ok(app) => Arc::new(app),
        Err(error) => {
            eprintln!("belajar-engine: {error}");
            std::process::exit(2);
        }
    };
    // Warm the list of bases; a failure here is retried on the first request.
    if let Err(error) = app.catalog().await {
        tracing::warn!(%error, "the knowledge bases could not be listed yet");
    }
    let listener = match tokio::net::TcpListener::bind(&addr).await {
        Ok(listener) => listener,
        Err(error) => {
            eprintln!("belajar-engine: cannot listen on {addr}: {error}");
            std::process::exit(1);
        }
    };
    tracing::info!(%addr, "listening");
    let shutdown = async {
        let _ = tokio::signal::ctrl_c().await;
    };
    if let Err(error) = axum::serve(listener, router(app))
        .with_graceful_shutdown(shutdown)
        .await
    {
        eprintln!("belajar-engine: {error}");
        std::process::exit(1);
    }
}

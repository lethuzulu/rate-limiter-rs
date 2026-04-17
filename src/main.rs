mod error;
mod limiter;
mod middleware;
mod store;
mod tasks;
mod types;

use std::net::SocketAddr;

use axum::{middleware as axum_middleware, routing::get, Router};
use tokio::signal;
use tracing::info;
use tracing_subscriber::EnvFilter;

use crate::limiter::RateLimiter;
use crate::middleware::rate_limit_middleware;
use crate::tasks::{spawn_cleanup_task, spawn_refill_task};
use crate::types::RateLimiterConfig;

#[tokio::main]
async fn main() {
    let _ = dotenvy::dotenv();

    tracing_subscriber::fmt()
        .with_env_filter(EnvFilter::from_default_env().add_directive("info".parse().unwrap()))
        .init();

    let config = RateLimiterConfig::from_env();
    info!(
        capacity = config.capacity,
        refill_rate = config.refill_rate,
        "rate limiter starting"
    );

    let limiter = RateLimiter::new(config);

    spawn_refill_task(limiter.clone());
    spawn_cleanup_task(limiter.clone());

    let app = Router::new()
        .route("/", get(health_handler))
        .route("/ping", get(ping_handler))
        .route_layer(axum_middleware::from_fn_with_state(
            limiter.clone(),
            rate_limit_middleware,
        ))
        .with_state(limiter);

    let host = std::env::var("HOST").unwrap_or_else(|_| "0.0.0.0".into());
    let port: u16 = std::env::var("PORT")
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(3000);

    let addr: SocketAddr = format!("{host}:{port}").parse().unwrap();
    info!(%addr, "listening");

    let listener = tokio::net::TcpListener::bind(addr).await.unwrap();
    axum::serve(listener, app)
        .with_graceful_shutdown(shutdown_signal())
        .await
        .unwrap();
}

async fn health_handler() -> &'static str {
    "ok"
}

async fn ping_handler() -> &'static str {
    "pong"
}

async fn shutdown_signal() {
    let ctrl_c = async {
        signal::ctrl_c().await.expect("failed to listen for ctrl-c");
    };

    #[cfg(unix)]
    let terminate = async {
        signal::unix::signal(signal::unix::SignalKind::terminate())
            .expect("failed to install SIGTERM handler")
            .recv()
            .await;
    };

    #[cfg(not(unix))]
    let terminate = std::future::pending::<()>();

    tokio::select! {
        _ = ctrl_c => {},
        _ = terminate => {},
    }

    info!("shutdown signal received -- draining requests");
}

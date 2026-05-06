mod admin;
mod ai;
mod api_keys;
mod app;
mod audit_logs;
mod auth;
mod billing;
mod common;
mod config;
mod database;
mod emails;
mod files;
mod jobs;
mod members;
mod organizations;
mod prompts;
mod roles;
mod state;
mod usage;
mod users;
mod webhooks;

use crate::config::Config;
use crate::state::AppState;
use std::net::SocketAddr;
use tokio::net::TcpListener;
use tracing_subscriber::{layer::SubscriberExt, util::SubscriberInitExt};

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    dotenvy::dotenv().ok();

    tracing_subscriber::registry()
        .with(
            tracing_subscriber::EnvFilter::try_from_default_env().unwrap_or_else(|_| {
                "ai_b2b_saas_rust_backend_template=info,tower_http=info,axum=info".into()
            }),
        )
        .with(tracing_subscriber::fmt::layer())
        .init();

    let config = Config::from_env()?;
    let pool = database::connect(&config.database_url).await?;

    if config.run_migrations_on_start {
        sqlx::migrate!("./migrations").run(&pool).await?;
    }

    let addr: SocketAddr = format!("{}:{}", config.app_host, config.app_port).parse()?;
    let state = AppState::new(config, pool);
    let app = app::router(state);
    let listener = TcpListener::bind(addr).await?;

    tracing::info!(%addr, "server listening");
    axum::serve(
        listener,
        app.into_make_service_with_connect_info::<SocketAddr>(),
    )
    .await?;

    Ok(())
}

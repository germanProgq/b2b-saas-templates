use crate::common::middleware::{IdempotencyStore, RateLimiter};
use crate::config::Config;
use reqwest::Client;
use sqlx::PgPool;
use std::sync::Arc;

#[derive(Clone)]
pub struct AppState {
    pub config: Arc<Config>,
    pub db: PgPool,
    pub http: Client,
    pub idempotency: IdempotencyStore,
    pub rate_limiter: RateLimiter,
}

impl AppState {
    pub fn new(config: Config, db: PgPool) -> Self {
        Self {
            config: Arc::new(config),
            db,
            http: Client::new(),
            idempotency: IdempotencyStore::default(),
            rate_limiter: RateLimiter::default(),
        }
    }
}

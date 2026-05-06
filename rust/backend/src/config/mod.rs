use std::{collections::HashSet, env};

#[derive(Clone, Debug)]
pub struct Config {
    pub app_host: String,
    pub app_port: u16,
    pub database_url: String,
    pub run_migrations_on_start: bool,
    pub jwt_secret: String,
    pub jwt_expires_in_seconds: i64,
    pub admin_emails: HashSet<String>,
    pub ai_provider: String,
    pub openai_api_key: Option<String>,
    pub openai_text_model: String,
    pub openai_embedding_model: String,
    pub openai_transcription_model: String,
    pub anthropic_api_key: Option<String>,
    pub anthropic_model: String,
    pub stripe_secret_key: Option<String>,
    pub stripe_webhook_signing_secret: String,
    pub file_storage_driver: String,
    pub local_file_storage_dir: String,
    pub public_base_url: String,
    pub webhook_signing_secret: String,
    pub rate_limit_requests_per_minute: u32,
}

impl Config {
    pub fn from_env() -> anyhow::Result<Self> {
        Ok(Self {
            app_host: env_var("APP_HOST", "127.0.0.1"),
            app_port: env_var("APP_PORT", "4000").parse()?,
            database_url: required_env("DATABASE_URL")?,
            run_migrations_on_start: env_bool("RUN_MIGRATIONS_ON_START", true),
            jwt_secret: required_env("JWT_SECRET")?,
            jwt_expires_in_seconds: env_var("JWT_EXPIRES_IN_SECONDS", "604800").parse()?,
            admin_emails: env_var("ADMIN_EMAILS", "")
                .split(',')
                .map(|email| email.trim().to_lowercase())
                .filter(|email| !email.is_empty())
                .collect(),
            ai_provider: env_var("AI_PROVIDER", "mock").to_lowercase(),
            openai_api_key: optional_env("OPENAI_API_KEY"),
            openai_text_model: env_var(
                "OPENAI_TEXT_MODEL",
                "replace-with-current-openai-text-model",
            ),
            openai_embedding_model: env_var(
                "OPENAI_EMBEDDING_MODEL",
                "replace-with-current-openai-embedding-model",
            ),
            openai_transcription_model: env_var(
                "OPENAI_TRANSCRIPTION_MODEL",
                "replace-with-current-openai-transcription-model",
            ),
            anthropic_api_key: optional_env("ANTHROPIC_API_KEY"),
            anthropic_model: env_var("ANTHROPIC_MODEL", "replace-with-current-anthropic-model"),
            stripe_secret_key: optional_env("STRIPE_SECRET_KEY"),
            stripe_webhook_signing_secret: env_var(
                "STRIPE_WEBHOOK_SIGNING_SECRET",
                "replace-with-stripe-webhook-secret",
            ),
            file_storage_driver: env_var("FILE_STORAGE_DRIVER", "local"),
            local_file_storage_dir: env_var("LOCAL_FILE_STORAGE_DIR", "./storage"),
            public_base_url: env_var("PUBLIC_BASE_URL", "http://localhost:4000"),
            webhook_signing_secret: env_var(
                "WEBHOOK_SIGNING_SECRET",
                "replace-with-outbound-webhook-secret",
            ),
            rate_limit_requests_per_minute: env_var("RATE_LIMIT_REQUESTS_PER_MINUTE", "120")
                .parse()?,
        })
    }
}

fn required_env(key: &str) -> anyhow::Result<String> {
    env::var(key).map_err(|_| anyhow::anyhow!("missing required env var {key}"))
}

fn optional_env(key: &str) -> Option<String> {
    env::var(key).ok().filter(|value| !value.trim().is_empty())
}

fn env_var(key: &str, default: &str) -> String {
    env::var(key).unwrap_or_else(|_| default.to_string())
}

fn env_bool(key: &str, default: bool) -> bool {
    env::var(key)
        .ok()
        .and_then(|value| value.parse::<bool>().ok())
        .unwrap_or(default)
}

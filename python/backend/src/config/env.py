from functools import lru_cache
from typing import Literal

from pydantic import EmailStr
from pydantic_settings import BaseSettings, SettingsConfigDict


class Settings(BaseSettings):
    environment: Literal["development", "test", "production"] = "development"
    port: int = 8000
    app_url: str = "http://localhost:8000"

    database_url: str = "sqlite:///./dev.db"
    auto_create_tables: bool = True
    auto_seed_defaults: bool = True

    jwt_secret: str = "replace-with-a-long-random-secret"
    jwt_expires_minutes: int = 60 * 24 * 7

    admin_emails: str = ""

    ai_provider: Literal["mock", "openai", "anthropic"] = "mock"
    openai_api_key: str | None = None
    anthropic_api_key: str | None = None
    ai_text_model: str = "gpt-4.1-mini"
    ai_embedding_model: str = "text-embedding-3-small"
    ai_transcribe_model: str = "gpt-4o-mini-transcribe"

    stripe_secret_key: str | None = None
    stripe_webhook_secret: str | None = None
    stripe_price_id_starter: str | None = None
    stripe_price_id_pro: str | None = None

    smtp_host: str | None = None
    smtp_port: int = 587
    smtp_user: str | None = None
    smtp_pass: str | None = None
    email_from: EmailStr = "no-reply@example.com"

    storage_driver: Literal["local", "s3"] = "local"
    local_upload_dir: str = ".uploads"
    s3_bucket: str | None = None
    s3_region: str | None = None
    s3_endpoint: str | None = None
    s3_access_key_id: str | None = None
    s3_secret_access_key: str | None = None

    rate_limit_window_ms: int = 60_000
    rate_limit_max: int = 120

    webhook_signing_secret: str = "replace-with-a-long-random-secret"

    model_config = SettingsConfigDict(env_file=".env", env_file_encoding="utf-8", extra="ignore")

    @property
    def admin_email_list(self) -> list[str]:
        return [email.strip().lower() for email in self.admin_emails.split(",") if email.strip()]


@lru_cache
def get_settings() -> Settings:
    return Settings()


settings = get_settings()


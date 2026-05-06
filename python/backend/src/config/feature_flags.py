from config.env import settings


feature_flags = {
    "billing_enabled": bool(settings.stripe_secret_key),
    "outbound_webhooks_enabled": True,
    "local_uploads_enabled": settings.storage_driver != "s3",
}


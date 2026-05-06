use crate::{common::utils, state::AppState};
use serde_json::{json, Value};
use uuid::Uuid;

pub fn storage_key(organization_id: Uuid, filename: &str) -> String {
    let safe_name = filename
        .chars()
        .map(|ch| {
            if ch.is_ascii_alphanumeric() || ch == '.' || ch == '-' || ch == '_' {
                ch
            } else {
                '-'
            }
        })
        .collect::<String>();
    format!("{organization_id}/{}-{safe_name}", Uuid::new_v4())
}

pub fn signed_url(state: &AppState, storage_key: &str) -> Value {
    let signature =
        utils::hmac_sha256_hex(&state.config.webhook_signing_secret, storage_key.as_bytes());

    json!({
        "storage_driver": state.config.file_storage_driver,
        "storage_key": storage_key,
        "local_storage_dir": state.config.local_file_storage_dir,
        "url": format!("{}/v1/files/local/{}?signature={}", state.config.public_base_url, storage_key, signature),
        "expires_in_seconds": 900
    })
}

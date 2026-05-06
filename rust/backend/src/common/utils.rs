use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use hmac::{Hmac, Mac};
use sha2::{Digest, Sha256};
use uuid::Uuid;

type HmacSha256 = Hmac<Sha256>;

pub fn slugify(input: &str) -> String {
    let mut slug = String::new();
    let mut previous_dash = false;

    for ch in input.chars().flat_map(char::to_lowercase) {
        if ch.is_ascii_alphanumeric() {
            slug.push(ch);
            previous_dash = false;
        } else if !previous_dash && !slug.is_empty() {
            slug.push('-');
            previous_dash = true;
        }
    }

    slug.trim_matches('-').to_string()
}

pub fn sha256_hex(value: &str) -> String {
    let mut hasher = Sha256::new();
    hasher.update(value.as_bytes());
    hex::encode(hasher.finalize())
}

pub fn hmac_sha256_hex(secret: &str, payload: &[u8]) -> String {
    let mut mac =
        HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts arbitrary length keys");
    mac.update(payload);
    hex::encode(mac.finalize().into_bytes())
}

pub fn generate_token(prefix: &str) -> String {
    let random = Uuid::new_v4().as_bytes().to_vec();
    format!("{prefix}_{}", URL_SAFE_NO_PAD.encode(random))
}

pub fn generate_api_key() -> (String, String, String) {
    let secret = generate_token("sk_live");
    let prefix = secret.chars().take(16).collect::<String>();
    let hash = sha256_hex(&secret);
    (secret, prefix, hash)
}

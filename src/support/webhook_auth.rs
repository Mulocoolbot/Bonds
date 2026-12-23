use hmac::{Hmac, KeyInit, Mac};
use sha2::Sha256;
use subtle::ConstantTimeEq;

use crate::support::DomainError;

type HmacSha256 = Hmac<Sha256>;

pub fn sign_webhook_payload(secret: &str, timestamp: i64, raw_body: &[u8]) -> String {
    let mut mac = HmacSha256::new_from_slice(secret.as_bytes()).expect("HMAC accepts keys of any length");
    mac.update(timestamp.to_string().as_bytes());
    mac.update(b".");
    mac.update(raw_body);
    format!("sha256={}", hex::encode(mac.finalize().into_bytes()))
}

// Reject replayed timestamps (> max_skew_seconds) and compare HMAC digests in constant time.
pub fn verify_webhook_signature(
    secret: &str,
    signature_header: Option<&str>,
    timestamp_header: Option<&str>,
    raw_body: &[u8],
    now_unix: i64,
    max_skew_seconds: i64,
) -> Result<(), DomainError> {
    if secret.trim().is_empty() {
        return Err(DomainError::InvalidWebhookSignature);
    }

    let timestamp = timestamp_header
        .map(str::trim)
        .and_then(|value| value.parse::<i64>().ok())
        .ok_or(DomainError::InvalidWebhookSignature)?;

    let skew = now_unix.saturating_sub(timestamp).abs();
    if skew > max_skew_seconds {
        return Err(DomainError::InvalidWebhookSignature);
    }

    let provided = signature_header
        .map(str::trim)
        .and_then(|value| value.strip_prefix("sha256=").or(Some(value)))
        .ok_or(DomainError::InvalidWebhookSignature)?;

    let provided_bytes = hex::decode(provided).map_err(|_| DomainError::InvalidWebhookSignature)?;

    let expected_sig = sign_webhook_payload(secret, timestamp, raw_body);
    let expected_hex = expected_sig.strip_prefix("sha256=").unwrap_or(&expected_sig);
    let expected_bytes = hex::decode(expected_hex).map_err(|_| DomainError::InvalidWebhookSignature)?;

    if provided_bytes.len() != expected_bytes.len() {
        return Err(DomainError::InvalidWebhookSignature);
    }

    if provided_bytes.ct_eq(&expected_bytes).unwrap_u8() != 1 {
        return Err(DomainError::InvalidWebhookSignature);
    }

    Ok(())
}

use std::fmt;

use base64::Engine;
use base64::engine::general_purpose::URL_SAFE_NO_PAD;
use sha2::{Digest, Sha256};

pub struct GeneratedToken {
    pub raw: String,
    pub hash: String,
}

impl fmt::Debug for GeneratedToken {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("GeneratedToken")
            .field("raw", &"[REDACTED]")
            .field("hash", &self.hash)
            .finish()
    }
}

pub fn generate_invitation_token() -> laravel::Result<GeneratedToken> {
    let mut bytes = [0u8; 32];
    getrandom::fill(&mut bytes).map_err(|err| laravel::Error::msg(format!("CSPRNG failure: {err}")))?;

    let raw = URL_SAFE_NO_PAD.encode(bytes);
    let hash = hash_invitation_token(&raw);

    Ok(GeneratedToken { raw, hash })
}

// Store only the SHA-256 digest so database leaks cannot expose active invite links.
pub fn hash_invitation_token(raw_token: &str) -> String {
    hex::encode(Sha256::digest(raw_token.as_bytes()))
}

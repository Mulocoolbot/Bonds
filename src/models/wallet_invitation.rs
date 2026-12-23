use laravel::model::model;
use laravel::str::Uuid;
use laravel::time::Timestamp;

#[model]
pub struct WalletInvitation {
    pub id: Uuid,
    pub wallet_id: Uuid,
    pub email: String,
    #[serde(skip)]
    pub token_hash: String,
    pub invited_by: Uuid,
    pub expires_at: Timestamp,
    pub accepted_at: Option<Timestamp>,
    #[default]
    pub created_at: Timestamp,
}

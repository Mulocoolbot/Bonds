use laravel::model::model;
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum EmailParseStatus {
    Received,
    Parsed,
    Duplicate,
    Ignored,
    IgnoredNonTransaction,
    RejectedAuth,
    UnmatchedWallet,
    Failed,
}

#[model]
pub struct RawEmailLog {
    pub id: Uuid,
    pub wallet_id: Option<Uuid>,
    pub sender: String,
    pub subject: String,
    pub raw_headers: serde_json::Value,
    pub raw_body: String,
    pub parse_status: EmailParseStatus,
    pub parse_error: Option<String>,
    #[default]
    pub received_at: Timestamp,
}

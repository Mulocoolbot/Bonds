use laravel::model::model;
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransactionType {
    Income,
    Expense,
    Adjustment,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransactionSource {
    Manual,
    Email,
    Webhook,
}

#[model]
pub struct Transaction {
    pub id: Uuid,
    pub wallet_id: Uuid,
    pub recorded_by: Option<Uuid>,
    #[column("type")]
    #[serde(rename = "type")]
    pub kind: TransactionType,
    pub amount: i64,
    pub description: String,
    pub source: TransactionSource,
    pub external_ref: Option<String>,
    pub transacted_at: Timestamp,
    #[default]
    pub created_at: Timestamp,
}

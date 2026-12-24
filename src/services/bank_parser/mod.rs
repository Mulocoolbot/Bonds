pub mod superbank;
pub mod text;

use laravel::time::Timestamp;

use crate::models::TransactionType;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedTransaction {
    pub tx_type: TransactionType,
    pub amount: i64,
    pub description: String,
    pub account_identifier: String,
    pub external_ref: Option<String>,
    pub transacted_at: Timestamp,
}

#[derive(Debug, thiserror::Error, PartialEq, Eq)]
pub enum ParseError {
    #[error("non-transaction email: {0}")]
    NonTransaction(String),
    #[error("transaction amount not found")]
    MissingAmount,
    #[error("invalid transaction amount: {0}")]
    InvalidAmount(String),
    #[error("transaction type not recognized")]
    MissingTransactionType,
    #[error("account identifier not found")]
    MissingAccountIdentifier,
    #[error("invalid transaction timestamp: {0}")]
    InvalidTimestamp(String),
}

pub trait BankEmailParser: Send + Sync {
    fn bank_name(&self) -> &'static str;
    fn can_handle(&self, sender: &str, subject: &str, body: &str) -> bool;
    fn parse(&self, subject: &str, body: &str) -> Result<ParsedTransaction, ParseError>;

    fn parse_with_date_header(
        &self,
        subject: &str,
        body: &str,
        date_header: Option<&str>,
    ) -> Result<ParsedTransaction, ParseError> {
        let _ = date_header;
        self.parse(subject, body)
    }
}

pub use superbank::SuperbankParser;

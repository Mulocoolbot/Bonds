use laravel::errors::Status;

#[derive(Debug, thiserror::Error, Status)]
pub enum DomainError {
    #[error("Wallet not found")]
    #[status(404)]
    WalletNotFound,

    #[error("Transaction not found")]
    #[status(404)]
    TransactionNotFound,

    #[error("Only the wallet owner can perform this action")]
    #[status(403)]
    OwnerRequired,

    #[error("Monetary calculation overflowed i64 bounds")]
    #[status(422)]
    BalanceOverflow,

    #[error("Account identifier is already linked to another wallet")]
    #[status(422)]
    DuplicateAccountIdentifier,

    #[error("Invitation is invalid or has expired")]
    #[status(410)]
    InvitationInvalid,

    #[error("Invitation not found")]
    #[status(404)]
    InvitationNotFound,

    #[error("Signed-in account email does not match invitation email")]
    #[status(403)]
    InvitationEmailMismatch,

    #[error("Member not found")]
    #[status(404)]
    MemberNotFound,

    #[error("Cannot remove the wallet owner")]
    #[status(422)]
    CannotRemoveOwner,

    #[error("Invalid webhook signature or expired timestamp")]
    #[status(401)]
    InvalidWebhookSignature,

    #[error("Invalid statement import payload: {0}")]
    #[status(422)]
    InvalidImportFile(String),
}

use laravel::auth::{Access, policy};
use laravel::db;
use laravel::model::model;
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use serde::{Deserialize, Serialize};

use crate::models::User;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum WalletRole {
    Owner,
    Contributor,
}

#[model]
pub struct Wallet {
    pub id: Uuid,
    pub name: String,
    pub owner_id: Uuid,
    #[default]
    pub initial_balance: i64,
    pub account_identifier: Option<String>,
    pub created_at: Timestamp,
    pub updated_at: Timestamp,
}

pub struct WalletPolicy;

#[policy]
impl WalletPolicy {
    pub async fn view_wallet(user: &User, wallet_id: &Uuid) -> laravel::Result<Access> {
        Self::require_member(user, wallet_id).await
    }

    pub async fn view_transactions(user: &User, wallet_id: &Uuid) -> laravel::Result<Access> {
        Self::require_member(user, wallet_id).await
    }

    pub async fn adjust_balance(user: &User, wallet_id: &Uuid) -> laravel::Result<Access> {
        Self::require_member(user, wallet_id).await
    }

    pub async fn create_manual_transaction(user: &User, wallet_id: &Uuid) -> laravel::Result<Access> {
        Self::require_member(user, wallet_id).await
    }

    pub async fn update_wallet(user: &User, wallet_id: &Uuid) -> laravel::Result<Access> {
        Self::require_owner(user, wallet_id).await
    }

    pub async fn delete_wallet(user: &User, wallet_id: &Uuid) -> laravel::Result<Access> {
        Self::require_owner(user, wallet_id).await
    }

    pub async fn invite_member(user: &User, wallet_id: &Uuid) -> laravel::Result<Access> {
        Self::require_owner(user, wallet_id).await
    }

    pub async fn revoke_invitation(user: &User, wallet_id: &Uuid) -> laravel::Result<Access> {
        Self::require_owner(user, wallet_id).await
    }

    pub async fn resend_invitation(user: &User, wallet_id: &Uuid) -> laravel::Result<Access> {
        Self::require_owner(user, wallet_id).await
    }

    pub async fn remove_member(user: &User, wallet_id: &Uuid) -> laravel::Result<Access> {
        Self::require_owner(user, wallet_id).await
    }
}

impl WalletPolicy {
    async fn member_role(user: &User, wallet_id: &Uuid) -> laravel::Result<Option<WalletRole>> {
        let role = db::query!("SELECT role FROM wallet_members WHERE wallet_id = {wallet_id} AND user_id = {user.id}")
            .scalar::<String>()
            .await?;

        Ok(role.as_deref().map(|value| match value {
            "owner" => WalletRole::Owner,
            _ => WalletRole::Contributor,
        }))
    }

    async fn require_member(user: &User, wallet_id: &Uuid) -> laravel::Result<Access> {
        match Self::member_role(user, wallet_id).await? {
            Some(_) => Ok(Access::allow()),
            None => Ok(Access::deny_as_not_found()),
        }
    }

    async fn require_owner(user: &User, wallet_id: &Uuid) -> laravel::Result<Access> {
        match Self::member_role(user, wallet_id).await? {
            Some(WalletRole::Owner) => Ok(Access::allow()),
            Some(WalletRole::Contributor) => Ok(Access::deny("Only the wallet owner can perform this action.")),
            None => Ok(Access::deny_as_not_found()),
        }
    }
}

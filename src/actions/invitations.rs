use laravel::hash::Password;
use laravel::model::create;
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan};
use laravel::validation::invalid;
use laravel::{db, mail};
use serde::Serialize;

use crate::mail::{WalletInvitationMail, invite_url};
use crate::models::{User, WalletRole};
use crate::support::DomainError;
use crate::support::tokens::{generate_invitation_token, hash_invitation_token};

pub const INVITATION_TTL_HOURS: u32 = 48;

#[derive(Clone, Debug, PartialEq, Eq, Serialize, db::FromRow)]
pub struct InvitationRecord {
    pub id: Uuid,
    pub wallet_id: Uuid,
    pub email: String,
    pub invited_by: Uuid,
    pub expires_at: Timestamp,
    pub accepted_at: Option<Timestamp>,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WalletMemberSummary {
    pub user_id: Uuid,
    pub name: String,
    pub email: String,
    pub role: WalletRole,
    pub joined_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, db::FromRow)]
pub struct PendingInvitationSummary {
    pub id: Uuid,
    pub wallet_id: Uuid,
    pub email: String,
    pub invited_by: Uuid,
    pub inviter_name: String,
    pub expires_at: Timestamp,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WalletMembersPayload {
    pub members: Vec<WalletMemberSummary>,
    pub pending_invitations: Vec<PendingInvitationSummary>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum InvitationAccountState {
    Invalid,
    RegisterRequired,
    LoginRequired,
    ReadyToAccept,
    EmailMismatch,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InvitationConfirmation {
    pub valid: bool,
    pub account_state: InvitationAccountState,
    pub wallet_name: Option<String>,
    pub inviter_name: Option<String>,
    pub email: Option<String>,
    pub expires_at: Option<Timestamp>,
    pub current_user_email: Option<String>,
    pub email_matches: bool,
    pub can_accept: bool,
    pub login_url: Option<String>,
    pub message: Option<String>,
}

impl InvitationConfirmation {
    fn invalid() -> Self {
        Self {
            valid: false,
            account_state: InvitationAccountState::Invalid,
            wallet_name: None,
            inviter_name: None,
            email: None,
            expires_at: None,
            current_user_email: None,
            email_matches: false,
            can_accept: false,
            login_url: None,
            message: Some("Tautan undangan tidak valid atau sudah kedaluwarsa.".to_owned()),
        }
    }
}

#[derive(Debug, db::FromRow)]
struct InvitationDetailRow {
    email: String,
    expires_at: Timestamp,
    accepted_at: Option<Timestamp>,
    wallet_name: String,
    inviter_name: String,
}

#[derive(Debug, db::FromRow)]
struct WalletMemberRow {
    user_id: Uuid,
    name: String,
    email: String,
    role: String,
    joined_at: Timestamp,
}

#[derive(Debug, db::FromRow)]
struct PendingStatusRow {
    id: Uuid,
    expires_at: Timestamp,
}

pub async fn create(inviter: &User, wallet_id: Uuid, raw_email: &str) -> laravel::Result<InvitationRecord> {
    let email = raw_email.trim().to_lowercase();
    let now_zdt = laravel::now();
    let now = now_zdt.timestamp();
    let expires_at = now_zdt.plus((INVITATION_TTL_HOURS as i64).hours()).timestamp();

    let (record, mail_payload) = db::transaction(async |tx| {
        let wallet_name: String = db::query!(
            tx,
            "SELECT name FROM wallets WHERE id = {wallet_id} FOR UPDATE"
        )
        .scalar()
        .await?
        .ok_or(DomainError::WalletNotFound)?;

        let already_member: bool = db::query!(
            tx,
            "SELECT EXISTS(
                SELECT 1 FROM wallet_members wm
                INNER JOIN users u ON u.id = wm.user_id
                WHERE wm.wallet_id = {wallet_id} AND u.email = {email}
            )"
        )
        .scalar()
        .await?
        .unwrap_or(false);

        if already_member {
            invalid!(email => "Email tersebut sudah menjadi anggota aktif dompet ini.");
        }

        let existing = db::query!(
            tx,
            "SELECT id, expires_at FROM wallet_invitations
            WHERE wallet_id = {wallet_id} AND email = {email} AND accepted_at IS NULL"
        )
        .select_one_as::<PendingStatusRow>()
        .await?;

        if let Some(pending) = existing {
            if pending.expires_at > now {
                invalid!(email => "Undangan untuk email ini masih aktif. Gunakan Kirim Ulang untuk memperbarui tautan.");
            }
            db::query!(
                tx,
                "DELETE FROM wallet_invitations WHERE id = {pending.id}"
            )
            .delete()
            .await?;
        }

        let token = generate_invitation_token()?;
        let record = db::query!(
            tx,
            "INSERT INTO wallet_invitations (wallet_id, email, token_hash, invited_by, expires_at, created_at)
            VALUES ({wallet_id}, {email}, {token.hash}, {inviter.id}, {expires_at}, {now})
            RETURNING id, wallet_id, email, invited_by, expires_at, accepted_at, created_at"
        )
        .select_one_as::<InvitationRecord>()
        .await?
        .ok_or_else(|| laravel::Error::msg("Failed to create invitation"))?;

        let mail_payload = WalletInvitationMail {
            wallet_name,
            inviter_name: inviter.name.clone(),
            invite_url: invite_url(&token.raw),
            expires_hours: INVITATION_TTL_HOURS,
        };

        Ok((record, mail_payload))
    })
    .await?;

    mail::to(&email).queue(mail_payload).await?;

    Ok(record)
}

pub async fn inspect(raw_token: &str, current_user: Option<&User>) -> laravel::Result<InvitationConfirmation> {
    let token_hash = hash_invitation_token(raw_token);
    let now = laravel::now().timestamp();

    let Some(detail) = db::query!(
        "SELECT wi.email, wi.expires_at, wi.accepted_at, w.name AS wallet_name, u.name AS inviter_name
        FROM wallet_invitations wi
        INNER JOIN wallets w ON w.id = wi.wallet_id
        INNER JOIN users u ON u.id = wi.invited_by
        WHERE wi.token_hash = {token_hash}"
    )
    .select_one_as::<InvitationDetailRow>()
    .await?
    else {
        return Ok(InvitationConfirmation::invalid());
    };

    if detail.accepted_at.is_some() || detail.expires_at <= now {
        return Ok(InvitationConfirmation::invalid());
    }

    if let Some(user) = current_user {
        let email_matches = user.email.eq_ignore_ascii_case(&detail.email);
        let (account_state, message) = if email_matches {
            (InvitationAccountState::ReadyToAccept, None)
        } else {
            (
                InvitationAccountState::EmailMismatch,
                Some(
                    "Akun yang sedang masuk tidak cocok dengan email undangan. Keluar untuk berganti akun.".to_owned(),
                ),
            )
        };

        return Ok(InvitationConfirmation {
            valid: true,
            account_state,
            wallet_name: Some(detail.wallet_name),
            inviter_name: Some(detail.inviter_name),
            email: Some(detail.email),
            expires_at: Some(detail.expires_at),
            current_user_email: Some(user.email.clone()),
            email_matches,
            can_accept: email_matches,
            login_url: None,
            message,
        });
    }

    let account_exists: bool = db::query!("SELECT EXISTS(SELECT 1 FROM users WHERE email = {detail.email})")
        .scalar()
        .await?
        .unwrap_or(false);

    let (account_state, login_url) = if account_exists {
        (InvitationAccountState::LoginRequired, Some("/login".to_owned()))
    } else {
        (InvitationAccountState::RegisterRequired, None)
    };

    Ok(InvitationConfirmation {
        valid: true,
        account_state,
        wallet_name: Some(detail.wallet_name),
        inviter_name: Some(detail.inviter_name),
        email: Some(detail.email),
        expires_at: Some(detail.expires_at),
        current_user_email: None,
        email_matches: false,
        can_accept: false,
        login_url,
        message: None,
    })
}

pub async fn accept(user: &User, raw_token: &str) -> laravel::Result<Uuid> {
    let token_hash = hash_invitation_token(raw_token);
    let now = laravel::now().timestamp();

    db::transaction(async |tx| {
        let active_email: Option<String> = db::query!(
            tx,
            "SELECT email FROM wallet_invitations
            WHERE token_hash = {token_hash} AND accepted_at IS NULL AND expires_at > {now}"
        )
        .scalar()
        .await?;

        if let Some(invited_email) = active_email
            && !user.email.eq_ignore_ascii_case(&invited_email)
        {
            return Err(DomainError::InvitationEmailMismatch.into());
        }

        // Atomic update ensures only one concurrent claim wins the invitation token.
        let wallet_id: Uuid = db::query!(
            tx,
            "UPDATE wallet_invitations
            SET accepted_at = {now}
            WHERE token_hash = {token_hash}
              AND accepted_at IS NULL
              AND expires_at > {now}
            RETURNING wallet_id"
        )
        .scalar()
        .await?
        .ok_or(DomainError::InvitationInvalid)?;

        db::query!(
            tx,
            "INSERT INTO wallet_members (wallet_id, user_id, role, created_at)
            VALUES ({wallet_id}, {user.id}, 'contributor', {now})
            ON CONFLICT (wallet_id, user_id) DO NOTHING"
        )
        .insert()
        .await?;

        Ok(wallet_id)
    })
    .await
}

pub async fn register_and_accept(
    raw_token: &str,
    submitted_email: Option<&str>,
    name: &str,
    password: &Password,
) -> laravel::Result<(User, Uuid)> {
    let token_hash = hash_invitation_token(raw_token);
    let now = laravel::now().timestamp();

    db::transaction(async |tx| {
        let invited_email: String = db::query!(
            tx,
            "SELECT email FROM wallet_invitations
            WHERE token_hash = {token_hash} AND accepted_at IS NULL AND expires_at > {now}"
        )
        .scalar()
        .await?
        .ok_or(DomainError::InvitationInvalid)?;

        if let Some(email) = submitted_email.map(str::trim).filter(|s| !s.is_empty())
            && !email.eq_ignore_ascii_case(&invited_email)
        {
            return Err(DomainError::InvitationEmailMismatch.into());
        }

        let exists: bool = db::query!(tx, "SELECT EXISTS(SELECT 1 FROM users WHERE email = {invited_email})")
            .scalar()
            .await?
            .unwrap_or(false);

        if exists {
            invalid!(email => "Email ini sudah terdaftar. Silakan masuk terlebih dahulu.");
        }

        let user = create!(User {
            name: name.trim(),
            email: &invited_email,
            password,
        })
        .await?;

        // Atomic update prevents duplicate registration/claim races on the same token.
        let wallet_id: Uuid = db::query!(
            tx,
            "UPDATE wallet_invitations
            SET accepted_at = {now}
            WHERE token_hash = {token_hash}
              AND accepted_at IS NULL
              AND expires_at > {now}
            RETURNING wallet_id"
        )
        .scalar()
        .await?
        .ok_or(DomainError::InvitationInvalid)?;

        db::query!(
            tx,
            "INSERT INTO wallet_members (wallet_id, user_id, role, created_at)
            VALUES ({wallet_id}, {user.id}, 'contributor', {now})
            ON CONFLICT (wallet_id, user_id) DO NOTHING"
        )
        .insert()
        .await?;

        Ok((user, wallet_id))
    })
    .await
}

pub async fn decline(user: &User, raw_token: &str) -> laravel::Result<()> {
    let token_hash = hash_invitation_token(raw_token);
    let now = laravel::now().timestamp();

    let invited_email: String = db::query!(
        "SELECT email FROM wallet_invitations
        WHERE token_hash = {token_hash} AND accepted_at IS NULL AND expires_at > {now}"
    )
    .scalar()
    .await?
    .ok_or(DomainError::InvitationInvalid)?;

    if !user.email.eq_ignore_ascii_case(&invited_email) {
        return Err(DomainError::InvitationEmailMismatch.into());
    }

    db::query!("DELETE FROM wallet_invitations WHERE token_hash = {token_hash} AND accepted_at IS NULL")
        .delete()
        .await?;

    Ok(())
}

pub async fn list_members(wallet_id: Uuid) -> laravel::Result<WalletMembersPayload> {
    let now = laravel::now().timestamp();

    let member_rows = db::query!(
        "SELECT wm.user_id, u.name, u.email, wm.role, wm.created_at AS joined_at
        FROM wallet_members wm
        INNER JOIN users u ON u.id = wm.user_id
        WHERE wm.wallet_id = {wallet_id}
        ORDER BY CASE WHEN wm.role = 'owner' THEN 0 ELSE 1 END, wm.created_at ASC"
    )
    .select_as::<WalletMemberRow>()
    .await?;

    let members = member_rows
        .into_iter()
        .map(|row| WalletMemberSummary {
            user_id: row.user_id,
            name: row.name,
            email: row.email,
            role: match row.role.as_str() {
                "owner" => WalletRole::Owner,
                _ => WalletRole::Contributor,
            },
            joined_at: row.joined_at,
        })
        .collect();

    let pending_invitations = db::query!(
        "SELECT wi.id, wi.wallet_id, wi.email, wi.invited_by, u.name AS inviter_name, wi.expires_at, wi.created_at
        FROM wallet_invitations wi
        INNER JOIN users u ON u.id = wi.invited_by
        WHERE wi.wallet_id = {wallet_id} AND wi.accepted_at IS NULL AND wi.expires_at > {now}
        ORDER BY wi.created_at DESC"
    )
    .select_as::<PendingInvitationSummary>()
    .await?;

    Ok(WalletMembersPayload {
        members,
        pending_invitations,
    })
}

pub async fn revoke(wallet_id: Uuid, invitation_id: Uuid) -> laravel::Result<()> {
    let deleted = db::query!(
        "DELETE FROM wallet_invitations
        WHERE id = {invitation_id} AND wallet_id = {wallet_id} AND accepted_at IS NULL"
    )
    .delete()
    .await?;

    if deleted == 0 {
        return Err(DomainError::InvitationNotFound.into());
    }

    Ok(())
}

pub async fn resend(inviter: &User, wallet_id: Uuid, invitation_id: Uuid) -> laravel::Result<InvitationRecord> {
    let now_zdt = laravel::now();
    let expires_at = now_zdt.plus((INVITATION_TTL_HOURS as i64).hours()).timestamp();

    let (record, mail_payload) = db::transaction(async |tx| {
        let token = generate_invitation_token()?;

        let record = db::query!(
            tx,
            "UPDATE wallet_invitations
            SET token_hash = {token.hash}, expires_at = {expires_at}
            WHERE id = {invitation_id} AND wallet_id = {wallet_id} AND accepted_at IS NULL
            RETURNING id, wallet_id, email, invited_by, expires_at, accepted_at, created_at"
        )
        .select_one_as::<InvitationRecord>()
        .await?
        .ok_or(DomainError::InvitationNotFound)?;

        let wallet_name: String = db::query!(tx, "SELECT name FROM wallets WHERE id = {wallet_id}")
            .scalar()
            .await?
            .ok_or(DomainError::WalletNotFound)?;

        let mail_payload = WalletInvitationMail {
            wallet_name,
            inviter_name: inviter.name.clone(),
            invite_url: invite_url(&token.raw),
            expires_hours: INVITATION_TTL_HOURS,
        };

        Ok((record, mail_payload))
    })
    .await?;

    mail::to(&record.email).queue(mail_payload).await?;

    Ok(record)
}

pub async fn remove_member(wallet_id: Uuid, target_user_id: Uuid) -> laravel::Result<()> {
    let role: String =
        db::query!("SELECT role FROM wallet_members WHERE wallet_id = {wallet_id} AND user_id = {target_user_id}")
            .scalar()
            .await?
            .ok_or(DomainError::MemberNotFound)?;

    if role == "owner" {
        return Err(DomainError::CannotRemoveOwner.into());
    }

    db::query!("DELETE FROM wallet_members WHERE wallet_id = {wallet_id} AND user_id = {target_user_id}")
        .delete()
        .await?;

    Ok(())
}

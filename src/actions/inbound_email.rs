use std::sync::LazyLock;

use laravel::db;
use laravel::str::Uuid;
use regex::Regex;
use serde::{Deserialize, Serialize};

use crate::config::superbank::Superbank;
use crate::models::TransactionType;
use crate::services::bank_parser::text::{fallback_external_ref, strip_html_to_plain_text};
use crate::services::bank_parser::{BankEmailParser, ParseError, SuperbankParser};

static FULL_EMAIL_ADDR_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[A-Za-z0-9._%+-]+@[A-Za-z0-9.-]+\.[A-Za-z]{2,}$").expect("valid email regex"));
static SPF_RESULT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bspf=(pass|fail|softfail|neutral|none|permerror|temperror)\b").expect("valid spf regex")
});
static DKIM_RESULT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)\bdkim=(pass|fail|neutral|none|permerror|temperror)\b").expect("valid dkim regex")
});
static DKIM_DOMAIN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)header\.d=([A-Za-z0-9.-]+)").expect("valid dkim domain regex"));
static DKIM_SIG_DOMAIN_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\bd=([A-Za-z0-9.-]+)").expect("valid dkim sig d regex"));

#[derive(Clone, Debug, Deserialize)]
pub struct InboundEmailPayload {
    pub sender: String,
    pub subject: String,
    #[serde(default = "empty_json_object")]
    pub headers: serde_json::Value,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub html_body: Option<String>,
    #[serde(default)]
    pub spf: Option<String>,
    #[serde(default)]
    pub dkim: Option<String>,
    #[serde(default)]
    pub dkim_domain: Option<String>,
}

fn empty_json_object() -> serde_json::Value {
    serde_json::Value::Object(Default::default())
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct InboundWebhookOutcome {
    pub status: &'static str,
    pub log_id: Uuid,
    pub wallet_id: Option<Uuid>,
    pub transaction_id: Option<Uuid>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, db::FromRow)]
pub struct EmailLogSummary {
    pub id: Uuid,
    pub sender: String,
    pub subject: String,
    pub parse_status: String,
    pub parse_error: Option<String>,
    pub received_at: laravel::time::Timestamp,
}

pub async fn recent_logs_for_wallet(wallet_id: Uuid, limit: i64) -> laravel::Result<Vec<EmailLogSummary>> {
    db::query!(
        "SELECT id, sender, subject, parse_status, parse_error, received_at
        FROM raw_email_logs
        WHERE wallet_id = {wallet_id}
        ORDER BY received_at DESC, id DESC
        LIMIT {limit}"
    )
    .select_as::<EmailLogSummary>()
    .await
}

pub async fn process(payload: InboundEmailPayload, config: &Superbank) -> laravel::Result<InboundWebhookOutcome> {
    let raw_body = if payload.body.trim().is_empty() {
        payload.html_body.clone().unwrap_or_default()
    } else {
        payload.body.clone()
    };

    let now = laravel::now().timestamp();
    // Always archive the raw payload before parsing so bank template changes remain debuggable.
    let log_id: Uuid = db::query!(
        "INSERT INTO raw_email_logs (wallet_id, sender, subject, raw_headers, raw_body, parse_status, received_at)
        VALUES (NULL, {payload.sender}, {payload.subject}, {payload.headers}, {raw_body}, 'received', {now})
        RETURNING id"
    )
    .scalar()
    .await?
    .ok_or_else(|| laravel::Error::msg("Failed to archive raw email log"))?;

    if let Err(reason) = verify_sender_auth(&payload, config) {
        update_log_status(log_id, None, "rejected_auth", Some(&reason)).await?;
        return Ok(InboundWebhookOutcome {
            status: "rejected_auth",
            log_id,
            wallet_id: None,
            transaction_id: None,
        });
    }

    let parser = SuperbankParser;
    let effective_body = match (&payload.body, &payload.html_body) {
        (text, Some(html)) if !text.trim().is_empty() && !html.trim().is_empty() => {
            format!("{text}\n{}", strip_html_to_plain_text(html))
        }
        (_, Some(html)) if !html.trim().is_empty() => html.clone(),
        (text, _) => text.clone(),
    };

    if !parser.can_handle(&payload.sender, &payload.subject, &effective_body) {
        update_log_status(
            log_id,
            None,
            "ignored_non_transaction",
            Some("unsupported bank sender or content"),
        )
        .await?;
        return Ok(InboundWebhookOutcome {
            status: "ignored_non_transaction",
            log_id,
            wallet_id: None,
            transaction_id: None,
        });
    }

    let parsed = match parser.parse(&payload.subject, &effective_body) {
        Ok(parsed) => parsed,
        Err(ParseError::NonTransaction(reason)) => {
            update_log_status(log_id, None, "ignored_non_transaction", Some(&reason)).await?;
            return Ok(InboundWebhookOutcome {
                status: "ignored_non_transaction",
                log_id,
                wallet_id: None,
                transaction_id: None,
            });
        }
        Err(err) => {
            let reason = err.to_string();
            update_log_status(log_id, None, "failed", Some(&reason)).await?;
            return Ok(InboundWebhookOutcome {
                status: "failed",
                log_id,
                wallet_id: None,
                transaction_id: None,
            });
        }
    };

    let Some(wallet_id) = match_wallet(&parsed.account_identifier).await? else {
        let reason = format!("no wallet matched account_identifier '{}'", parsed.account_identifier);
        update_log_status(log_id, None, "unmatched_wallet", Some(&reason)).await?;
        return Ok(InboundWebhookOutcome {
            status: "unmatched_wallet",
            log_id,
            wallet_id: None,
            transaction_id: None,
        });
    };

    let external_ref = parsed.external_ref.clone().unwrap_or_else(|| {
        fallback_external_ref(
            wallet_id,
            parsed.transacted_at,
            parsed.amount,
            parsed.tx_type,
            &parsed.description,
        )
    });
    let kind_sql = match parsed.tx_type {
        TransactionType::Income => "income",
        TransactionType::Expense => "expense",
        TransactionType::Adjustment => "adjustment",
    };
    let clean_description = strip_html_to_plain_text(&parsed.description);

    let tx_id: Option<Uuid> = db::transaction(async |tx| {
        let inserted: Option<Uuid> = db::query!(
            tx,
            "INSERT INTO transactions (wallet_id, recorded_by, type, amount, description, source, external_ref, transacted_at, created_at)
            VALUES ({wallet_id}, NULL, {kind_sql}, {parsed.amount}, {clean_description}, 'webhook', {external_ref}, {parsed.transacted_at}, {now})
            ON CONFLICT (external_ref) DO NOTHING
            RETURNING id"
        )
        .scalar()
        .await?;

        let status = if inserted.is_some() {
            "parsed"
        } else {
            "duplicate"
        };
        db::query!(
            tx,
            "UPDATE raw_email_logs
            SET wallet_id = {wallet_id}, parse_status = {status}, parse_error = NULL
            WHERE id = {log_id}"
        )
        .update()
        .await?;

        Ok(inserted)
    })
    .await?;

    let status = if tx_id.is_some() { "parsed" } else { "duplicate" };

    Ok(InboundWebhookOutcome {
        status,
        log_id,
        wallet_id: Some(wallet_id),
        transaction_id: tx_id,
    })
}

async fn update_log_status(
    log_id: Uuid,
    wallet_id: Option<Uuid>,
    status: &str,
    error: Option<&str>,
) -> laravel::Result<()> {
    db::query!(
        "UPDATE raw_email_logs
        SET wallet_id = {wallet_id}, parse_status = {status}, parse_error = {error}
        WHERE id = {log_id}"
    )
    .update()
    .await?;

    Ok(())
}

fn verify_sender_auth(payload: &InboundEmailPayload, config: &Superbank) -> Result<(), String> {
    let sender_domain =
        extract_sender_domain(&payload.sender).ok_or_else(|| "invalid sender email address".to_owned())?;

    let allowed = config.allowed_domain_list();
    if !allowed.iter().any(|domain| domain_matches(&sender_domain, domain)) {
        return Err(format!("sender domain '{sender_domain}' is not allowed"));
    }

    let auth_results = header_value(&payload.headers, &config.auth_results_header)
        .or_else(|| header_value(&payload.headers, "authentication-results"))
        .map(|s| s.to_ascii_lowercase());

    if config.require_spf_pass
        && !auth_mechanism_passed(payload.spf.as_deref(), auth_results.as_deref(), &SPF_RESULT_RE)
    {
        return Err("SPF check did not pass".to_owned());
    }

    if config.require_dkim_pass {
        if !auth_mechanism_passed(payload.dkim.as_deref(), auth_results.as_deref(), &DKIM_RESULT_RE) {
            return Err("DKIM check did not pass".to_owned());
        }

        let dkim_domains = config.dkim_domain_list();
        if !dkim_domains.is_empty() {
            let signing_domain = payload
                .dkim_domain
                .as_deref()
                .map(|s| s.trim().to_ascii_lowercase())
                .or_else(|| {
                    auth_results
                        .as_deref()
                        .and_then(|h| DKIM_DOMAIN_RE.captures(h))
                        .map(|c| c[1].to_ascii_lowercase())
                })
                .or_else(|| {
                    header_value(&payload.headers, "dkim-signature")
                        .and_then(|h| DKIM_SIG_DOMAIN_RE.captures(h))
                        .map(|c| c[1].to_ascii_lowercase())
                });

            match signing_domain {
                Some(ref signed) if dkim_domains.iter().any(|allowed| domain_matches(signed, allowed)) => {}
                Some(signed) => {
                    return Err(format!("DKIM domain '{signed}' is not allowed"));
                }
                None => {
                    return Err("DKIM signing domain missing".to_owned());
                }
            }
        }
    }

    Ok(())
}

// Require every reported SPF/DKIM result (payload and header) to equal pass.
fn auth_mechanism_passed(payload_value: Option<&str>, auth_results: Option<&str>, pattern: &Regex) -> bool {
    let mut saw_any = false;

    if let Some(value) = payload_value.map(str::trim).filter(|s| !s.is_empty()) {
        saw_any = true;
        if !value.eq_ignore_ascii_case("pass") {
            return false;
        }
    }

    if let Some(header) = auth_results {
        for caps in pattern.captures_iter(header) {
            saw_any = true;
            if !caps[1].eq_ignore_ascii_case("pass") {
                return false;
            }
        }
    }

    saw_any
}

fn extract_sender_domain(sender: &str) -> Option<String> {
    let trimmed = sender.trim();
    // Use only the angle-bracket address so display-name spoofing cannot match allowed domains.
    let email = if trimmed.contains('<') || trimmed.contains('>') {
        let inner = trimmed.strip_suffix('>')?;
        let start = inner.rfind('<')?;
        let addr = &inner[start + 1..];
        if addr.contains('<') || addr.contains('>') || addr.contains(char::is_whitespace) {
            return None;
        }
        addr
    } else {
        trimmed
    };

    if !FULL_EMAIL_ADDR_RE.is_match(email) {
        return None;
    }

    email.split_once('@').map(|(_, domain)| domain.to_ascii_lowercase())
}

fn domain_matches(candidate: &str, allowed: &str) -> bool {
    let c = candidate.trim().trim_end_matches('.').to_ascii_lowercase();
    let a = allowed.trim().trim_end_matches('.').to_ascii_lowercase();
    c == a || c.ends_with(&format!(".{a}"))
}

fn header_value<'a>(headers: &'a serde_json::Value, name: &str) -> Option<&'a str> {
    let map = headers.as_object()?;
    let target = name.to_ascii_lowercase();
    map.iter()
        .find(|(k, _)| k.to_ascii_lowercase() == target)
        .and_then(|(_, v)| v.as_str())
}

async fn match_wallet(identifier: &str) -> laravel::Result<Option<Uuid>> {
    let normalized = identifier.trim().to_ascii_lowercase();
    if normalized.is_empty() {
        return Ok(None);
    }

    let exact: Option<Uuid> = db::query!(
        "SELECT id FROM wallets
        WHERE account_identifier IS NOT NULL
          AND LOWER(BTRIM(account_identifier)) = {normalized}
        LIMIT 1"
    )
    .scalar()
    .await?;

    if exact.is_some() {
        return Ok(exact);
    }

    if normalized.len() == 4 && normalized.chars().all(|c| c.is_ascii_digit()) {
        return db::query!(
            "SELECT id FROM wallets
            WHERE account_identifier IS NOT NULL
              AND RIGHT(BTRIM(account_identifier), 4) = {normalized}
            LIMIT 1"
        )
        .scalar()
        .await;
    }

    Ok(None)
}

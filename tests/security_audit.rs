use app::actions::ledger::{MAX_MONETARY_AMOUNT, MIN_MONETARY_AMOUNT, calculate_balance};
use app::mail::WalletInvitationMail;
use app::models::User;
use app::services::bank_parser::text::{parse_rupiah_to_i64, strip_html_to_plain_text};
use app::support::redirect::{INTENDED_URL_KEY, sanitize_intended_url};
use app::support::webhook_auth::sign_webhook_payload;
use laravel::db;
use laravel::mail;
use laravel::model::create;
use laravel::str::Uuid;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

const TEST_SECRET: &str = "audit-superbank-webhook-secret-9876543210";

fn audit_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("SUPERBANK_WEBHOOK_SECRET", TEST_SECRET),
            ("SUPERBANK_ALLOWED_DOMAINS", "no-reply.superbank.id,superbank.id"),
            ("SUPERBANK_DKIM_DOMAINS", "no-reply.superbank.id,superbank.id"),
            ("SUPERBANK_WEBHOOK_MAX_SKEW_SECONDS", "300"),
        ])
        .create()
}

fn signed_webhook(app: &Application, body: &serde_json::Value, timestamp: i64, secret: &str) -> TestRequest {
    let raw = serde_json::to_vec(body).expect("serialize webhook body");
    let sig = sign_webhook_payload(secret, timestamp, &raw);
    app.post("/api/webhooks/email/inbound")
        .header("content-type", "application/json")
        .header("x-bonds-timestamp", timestamp.to_string())
        .header("x-bonds-signature", sig)
        .body(raw)
}

async fn create_wallet(app: &Application, owner: &User, name: &str, identifier: &str) -> Uuid {
    let res = app
        .post("/wallets")
        .acting_as(owner)
        .json(json!({
            "name": name,
            "initial_balance": 1_000_000_i64,
            "account_identifier": identifier,
        }))
        .await;
    res.assert_created();
    res.json()["id"].as_str().unwrap().parse().unwrap()
}

fn extract_token(invite_url: &str) -> String {
    invite_url.rsplit('/').next().expect("invite token").to_owned()
}

#[laravel::test(app = audit_app)]
async fn vector_1_idor_and_policy_escalation(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let contributor = User::factory().create().await?;
    let wallet_a = create_wallet(&app, &owner, "Dompet Owner", "1111").await;
    let wallet_b = create_wallet(&app, &outsider, "Dompet Outsider", "2222").await;
    let _mail = mail::fake();

    let tx_res = app
        .post(format!("/wallets/{wallet_a}/transactions"))
        .acting_as(&owner)
        .json(json!({
            "type": "income",
            "amount": 250_000_i64,
            "description": "Gaji Uji",
        }))
        .await;
    tx_res.assert_created();
    let tx_a_id: Uuid = tx_res.json()["id"].as_str().unwrap().parse().unwrap();

    let inv_res = app
        .post(format!("/wallets/{wallet_a}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": "pending-audit@bonds.test" }))
        .await;
    inv_res.assert_created();
    let inv_id: Uuid = inv_res.json()["id"].as_str().unwrap().parse().unwrap();

    let now = laravel::now().timestamp();
    db::query!(
        "INSERT INTO wallet_members (wallet_id, user_id, role, created_at)
        VALUES ({wallet_a}, {contributor.id}, 'contributor', {now})"
    )
    .insert()
    .await?;

    // Non-member IDOR checks on wallet A.
    app.get(format!("/wallets/{wallet_a}"))
        .acting_as(&outsider)
        .json(json!({}))
        .await
        .assert_not_found();
    app.patch(format!("/wallets/{wallet_a}"))
        .acting_as(&outsider)
        .json(json!({ "name": "Hacked" }))
        .await
        .assert_not_found();
    app.delete(format!("/wallets/{wallet_a}"))
        .acting_as(&outsider)
        .json(json!({}))
        .await
        .assert_not_found();
    app.get(format!("/wallets/{wallet_a}/transactions"))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.post(format!("/wallets/{wallet_a}/transactions"))
        .acting_as(&outsider)
        .json(json!({ "type": "expense", "amount": 1000_i64, "description": "IDOR" }))
        .await
        .assert_not_found();
    app.post(format!("/wallets/{wallet_a}/adjust-balance"))
        .acting_as(&outsider)
        .json(json!({ "target_balance": 0_i64 }))
        .await
        .assert_not_found();
    app.post(format!("/wallets/{wallet_a}/invitations"))
        .acting_as(&outsider)
        .json(json!({ "email": "idor@bonds.test" }))
        .await
        .assert_not_found();
    app.get(format!("/wallets/{wallet_a}/members"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    // Cross-wallet transaction tampering via outsider's own wallet ID.
    app.patch(format!("/wallets/{wallet_b}/transactions/{tx_a_id}"))
        .acting_as(&outsider)
        .json(json!({ "description": "Cross wallet tamper" }))
        .await
        .assert_not_found();
    app.delete(format!("/wallets/{wallet_b}/transactions/{tx_a_id}"))
        .acting_as(&outsider)
        .json(json!({}))
        .await
        .assert_not_found();

    // Contributor escalation checks for owner-only actions.
    app.patch(format!("/wallets/{wallet_a}"))
        .acting_as(&contributor)
        .json(json!({ "account_identifier": "9999" }))
        .await
        .assert_forbidden();
    app.delete(format!("/wallets/{wallet_a}"))
        .acting_as(&contributor)
        .json(json!({}))
        .await
        .assert_forbidden();
    app.post(format!("/wallets/{wallet_a}/invitations"))
        .acting_as(&contributor)
        .json(json!({ "email": "escalate@bonds.test" }))
        .await
        .assert_forbidden();
    app.post(format!("/wallets/{wallet_a}/invitations/{inv_id}/resend"))
        .acting_as(&contributor)
        .json(json!({}))
        .await
        .assert_forbidden();
    app.delete(format!("/wallets/{wallet_a}/invitations/{inv_id}"))
        .acting_as(&contributor)
        .json(json!({}))
        .await
        .assert_forbidden();
    app.delete(format!("/wallets/{wallet_a}/members/{}", owner.id))
        .acting_as(&contributor)
        .json(json!({}))
        .await
        .assert_forbidden();

    Ok(())
}

#[laravel::test(app = audit_app)]
async fn vector_2_five_concurrent_claims_and_token_security(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let invitee = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Dompet Konkuren", "3333").await;
    let mail = mail::fake();

    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": invitee.email }))
        .await
        .assert_created();
    let token_race = extract_token(&mail.queued::<WalletInvitationMail>()[0].mailable().invite_url);

    // Ensure raw_token is never echoed back in JSON inspection payloads.
    let inspect_guest = app.get(format!("/invitations/{token_race}")).json(json!({})).await;
    inspect_guest.assert_ok();
    let inspect_body = inspect_guest.json().to_string();
    assert!(!inspect_body.contains(&token_race));
    assert!(!inspect_body.contains("actionUrls"));
    assert!(!inspect_body.contains("token_hash"));
    assert_eq!(inspect_guest.json()["login_url"], "/login");

    // Five concurrent claims: strictly one succeeds (200), four get 410.
    let r1 = app
        .post(format!("/invitations/{token_race}/accept"))
        .acting_as(&invitee)
        .json(json!({}));
    let r2 = app
        .post(format!("/invitations/{token_race}/accept"))
        .acting_as(&invitee)
        .json(json!({}));
    let r3 = app
        .post(format!("/invitations/{token_race}/accept"))
        .acting_as(&invitee)
        .json(json!({}));
    let r4 = app
        .post(format!("/invitations/{token_race}/accept"))
        .acting_as(&invitee)
        .json(json!({}));
    let r5 = app
        .post(format!("/invitations/{token_race}/accept"))
        .acting_as(&invitee)
        .json(json!({}));
    let (a, b, c, d, e) = tokio::join!(r1, r2, r3, r4, r5);
    let mut statuses = [
        a.status().as_u16(),
        b.status().as_u16(),
        c.status().as_u16(),
        d.status().as_u16(),
        e.status().as_u16(),
    ];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 410, 410, 410, 410]);

    let count: i64 =
        db::query!("SELECT COUNT(*) FROM wallet_members WHERE wallet_id = {wallet_id} AND user_id = {invitee.id}")
            .scalar()
            .await?
            .unwrap_or(0);
    assert_eq!(count, 1);

    // Already-used token cannot be claimed again.
    app.post(format!("/invitations/{token_race}/accept"))
        .acting_as(&invitee)
        .json(json!({}))
        .await
        .assert_status(410);

    // Resend invalidates previous token; revoke invalidates the rotated token.
    let target = User::factory().create().await?;
    let inv_res = app
        .post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": target.email }))
        .await;
    inv_res.assert_created();
    let inv_id: Uuid = inv_res.json()["id"].as_str().unwrap().parse().unwrap();
    let old_token = extract_token(&mail.queued::<WalletInvitationMail>()[1].mailable().invite_url);

    app.post(format!("/wallets/{wallet_id}/invitations/{inv_id}/resend"))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_ok();
    let new_token = extract_token(&mail.queued::<WalletInvitationMail>()[2].mailable().invite_url);

    app.post(format!("/invitations/{old_token}/accept"))
        .acting_as(&target)
        .json(json!({}))
        .await
        .assert_status(410);

    app.delete(format!("/wallets/{wallet_id}/invitations/{inv_id}"))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_no_content();
    app.post(format!("/invitations/{new_token}/accept"))
        .acting_as(&target)
        .json(json!({}))
        .await
        .assert_status(410);

    // Expired token is rejected with 410.
    let late = User::factory().create().await?;
    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": late.email }))
        .await
        .assert_created();
    let exp_token = extract_token(&mail.queued::<WalletInvitationMail>()[3].mailable().invite_url);
    app.travel(49.hours());

    app.post(format!("/invitations/{exp_token}/accept"))
        .acting_as(&late)
        .json(json!({}))
        .await
        .assert_status(410);

    Ok(())
}

#[laravel::test(app = audit_app)]
async fn vector_3_email_bypass_open_redirect_and_locked_email_tampering(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let victim = create!(User {
        name: "Korban Audit",
        email: "korban@bonds.test",
        password: "ValidPassword123!",
    })
    .await?;
    let attacker = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Dompet Privat", "4444").await;
    let mail = mail::fake();

    // Direct accept bypass attempt with mismatched logged-in email.
    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": victim.email }))
        .await
        .assert_created();
    let victim_token = extract_token(&mail.queued::<WalletInvitationMail>()[0].mailable().invite_url);

    app.post(format!("/invitations/{victim_token}/accept"))
        .acting_as(&attacker)
        .json(json!({}))
        .await
        .assert_forbidden();

    // Open-redirect payloads fall back safely to "/".
    for bad_url in ["https://evil.com", "//evil.com", "/\\evil.com"] {
        assert_eq!(sanitize_intended_url(Some(bad_url)), None);
        app.post("/login")
            .with_session(json!({ INTENDED_URL_KEY: bad_url }))
            .form([("email", "korban@bonds.test"), ("password", "ValidPassword123!")])
            .await
            .assert_redirect_to("/");
    }

    // Condition-1 locked email tampering must fail 403 without creating an account.
    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": "invited-new@bonds.test" }))
        .await
        .assert_created();
    let unreg_token = extract_token(&mail.queued::<WalletInvitationMail>()[1].mailable().invite_url);

    app.post(format!("/invitations/{unreg_token}/register"))
        .json(json!({
            "email": "attacker@evil.com",
            "name": "Penyerang",
            "password": "Str0ngPassword!",
            "password_confirmation": "Str0ngPassword!",
        }))
        .await
        .assert_forbidden();

    let created_attacker: Option<Uuid> = db::query!("SELECT id FROM users WHERE email = 'attacker@evil.com'")
        .scalar()
        .await?;
    assert!(created_attacker.is_none());

    // Invitation token remains valid after the rejected tamper attempt.
    app.get(format!("/invitations/{unreg_token}"))
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("valid", true)
        .assert_json_path("email", "invited-new@bonds.test");

    Ok(())
}

#[laravel::test(app = audit_app)]
async fn vector_4_webhook_spoofing_typosquatting_and_replay(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Dompet Superbank", "5555").await;
    let now = laravel::now().timestamp().as_second();

    let base_body = json!({
        "sender": "Superbank <no-reply@no-reply.superbank.id>",
        "subject": "Transfer dari Budi Santoso udah masuk",
        "headers": { "Authentication-Results": "mx.example; spf=pass; dkim=pass header.i=@no-reply.superbank.id" },
        "body": "Detail Transaksi\nNominal Transfer: Rp 300.000\nPengirim: Budi Santoso\nDikirim ke: ****5555\nID Transaksi: SBK-AUD-001",
    });

    // Missing signature -> 401.
    app.post("/api/webhooks/email/inbound")
        .header("content-type", "application/json")
        .header("x-bonds-timestamp", now.to_string())
        .json(base_body.clone())
        .await
        .assert_status(401);

    // Invalid signature -> 401.
    signed_webhook(&app, &base_body, now, "wrong-secret")
        .await
        .assert_status(401);

    // Modified body after signing -> 401.
    let signed_bytes = serde_json::to_vec(&base_body).unwrap();
    let sig = sign_webhook_payload(TEST_SECRET, now, &signed_bytes);
    let tampered_bytes = serde_json::to_vec(&json!({
        "sender": "Superbank <no-reply@no-reply.superbank.id>",
        "subject": "Transfer dari Budi Santoso udah masuk",
        "headers": { "Authentication-Results": "mx.example; spf=pass; dkim=pass header.i=@no-reply.superbank.id" },
        "body": "Detail Transaksi\nNominal Transfer: Rp 999.000\nPengirim: Budi Santoso\nDikirim ke: ****5555\nID Transaksi: SBK-AUD-001",
    }))
    .unwrap();
    app.post("/api/webhooks/email/inbound")
        .header("content-type", "application/json")
        .header("x-bonds-timestamp", now.to_string())
        .header("x-bonds-signature", sig)
        .body(tampered_bytes)
        .await
        .assert_status(401);

    // Replay timestamp older than 5 minutes -> 401.
    signed_webhook(&app, &base_body, now - 301, TEST_SECRET)
        .await
        .assert_status(401);

    // Display-name spoof, typosquatting, SPF/DKIM failures, and comment spoofing -> rejected_auth.
    let rejected_cases = [
        json!({
            "sender": "\"notifikasi@superbank.id\" <phish@evil.com>",
            "subject": "Dana Masuk",
            "headers": { "Authentication-Results": "mx.example; spf=pass; dkim=pass header.d=superbank.id" },
            "body": "Transfer masuk Rp 100.000\nRekening: ****5555",
        }),
        json!({
            "sender": "notifikasi@superbank-id.com",
            "subject": "Dana Masuk",
            "headers": { "Authentication-Results": "mx.example; spf=pass; dkim=pass header.d=superbank.id" },
            "body": "Transfer masuk Rp 100.000\nRekening: ****5555",
        }),
        json!({
            "sender": "notifikasi@superbank.id",
            "subject": "Dana Masuk",
            "headers": { "Authentication-Results": "mx.example; spf=fail; dkim=pass header.d=superbank.id" },
            "body": "Transfer masuk Rp 100.000\nRekening: ****5555",
        }),
        json!({
            "sender": "notifikasi@superbank.id",
            "subject": "Dana Masuk",
            "headers": { "Authentication-Results": "mx.example; spf=pass; dkim=fail header.d=superbank.id" },
            "body": "Transfer masuk Rp 100.000\nRekening: ****5555",
        }),
        json!({
            "sender": "notifikasi@superbank.id",
            "subject": "Dana Masuk",
            "headers": { "Authentication-Results": "mx.example; spf=fail (comment spf=pass); dkim=pass header.d=superbank.id" },
            "body": "Transfer masuk Rp 100.000\nRekening: ****5555",
        }),
        json!({
            "sender": "notifikasi@superbank.id",
            "subject": "Dana Masuk",
            "spf": "pass",
            "dkim": "pass",
            "dkim_domain": "superbank.id",
            "headers": { "Authentication-Results": "mx.example; spf=fail; dkim=pass header.d=superbank.id" },
            "body": "Transfer masuk Rp 100.000\nRekening: ****5555",
        }),
    ];

    for (idx, payload) in rejected_cases.iter().enumerate() {
        signed_webhook(&app, payload, now + idx as i64, TEST_SECRET)
            .await
            .assert_ok()
            .assert_json_path("status", "rejected_auth");
    }

    // Three identical valid webhook deliveries result in strictly 1 parsed and 2 duplicate.
    let first = signed_webhook(&app, &base_body, now + 10, TEST_SECRET).await;
    first.assert_ok().assert_json_path("status", "parsed");
    signed_webhook(&app, &base_body, now + 11, TEST_SECRET)
        .await
        .assert_ok()
        .assert_json_path("status", "duplicate");
    signed_webhook(&app, &base_body, now + 12, TEST_SECRET)
        .await
        .assert_ok()
        .assert_json_path("status", "duplicate");

    let tx_count: i64 = db::query!("SELECT COUNT(*) FROM transactions WHERE wallet_id = {wallet_id}")
        .scalar()
        .await?
        .unwrap_or(0);
    assert_eq!(tx_count, 1);

    Ok(())
}

#[laravel::test(app = audit_app)]
async fn vector_5_xss_sanitization_email_and_manual(app: Application) -> laravel::Result<()> {
    assert_eq!(strip_html_to_plain_text("Halo <img src=x onerror=alert(1"), "Halo");

    let owner = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Dompet XSS", "6666").await;
    let now = laravel::now().timestamp().as_second();

    let xss_email = json!({
        "sender": "no-reply@no-reply.superbank.id",
        "subject": "Transfer Masuk <script>alert(1)</script>",
        "headers": { "Authentication-Results": "mx.example; spf=pass; dkim=pass header.i=@no-reply.superbank.id" },
        "body": "Detail Transaksi\nNominal Transfer: Rp 150.000\nPengirim: Kopi <script>alert(1)</script><img src=x onerror=alert(1)><a onmouseover=\"alert(1)\">klik</a>\nDikirim ke: ****6666\nID Transaksi: SBK-XSS-1",
    });
    let webhook_res = signed_webhook(&app, &xss_email, now, TEST_SECRET).await;
    webhook_res.assert_ok().assert_json_path("status", "parsed");
    let tx_id: Uuid = webhook_res.json()["transaction_id"].as_str().unwrap().parse().unwrap();

    let email_desc: String = db::query!("SELECT description FROM transactions WHERE id = {tx_id}")
        .scalar()
        .await?
        .expect("saved webhook tx");
    let email_lower = email_desc.to_ascii_lowercase();
    for forbidden in ["<script", "<img", "onerror", "onmouseover", "<", ">"] {
        assert!(!email_lower.contains(forbidden), "leaked '{forbidden}' in {email_desc}");
    }

    // Pure script manual description is rejected as empty after sanitization.
    app.post(format!("/wallets/{wallet_id}/transactions"))
        .acting_as(&owner)
        .json(json!({
            "type": "expense",
            "amount": 10_000_i64,
            "description": "<script>alert(1)</script>",
        }))
        .await
        .assert_unprocessable();

    // Mixed manual description strips HTML/event handlers.
    let manual_res = app
        .post(format!("/wallets/{wallet_id}/transactions"))
        .acting_as(&owner)
        .json(json!({
            "type": "expense",
            "amount": 25_000_i64,
            "description": "Beli kopi <img src=x onerror=alert(1)>",
        }))
        .await;
    manual_res.assert_created();
    let manual_desc = manual_res.json()["description"].as_str().unwrap().to_owned();
    assert!(!manual_desc.to_ascii_lowercase().contains("onerror"));
    assert!(!manual_desc.contains('<'));
    assert!(!manual_desc.contains('>'));

    // Balance adjustment note containing only script falls back to default label.
    let adj_res = app
        .post(format!("/wallets/{wallet_id}/adjust-balance"))
        .acting_as(&owner)
        .json(json!({
            "target_balance": 1_500_000_i64,
            "note": "<script>alert(1)</script>",
        }))
        .await;
    adj_res.assert_ok();
    assert_eq!(adj_res.json()["transaction"]["description"], "Penyesuaian saldo");

    Ok(())
}

#[laravel::test(app = audit_app)]
async fn vector_6_i64_overflow_underflow_and_extreme_values(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Dompet Bounds", "7777").await;

    const { assert!(MAX_MONETARY_AMOUNT > 0 && MIN_MONETARY_AMOUNT < 0) };

    app.post("/wallets")
        .acting_as(&owner)
        .json(json!({ "name": "Too Big", "initial_balance": i64::MAX }))
        .await
        .assert_unprocessable();
    app.post("/wallets")
        .acting_as(&owner)
        .json(json!({ "name": "Too Small", "initial_balance": i64::MIN }))
        .await
        .assert_unprocessable();

    for bad_amount in [i64::MAX, 0_i64, -5_000_i64] {
        app.post(format!("/wallets/{wallet_id}/transactions"))
            .acting_as(&owner)
            .json(json!({
                "type": "income",
                "amount": bad_amount,
                "description": "Uji batas",
            }))
            .await
            .assert_unprocessable();
    }

    for bad_target in [i64::MAX, i64::MIN] {
        app.post(format!("/wallets/{wallet_id}/adjust-balance"))
            .acting_as(&owner)
            .json(json!({ "target_balance": bad_target }))
            .await
            .assert_unprocessable();
    }

    assert!(parse_rupiah_to_i64("Rp 999.999.999.999.999.999.999").is_err());
    assert!(calculate_balance(i64::MAX, 1, 0, 0).is_err());

    Ok(())
}

#[laravel::test(app = audit_app)]
async fn vector_7_no_sensitive_leaks_and_security_headers(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Dompet Rahasia", "8888").await;
    let mail = mail::fake();

    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": "check-leak@bonds.test" }))
        .await
        .assert_created();
    let raw_token = extract_token(&mail.queued::<WalletInvitationMail>()[0].mailable().invite_url);

    let now = laravel::now().timestamp().as_second();
    let email = json!({
        "sender": "no-reply@no-reply.superbank.id",
        "subject": "Transfer dari Budi Santoso udah masuk",
        "headers": {
            "Authentication-Results": "mx.example; spf=pass; dkim=pass header.i=@no-reply.superbank.id",
            "X-Internal-Raw-Secret": "super-secret-header-value",
        },
        "body": "Detail Transaksi\nNominal Transfer: Rp 50.000\nPengirim: Budi Santoso\nDikirim ke: ****8888\nID Transaksi: SBK-LEAK-1",
    });
    signed_webhook(&app, &email, now, TEST_SECRET).await.assert_ok();

    let wallet_json = app
        .get(format!("/wallets/{wallet_id}"))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .json()
        .to_string();
    let members_json = app
        .get(format!("/wallets/{wallet_id}/members"))
        .acting_as(&owner)
        .await
        .json()
        .to_string();
    let invite_json = app
        .get(format!("/invitations/{raw_token}"))
        .json(json!({}))
        .await
        .json()
        .to_string();

    for blob in [&wallet_json, &members_json, &invite_json] {
        for secret in [
            "password_hash",
            "token_hash",
            "raw_headers",
            TEST_SECRET,
            &raw_token,
            "super-secret-header-value",
        ] {
            assert!(!blob.contains(secret), "leaked '{secret}' in JSON response");
        }
    }

    // Verify security headers on web and API routes plus CSRF meta tag in HTML shell.
    let login_page = app.get("/login").await;
    login_page.assert_ok();
    assert_eq!(login_page.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(login_page.header("x-frame-options"), Some("DENY"));
    assert_eq!(
        login_page.header("referrer-policy"),
        Some("strict-origin-when-cross-origin")
    );
    assert!(login_page.text().contains("<meta name=\"csrf-token\""));

    let api_res = app.get("/api/version").await;
    api_res.assert_ok();
    assert_eq!(api_res.header("x-content-type-options"), Some("nosniff"));
    assert_eq!(api_res.header("x-frame-options"), Some("DENY"));
    assert_eq!(
        api_res.header("referrer-policy"),
        Some("strict-origin-when-cross-origin")
    );

    Ok(())
}

#[laravel::test(app = audit_app)]
async fn vector_7_csrf_rejects_cross_site_forged_post(app: Application) -> laravel::Result<()> {
    let user = User::factory().create().await?;

    let forged = app
        .post("/wallets")
        .acting_as(&user)
        .header("sec-fetch-site", "cross-site")
        .header("x-csrf-token", "invalid-forged-token")
        .json(json!({ "name": "CSRF Forged", "initial_balance": 0_i64 }))
        .await;

    forged.assert_forbidden();
    assert_eq!(forged.header("x-csrf-error"), Some("token-mismatch"));

    Ok(())
}

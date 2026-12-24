use app::models::User;
use app::support::webhook_auth::sign_webhook_payload;
use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;

const TEST_SECRET: &str = "test-superbank-webhook-secret-0123456789";
const LOGIN_ACTIVITY_HTML: &str = include_str!("fixtures/superbank/login_activity.html");
const NEW_DEVICE_LOGIN_HTML: &str = include_str!("fixtures/superbank/new_device_login.html");
const QRIS_PAYMENT_HTML: &str = include_str!("fixtures/superbank/qris_payment.html");
const INCOMING_TRANSFER_HTML: &str = include_str!("fixtures/superbank/incoming_transfer.html");

fn test_app() -> Application {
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

#[laravel::test(app = test_app)]
async fn webhook_rejects_invalid_signature_and_expired_timestamp(app: Application) -> laravel::Result<()> {
    let now = laravel::now().timestamp().as_second();
    let payload = json!({
        "sender": "notifikasi@superbank.id",
        "subject": "Dana Masuk",
        "headers": {},
        "body": "ok",
    });

    signed_webhook(&app, &payload, now, "wrong-secret")
        .await
        .assert_status(401);

    signed_webhook(&app, &payload, now - 600, TEST_SECRET)
        .await
        .assert_status(401);

    Ok(())
}

#[laravel::test(app = test_app)]
async fn webhook_validates_three_layers_and_is_idempotent(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Tabungan Superbank", "4821").await;
    let now = laravel::now().timestamp().as_second();

    // Layer 1 failure: failed SPF/DKIM is archived as rejected_auth with no transaction.
    let bad_auth = json!({
        "sender": "no-reply@no-reply.superbank.id",
        "subject": "Transfer dari Budi Santoso udah masuk",
        "headers": { "Authentication-Results": "mx.example; spf=fail; dkim=fail" },
        "body": "Detail Transaksi\nNominal Transfer: Rp 500.000\nDikirim ke: ****4821\nNo. Referensi: SBK-BAD",
    });
    let res_bad_auth = signed_webhook(&app, &bad_auth, now, TEST_SECRET).await;
    res_bad_auth.assert_ok().assert_json_path("status", "rejected_auth");
    let bad_log_id: Uuid = res_bad_auth.json()["log_id"].as_str().unwrap().parse().unwrap();
    let bad_status: String = db::query!("SELECT parse_status FROM raw_email_logs WHERE id = {bad_log_id}")
        .scalar()
        .await?
        .expect("raw log row");
    assert_eq!(bad_status, "rejected_auth");

    // Layer 2 filter: OTP email is ignored_non_transaction.
    let otp = json!({
        "sender": "no-reply@no-reply.superbank.id",
        "subject": "Kode Verifikasi OTP",
        "headers": { "Authentication-Results": "mx.example; spf=pass; dkim=pass header.i=@no-reply.superbank.id" },
        "body": "Kode OTP Anda adalah 123456.",
    });
    signed_webhook(&app, &otp, now, TEST_SECRET)
        .await
        .assert_ok()
        .assert_json_path("status", "ignored_non_transaction");

    // Layer 3 mismatch: unknown account_identifier logs unmatched_wallet.
    let unmatched = json!({
        "sender": "no-reply@no-reply.superbank.id",
        "subject": "Transfer dari Budi Santoso udah masuk",
        "headers": { "Authentication-Results": "mx.example; spf=pass; dkim=pass header.i=@no-reply.superbank.id" },
        "body": "Detail Transaksi\nNominal Transfer: Rp 100.000\nPengirim: Budi Santoso\nDikirim ke: ****9999\nNo. Referensi: SBK-MISS",
    });
    signed_webhook(&app, &unmatched, now, TEST_SECRET)
        .await
        .assert_ok()
        .assert_json_path("status", "unmatched_wallet");

    // Valid email records webhook transaction with recorded_by = NULL and updates balance.
    let valid_email = json!({
        "sender": "Superbank <no-reply@no-reply.superbank.id>",
        "subject": "Transfer dari Budi Santoso udah masuk",
        "headers": { "Authentication-Results": "mx.example; spf=pass; dkim=pass header.i=@no-reply.superbank.id; dmarc=pass header.from=no-reply.superbank.id" },
        "body": "Detail Transaksi\nNominal Transfer: Rp 1.250.000,00\nPengirim: Budi Santoso\nDikirim ke: ****4821\nTanggal & Waktu: 24 Des 2026, 14:30 WIB\nID Transaksi: SBK-VALID-001",
    });
    let res_ok = signed_webhook(&app, &valid_email, now, TEST_SECRET).await;
    res_ok
        .assert_ok()
        .assert_json_path("status", "parsed")
        .assert_json_path("wallet_id", wallet_id.to_string());

    let tx_id: Uuid = res_ok.json()["transaction_id"].as_str().unwrap().parse().unwrap();
    let recorded_by: Option<Uuid> = db::query!("SELECT recorded_by FROM transactions WHERE id = {tx_id}")
        .scalar()
        .await?
        .flatten();
    assert!(recorded_by.is_none());

    // Duplicate replay with a fresh timestamp is idempotent (200 duplicate, no extra row).
    signed_webhook(&app, &valid_email, now + 10, TEST_SECRET)
        .await
        .assert_ok()
        .assert_json_path("status", "duplicate");

    let tx_count: i64 = db::query!("SELECT COUNT(*) FROM transactions WHERE wallet_id = {wallet_id}")
        .scalar()
        .await?
        .unwrap_or(0);
    assert_eq!(tx_count, 1);

    let ledger = app
        .get(format!("/wallets/{wallet_id}/transactions?range=MAX&type=all"))
        .acting_as(&owner)
        .await;
    ledger.assert_ok();
    assert_eq!(ledger.json()["summary"]["current_balance"], 2_250_000_i64);

    Ok(())
}

#[laravel::test(app = test_app)]
async fn webhook_processes_censored_production_superbank_fixtures(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Tabungan Utama", "  tabungan utama  ").await;
    let now = laravel::now().timestamp().as_second();

    let prod_auth_header = "mx.google.com; dkim=pass header.i=@no-reply.superbank.id header.s=ses; dkim=pass header.i=@amazonses.com header.s=ses2; spf=pass (google.com: domain of 01000@ap-southeast-3.amazonses.com designates 198.51.100.1 as permitted sender) smtp.mailfrom=01000@ap-southeast-3.amazonses.com; dmarc=pass (p=REJECT sp=REJECT dis=NONE) header.from=no-reply.superbank.id";

    // Login alerts must be ignored even though they contain the word "masuk".
    for (offset, subject, html) in [
        (0, "Aktivitas masuk ke akun Superbank", LOGIN_ACTIVITY_HTML),
        (1, "Berhasil masuk di perangkat baru", NEW_DEVICE_LOGIN_HTML),
    ] {
        let payload = json!({
            "sender": "Superbank <no-reply@no-reply.superbank.id>",
            "subject": subject,
            "headers": {
                "Authentication-Results": prod_auth_header,
                "Date": "Sat, 19 Dec 2026 03:40:00 +0000",
            },
            "body": "",
            "html_body": html,
        });
        signed_webhook(&app, &payload, now + offset, TEST_SECRET)
            .await
            .assert_ok()
            .assert_json_path("status", "ignored_non_transaction");
    }

    // QRIS expense fixture with empty plain text body and base64-decoded html_body.
    let qris_payload = json!({
        "sender": "Superbank <no-reply@no-reply.superbank.id>",
        "subject": "Pembayaran QRIS berhasil",
        "headers": {
            "Authentication-Results": prod_auth_header,
            "Date": "Sat, 19 Dec 2026 03:47:10 +0000",
        },
        "body": "",
        "html_body": QRIS_PAYMENT_HTML,
    });
    let qris_res = signed_webhook(&app, &qris_payload, now + 2, TEST_SECRET).await;
    qris_res
        .assert_ok()
        .assert_json_path("status", "parsed")
        .assert_json_path("wallet_id", wallet_id.to_string());
    let qris_tx_id: Uuid = qris_res.json()["transaction_id"].as_str().unwrap().parse().unwrap();

    // Reverse DKIM order (@amazonses.com listed first) must also pass.
    let reversed_auth = "mx.google.com; dkim=pass header.i=@amazonses.com; dkim=pass header.i=@no-reply.superbank.id; spf=pass smtp.mailfrom=01000@ap-southeast-3.amazonses.com; dmarc=pass header.from=no-reply.superbank.id";
    let income_payload = json!({
        "sender": "Superbank <no-reply@no-reply.superbank.id>",
        "subject": "Transfer dari Budi Santoso udah masuk",
        "headers": {
            "Authentication-Results": reversed_auth,
            "Date": "Thu, 17 Dec 2026 11:35:20 +0000",
        },
        "body": "",
        "html_body": INCOMING_TRANSFER_HTML,
    });
    let income_res = signed_webhook(&app, &income_payload, now + 3, TEST_SECRET).await;
    income_res
        .assert_ok()
        .assert_json_path("status", "parsed")
        .assert_json_path("wallet_id", wallet_id.to_string());
    let income_tx_id: Uuid = income_res.json()["transaction_id"].as_str().unwrap().parse().unwrap();

    #[derive(Debug, db::FromRow)]
    struct TxSnapshot {
        #[db(rename = "type")]
        tx_type: String,
        amount: i64,
        description: String,
        external_ref: String,
        transacted_at: laravel::time::Timestamp,
    }

    let qris_row = db::query!(
        "SELECT type, amount, description, external_ref, transacted_at FROM transactions WHERE id = {qris_tx_id}"
    )
    .select_one_as::<TxSnapshot>()
    .await?
    .expect("qris tx");
    assert_eq!(qris_row.tx_type, "expense");
    assert_eq!(qris_row.amount, 78_000);
    assert_eq!(qris_row.description, "QRIS - WARUNG KOPI NUSANTARA");
    assert_eq!(qris_row.external_ref, "superbank:261219TEST0001");
    assert_eq!(qris_row.transacted_at.to_string(), "2026-12-19T03:47:00Z");

    let income_row = db::query!(
        "SELECT type, amount, description, external_ref, transacted_at FROM transactions WHERE id = {income_tx_id}"
    )
    .select_one_as::<TxSnapshot>()
    .await?
    .expect("income tx");
    assert_eq!(income_row.tx_type, "income");
    assert_eq!(income_row.amount, 50_000);
    assert_eq!(income_row.description, "Transfer masuk dari Budi Santoso");
    assert_eq!(income_row.external_ref, "superbank:261217TEST0002");
    assert_eq!(income_row.transacted_at.to_string(), "2026-12-17T11:35:00Z");

    // Duplicate replay returns duplicate without adding rows.
    signed_webhook(&app, &qris_payload, now + 4, TEST_SECRET)
        .await
        .assert_ok()
        .assert_json_path("status", "duplicate");

    // DMARC failure and forged payload.dkim_domain against untrusted header.i must be rejected.
    let dmarc_fail = json!({
        "sender": "no-reply@no-reply.superbank.id",
        "subject": "Pembayaran QRIS berhasil",
        "headers": {
            "Authentication-Results": "mx.google.com; spf=pass smtp.mailfrom=01000@ap-southeast-3.amazonses.com; dkim=pass header.i=@no-reply.superbank.id; dmarc=fail header.from=no-reply.superbank.id",
        },
        "body": "",
        "html_body": QRIS_PAYMENT_HTML,
    });
    signed_webhook(&app, &dmarc_fail, now + 5, TEST_SECRET)
        .await
        .assert_ok()
        .assert_json_path("status", "rejected_auth");

    let forged_dkim = json!({
        "sender": "no-reply@no-reply.superbank.id",
        "subject": "Pembayaran QRIS berhasil",
        "dkim_domain": "no-reply.superbank.id",
        "headers": {
            "Authentication-Results": "mx.google.com; spf=pass smtp.mailfrom=01000@ap-southeast-3.amazonses.com; dkim=pass header.i=@evil.example; dmarc=pass header.from=no-reply.superbank.id",
        },
        "body": "",
        "html_body": QRIS_PAYMENT_HTML,
    });
    signed_webhook(&app, &forged_dkim, now + 6, TEST_SECRET)
        .await
        .assert_ok()
        .assert_json_path("status", "rejected_auth");

    let ledger = app
        .get(format!("/wallets/{wallet_id}/transactions?range=MAX&type=all"))
        .acting_as(&owner)
        .await;
    ledger.assert_ok();
    // 1,000,000 - 78,000 + 50,000 = 972,000
    assert_eq!(ledger.json()["summary"]["current_balance"], 972_000_i64);

    Ok(())
}

#[laravel::test(app = test_app)]
async fn csv_and_pdf_imports_deduplicate_and_enforce_wallet_isolation(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Tabungan Impor", "7777").await;

    let csv_bytes = b"tanggal,deskripsi,tipe,nominal\n\
2026-12-20 09:00,Gaji Bulanan,income,\"Rp 5.000.000,00\"\n\
2026-12-21 12:30,Makan Siang QRIS,expense,Rp 75.000\n";

    // Outsider cannot import into another user's wallet.
    app.post(format!("/wallets/{wallet_id}/transactions/import"))
        .acting_as(&outsider)
        .header("accept", "application/json")
        .attach("file", Attachment::from_data(csv_bytes.to_vec(), "mutasi.csv"))
        .form([("mode", "preview")])
        .await
        .assert_not_found();

    // Preview does not write rows to DB.
    let preview = app
        .post(format!("/wallets/{wallet_id}/transactions/import"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .attach("file", Attachment::from_data(csv_bytes.to_vec(), "mutasi.csv"))
        .form([("mode", "preview")])
        .await;
    preview
        .assert_ok()
        .assert_json_path("mode", "preview")
        .assert_json_path("imported_count", 0);
    assert_eq!(preview.json()["rows"].as_array().unwrap().len(), 2);

    // Commit inserts 2 rows.
    let commit = app
        .post(format!("/wallets/{wallet_id}/transactions/import"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .attach("file", Attachment::from_data(csv_bytes.to_vec(), "mutasi.csv"))
        .form([("mode", "commit")])
        .await;
    commit
        .assert_ok()
        .assert_json_path("imported_count", 2)
        .assert_json_path("duplicate_count", 0);

    // Re-uploading the same CSV detects 2 duplicates and inserts 0.
    let recommit = app
        .post(format!("/wallets/{wallet_id}/transactions/import"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .attach("file", Attachment::from_data(csv_bytes.to_vec(), "mutasi.csv"))
        .form([("mode", "commit")])
        .await;
    recommit
        .assert_ok()
        .assert_json_path("imported_count", 0)
        .assert_json_path("duplicate_count", 2);

    // Superbank-structured PDF statement import matching wallet account_identifier "7777".
    let pdf_bytes = b"%PDF-1.4\n1 0 obj << /Length 260 >> stream\nBT\n\
(PT Super Bank Indonesia Tbk) Tj\n\
(Periode 1 - 31 Des 2026) Tj\n\
(Tabungan Utama - 000012347777) Tj\n\
(Tanggal Deskripsi Uang Keluar Uang Masuk Saldo) Tj\n\
(1 Des 2026 Saldo awal Rp1.000.000,00) Tj\n\
(22 Des 09:00 AM Transfer Masuk Bonus +Rp250.000,00 Rp1.250.000,00) Tj\n\
ET\nendstream\n%%EOF";
    let pdf_commit = app
        .post(format!("/wallets/{wallet_id}/transactions/import"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .attach("file", Attachment::from_data(pdf_bytes.to_vec(), "statement.pdf"))
        .form([("mode", "commit")])
        .await;
    pdf_commit.assert_ok().assert_json_path("imported_count", 1);

    let ledger = app
        .get(format!("/wallets/{wallet_id}/transactions?range=MAX&type=all"))
        .acting_as(&owner)
        .await;
    ledger.assert_ok();
    // 1,000,000 + 5,000,000 - 75,000 + 250,000 = 6,175,000
    assert_eq!(ledger.json()["summary"]["current_balance"], 6_175_000_i64);

    Ok(())
}

use app::models::User;
use app::support::webhook_auth::sign_webhook_payload;
use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::testing::TestRequest;
use laravel::testing::prelude::*;

const TEST_SECRET: &str = "test-superbank-webhook-secret-0123456789";

fn test_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("SUPERBANK_WEBHOOK_SECRET", TEST_SECRET),
            ("SUPERBANK_ALLOWED_DOMAINS", "superbank.id,mail.superbank.id"),
            ("SUPERBANK_DKIM_DOMAINS", "superbank.id"),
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
        "sender": "notifikasi@superbank.id",
        "subject": "Dana Masuk",
        "headers": { "Authentication-Results": "mx.example; spf=fail; dkim=fail" },
        "body": "Transfer masuk Rp 500.000 Rekening: ****4821 No. Referensi: SBK-BAD",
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
        "sender": "notifikasi@superbank.id",
        "subject": "Kode Verifikasi OTP",
        "headers": { "Authentication-Results": "mx.example; spf=pass; dkim=pass header.d=superbank.id" },
        "body": "Kode OTP Anda adalah 123456.",
    });
    signed_webhook(&app, &otp, now, TEST_SECRET)
        .await
        .assert_ok()
        .assert_json_path("status", "ignored_non_transaction");

    // Layer 3 mismatch: unknown account_identifier logs unmatched_wallet.
    let unmatched = json!({
        "sender": "notifikasi@superbank.id",
        "subject": "Dana Masuk",
        "headers": { "Authentication-Results": "mx.example; spf=pass; dkim=pass header.d=superbank.id" },
        "body": "Transfer masuk Rp 100.000\nRekening: ****9999\nNo. Referensi: SBK-MISS",
    });
    signed_webhook(&app, &unmatched, now, TEST_SECRET)
        .await
        .assert_ok()
        .assert_json_path("status", "unmatched_wallet");

    // Valid email records webhook transaction with recorded_by = NULL and updates balance.
    let valid_email = json!({
        "sender": "Superbank <notifikasi@superbank.id>",
        "subject": "Dana Masuk ke Rekening Anda",
        "headers": { "Authentication-Results": "mx.example; spf=pass; dkim=pass header.d=superbank.id" },
        "body": "Transfer masuk berhasil.\nNominal: Rp 1.250.000,00\nPengirim: Bima Saputra\nRekening Tujuan: ****4821\nTanggal: 24 Des 2026, 14:30 WIB\nNo. Referensi: SBK-VALID-001",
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

    // Simple text-based PDF statement import.
    let pdf_bytes = b"%PDF-1.4\n1 0 obj << /Length 120 >> stream\nBT\n(2026-12-22 Transfer Masuk Bonus Rp 250.000) Tj\nET\nendstream\n%%EOF";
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

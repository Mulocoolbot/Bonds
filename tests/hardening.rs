use app::mail::WalletInvitationMail;
use app::models::User;
use laravel::mail;
use laravel::str::Uuid;
use laravel::testing::TestResponse;
use laravel::testing::prelude::*;

fn app_with_rate_limit_disabled() -> Application {
    app::testing::configure()
        .with_env("RATE_LIMIT_ENABLED", "false")
        .create()
}

fn app_with_unreachable_db() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "testing"),
            ("APP_DEBUG", "false"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("DATABASE_URL", "postgres://postgres@127.0.0.1:1/bonds"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "database"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .create()
}

fn app_with_https_url() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "https://bonds.example.com")
        .create()
}

fn app_with_http_url() -> Application {
    app::testing::configure()
        .with_env("APP_URL", "http://localhost:8000")
        .create()
}

fn app_in_production_for_healthcheck() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("APP_ENV", "production"),
            ("APP_URL", "https://bonds.onrender.com"),
            ("APP_DEBUG", "false"),
            ("BCRYPT_ROUNDS", "4"),
            ("BROADCAST_CONNECTION", "discard"),
            ("CACHE_STORE", "memory"),
            ("FEATURE_STORE", "memory"),
            ("INERTIA_SSR", "false"),
            ("MAIL_MAILER", "log"),
            ("OTEL_SDK_DISABLED", "true"),
            ("QUEUE_CONNECTION", "sync"),
            ("SESSION_DRIVER", "memory"),
            ("SMS_SENDER", "log"),
            ("WORKFLOW_STORE", "memory"),
        ])
        .create()
}

fn set_cookie_headers(response: &TestResponse) -> Vec<String> {
    response
        .headers()
        .get_all("set-cookie")
        .iter()
        .filter_map(|v| v.to_str().ok().map(str::to_owned))
        .collect()
}

fn has_secure_cookie_flag(set_cookie_values: &[String]) -> bool {
    set_cookie_values
        .iter()
        .any(|header| header.split(';').any(|part| part.trim().eq_ignore_ascii_case("secure")))
}

#[laravel::test]
async fn health_returns_200_with_security_headers_when_db_is_reachable(app: Application) {
    let response = app.get("/health").await;

    response
        .assert_ok()
        .assert_exact_json(json!({ "status": "ok", "db": "ok" }))
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("x-frame-options", "DENY")
        .assert_header("referrer-policy", "strict-origin-when-cross-origin");
}

#[laravel::test(app = app_with_unreachable_db)]
async fn health_returns_503_without_leaking_errors_when_db_is_down(app: Application) {
    let response = app.get("/health").await;

    response
        .assert_status(503)
        .assert_exact_json(json!({ "status": "degraded", "db": "error" }))
        .assert_header("x-content-type-options", "nosniff")
        .assert_header("x-frame-options", "DENY");
}

#[laravel::test]
async fn login_and_register_enforce_ip_rate_limits(app: Application) {
    for i in 0..15 {
        let email = format!("user-{i}@bonds.test");
        let res = app
            .post("/login")
            .header("accept", "application/json")
            .json(json!({ "email": email, "password": "wrong-password" }))
            .await;
        assert_ne!(res.status().as_u16(), 429, "login request {i} throttled too early");
    }

    app.post("/login")
        .header("accept", "application/json")
        .json(json!({ "email": "overflow@bonds.test", "password": "wrong-password" }))
        .await
        .assert_too_many_requests()
        .assert_header_present("retry-after");

    // Different IP gets its own independent bucket.
    let other_ip = app
        .post("/login")
        .with_ip([203, 0, 113, 9])
        .header("accept", "application/json")
        .json(json!({ "email": "other@bonds.test", "password": "wrong-password" }))
        .await;
    assert_ne!(other_ip.status().as_u16(), 429);

    for i in 0..10 {
        let res = app
            .post("/register")
            .header("accept", "application/json")
            .json(json!({ "email": format!("bad-{i}") }))
            .await;
        assert_ne!(res.status().as_u16(), 429, "register request {i} throttled too early");
    }

    app.post("/register")
        .header("accept", "application/json")
        .json(json!({ "email": "bad-overflow" }))
        .await
        .assert_too_many_requests()
        .assert_header_present("retry-after");
}

#[laravel::test]
async fn invitation_and_webhook_endpoints_enforce_ip_rate_limits(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let mail = mail::fake();

    let created = app
        .post("/wallets")
        .acting_as(&owner)
        .json(json!({ "name": "Dompet Limit", "initial_balance": 0_i64 }))
        .await;
    created.assert_created();
    let wallet_id: Uuid = created.json()["id"].as_str().unwrap().parse().unwrap();

    let mut first_inv_id: Option<Uuid> = None;
    for i in 0..14 {
        let res = app
            .post(format!("/wallets/{wallet_id}/invitations"))
            .acting_as(&owner)
            .json(json!({ "email": format!("inv-{i}@bonds.test") }))
            .await;
        res.assert_created();
        if first_inv_id.is_none() {
            first_inv_id = Some(res.json()["id"].as_str().unwrap().parse().unwrap());
        }
    }

    let inv_id = first_inv_id.expect("created invitation id");
    app.post(format!("/wallets/{wallet_id}/invitations/{inv_id}/resend"))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_ok();

    app.post(format!("/wallets/{wallet_id}/invitations/{inv_id}/resend"))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_too_many_requests()
        .assert_header_present("retry-after");

    assert_eq!(mail.queued::<WalletInvitationMail>().len(), 15);

    for i in 0..60 {
        let res = app
            .post("/api/webhooks/email/inbound")
            .json(json!({ "sender": "test@example.com" }))
            .await;
        assert_ne!(res.status().as_u16(), 429, "webhook request {i} throttled too early");
    }

    app.post("/api/webhooks/email/inbound")
        .json(json!({ "sender": "test@example.com" }))
        .await
        .assert_too_many_requests()
        .assert_header_present("retry-after");

    Ok(())
}

#[laravel::test(app = app_with_rate_limit_disabled)]
async fn rate_limit_can_be_disabled_via_env(app: Application) {
    for i in 0..18 {
        let res = app
            .post("/login")
            .header("accept", "application/json")
            .json(json!({ "email": format!("e2e-{i}@bonds.test"), "password": "wrong-password" }))
            .await;
        assert_ne!(res.status().as_u16(), 429);
    }
}

#[laravel::test(app = app_with_https_url)]
async fn session_cookie_sets_secure_flag_when_app_url_is_https(app: Application) {
    let response = app.get("/login").await;
    response.assert_ok();

    let cookies = set_cookie_headers(&response);
    assert!(!cookies.is_empty(), "expected set-cookie header on /login");
    assert!(
        has_secure_cookie_flag(&cookies),
        "expected Secure flag on HTTPS APP_URL cookies: {cookies:?}"
    );
}

#[laravel::test(app = app_with_http_url)]
async fn session_cookie_omits_secure_flag_on_http_non_production(app: Application) {
    let response = app.get("/login").await;
    response.assert_ok();

    let cookies = set_cookie_headers(&response);
    assert!(!cookies.is_empty(), "expected set-cookie header on /login");
    assert!(
        !has_secure_cookie_flag(&cookies),
        "did not expect Secure flag on HTTP local cookies: {cookies:?}"
    );
}

#[laravel::test(app = app_in_production_for_healthcheck)]
async fn health_succeeds_for_loopback_host_in_production_while_rejecting_untrusted_hosts(app: Application) {
    app.get("/health")
        .header("host", "127.0.0.1:10000")
        .await
        .assert_ok()
        .assert_exact_json(json!({ "status": "ok", "db": "ok" }));

    app.get("/health")
        .header("host", "evil.example.com")
        .await
        .assert_status(400);
}

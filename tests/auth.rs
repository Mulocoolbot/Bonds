use app::models::User;
use app::support::redirect::{INTENDED_URL_KEY, sanitize_intended_url};
use laravel::db;
use laravel::model::create;
use laravel::testing::prelude::*;

#[laravel::test]
async fn registration_normalizes_email_and_authenticates_user(app: Application) -> laravel::Result<()> {
    let response = app
        .post("/register")
        .form([
            ("name", "Nadia Kusuma"),
            ("email", "  Nadia.Kusuma@Example.COM  "),
            ("password", "Str0ngP@ssword!"),
            ("password_confirmation", "Str0ngP@ssword!"),
        ])
        .await;

    response.assert_redirect_to("/");

    let user = User::query()
        .filter(User::email.eq("nadia.kusuma@example.com"))
        .first_or_fail()
        .await?;

    assert_eq!(user.name, "Nadia Kusuma");
    response.assert_authenticated_as(&user);

    let stored_hash: String = db::query!("SELECT password_hash FROM users WHERE id = {user.id}")
        .scalar()
        .await?
        .expect("password_hash stored");
    assert_ne!(stored_hash, "Str0ngP@ssword!");

    Ok(())
}

#[laravel::test]
async fn login_accepts_mixed_case_email_and_rejects_wrong_password(app: Application) -> laravel::Result<()> {
    let user = create!(User {
        name: "Raka Pratama",
        email: "raka@bonds.test",
        password: "ValidPassword123!",
    })
    .await?;

    app.post("/login")
        .json(json!({
            "email": "raka@bonds.test",
            "password": "WrongPassword!",
        }))
        .await
        .assert_unprocessable();

    let login = app
        .post("/login")
        .form([("email", "  RAKA@Bonds.Test "), ("password", "ValidPassword123!")])
        .await;

    login.assert_redirect_to("/");
    login.assert_authenticated_as(&user);

    let logout = app.post("/logout").acting_as(&user).await;
    logout.assert_redirect_to("/login");

    Ok(())
}

#[laravel::test]
async fn login_redirects_to_safe_intended_url_and_blocks_open_redirects(app: Application) -> laravel::Result<()> {
    assert_eq!(
        sanitize_intended_url(Some(" /invitations/abc123?ref=mail ")).as_deref(),
        Some("/invitations/abc123?ref=mail")
    );
    assert_eq!(sanitize_intended_url(Some("https://evil.example/phish")), None);
    assert_eq!(sanitize_intended_url(Some("//evil.example/phish")), None);
    assert_eq!(sanitize_intended_url(Some("/\\evil.example")), None);
    assert_eq!(sanitize_intended_url(Some("/ok\r\nSet-Cookie: bad=1")), None);

    create!(User {
        name: "Bima Saputra",
        email: "bima@bonds.test",
        password: "ValidPassword123!",
    })
    .await?;

    app.post("/login")
        .with_session(json!({ INTENDED_URL_KEY: "/invitations/tok-999" }))
        .form([("email", "bima@bonds.test"), ("password", "ValidPassword123!")])
        .await
        .assert_redirect_to("/invitations/tok-999");

    app.post("/login")
        .with_session(json!({ INTENDED_URL_KEY: "https://evil.example/steal" }))
        .form([("email", "bima@bonds.test"), ("password", "ValidPassword123!")])
        .await
        .assert_redirect_to("/");

    app.post("/register")
        .with_session(json!({ INTENDED_URL_KEY: "/invitations/reg-456" }))
        .form([
            ("name", "Dina Sari"),
            ("email", "dina@bonds.test"),
            ("password", "Str0ngP@ssword!"),
            ("password_confirmation", "Str0ngP@ssword!"),
        ])
        .await
        .assert_redirect_to("/invitations/reg-456");

    Ok(())
}

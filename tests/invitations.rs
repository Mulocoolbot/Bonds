use app::mail::WalletInvitationMail;
use app::models::User;
use app::support::redirect::INTENDED_URL_KEY;
use app::support::tokens::hash_invitation_token;
use laravel::db;
use laravel::mail;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

async fn create_wallet(app: &Application, owner: &User, name: &str) -> Uuid {
    let created = app
        .post("/wallets")
        .acting_as(owner)
        .json(json!({ "name": name, "initial_balance": 1_000_000_i64 }))
        .await;
    created.assert_created();
    created.json()["id"]
        .as_str()
        .expect("wallet id")
        .parse()
        .expect("valid uuid")
}

fn extract_token_from_url(invite_url: &str) -> String {
    invite_url.rsplit('/').next().expect("token in invite url").to_owned()
}

#[laravel::test]
async fn invite_stores_only_sha256_hash_queues_email_and_rejects_duplicates(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Tabungan Pernikahan").await;
    let mail = mail::fake();

    let created = app
        .post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": "  Partner@Example.COM " }))
        .await;
    created.assert_created();
    let inv_json = created.json();
    assert_eq!(inv_json["email"], "partner@example.com");
    assert!(inv_json.get("token_hash").is_none());

    let queued = mail.queued::<WalletInvitationMail>();
    assert_eq!(queued.len(), 1);
    let email = &queued[0];
    assert!(email.has_to("partner@example.com"));
    let invite_url = &email.mailable().invite_url;
    let raw_token = extract_token_from_url(invite_url);
    assert!(raw_token.len() >= 40);
    assert!(email.html().is_some_and(|html| html.contains(&raw_token)));
    assert!(email.text().is_some_and(|text| text.contains("Tabungan Pernikahan")));

    let inv_id: Uuid = inv_json["id"].as_str().unwrap().parse().unwrap();
    let stored_hash: String = db::query!("SELECT token_hash FROM wallet_invitations WHERE id = {inv_id}")
        .scalar()
        .await?
        .expect("token_hash row");
    assert_eq!(stored_hash.len(), 64);
    assert_ne!(stored_hash, raw_token);
    assert_eq!(stored_hash, hash_invitation_token(&raw_token));

    // Active duplicate invitation is rejected with validation error.
    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": "partner@example.com" }))
        .await
        .assert_unprocessable();

    // Inviting an existing active member (owner) is rejected.
    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": owner.email }))
        .await
        .assert_unprocessable();

    Ok(())
}

#[laravel::test]
async fn unregistered_invitee_can_register_and_claim_in_one_flow(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Kas Komunitas").await;
    let mail = mail::fake();

    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": "newbie@bonds.test" }))
        .await
        .assert_created();
    let raw_token = extract_token_from_url(&mail.queued::<WalletInvitationMail>()[0].mailable().invite_url);

    let confirm = app.get(format!("/invitations/{raw_token}")).json(json!({})).await;
    confirm.assert_ok();
    assert_eq!(confirm.json()["account_state"], "register_required");
    assert_eq!(confirm.json()["email"], "newbie@bonds.test");
    assert_eq!(confirm.json()["valid"], true);

    let registered = app
        .post(format!("/invitations/{raw_token}/register"))
        .json(json!({
            "name": "Siti Aisyah",
            "password": "Str0ngPassword!",
            "password_confirmation": "Str0ngPassword!",
        }))
        .await;
    registered.assert_created();
    let user_id: Uuid = registered.json()["user_id"].as_str().unwrap().parse().unwrap();

    let new_user = User::find_or_fail(user_id).await?;
    assert_eq!(new_user.email, "newbie@bonds.test");
    registered.assert_authenticated_as(&new_user);

    let role: String =
        db::query!("SELECT role FROM wallet_members WHERE wallet_id = {wallet_id} AND user_id = {new_user.id}")
            .scalar()
            .await?
            .expect("contributor membership");
    assert_eq!(role, "contributor");

    app.get(format!("/wallets/{wallet_id}"))
        .acting_as(&new_user)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("role", "contributor");

    // Reusing the claimed token fails cleanly.
    let reused = app.get(format!("/invitations/{raw_token}")).json(json!({})).await;
    reused.assert_ok();
    assert_eq!(reused.json()["valid"], false);
    assert!(reused.json()["wallet_name"].is_null());

    Ok(())
}

#[laravel::test]
async fn registered_guest_stores_intended_url_and_mismatched_user_gets_403(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let invitee = User::factory().create().await?;
    let stranger = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Tabungan Rumah").await;
    let mail = mail::fake();

    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": invitee.email }))
        .await
        .assert_created();
    let raw_token = extract_token_from_url(&mail.queued::<WalletInvitationMail>()[0].mailable().invite_url);

    // Condition 2: registered visitor, logged out.
    let guest_view = app.get(format!("/invitations/{raw_token}")).json(json!({})).await;
    guest_view.assert_ok();
    assert_eq!(guest_view.json()["account_state"], "login_required");
    guest_view.assert_session_has(INTENDED_URL_KEY, format!("/invitations/{raw_token}"));

    // Condition 3 (mismatch): logged-in user with different email cannot accept or decline.
    let mismatch_view = app
        .get(format!("/invitations/{raw_token}"))
        .acting_as(&stranger)
        .json(json!({}))
        .await;
    mismatch_view.assert_ok();
    assert_eq!(mismatch_view.json()["account_state"], "email_mismatch");
    assert_eq!(mismatch_view.json()["can_accept"], false);

    app.post(format!("/invitations/{raw_token}/accept"))
        .acting_as(&stranger)
        .json(json!({}))
        .await
        .assert_forbidden();

    app.post(format!("/invitations/{raw_token}/decline"))
        .acting_as(&stranger)
        .json(json!({}))
        .await
        .assert_forbidden();

    // Condition 3 (match): invitee accepts cleanly.
    let ready_view = app
        .get(format!("/invitations/{raw_token}"))
        .acting_as(&invitee)
        .json(json!({}))
        .await;
    ready_view.assert_ok();
    assert_eq!(ready_view.json()["account_state"], "ready_to_accept");
    assert_eq!(ready_view.json()["can_accept"], true);

    app.post(format!("/invitations/{raw_token}/accept"))
        .acting_as(&invitee)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("role", "contributor");

    Ok(())
}

#[laravel::test]
async fn decline_and_expiry_invalidate_invitation_tokens(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let decliner = User::factory().create().await?;
    let late_user = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Dana Proyek").await;
    let mail = mail::fake();

    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": decliner.email }))
        .await
        .assert_created();
    let decline_token = extract_token_from_url(&mail.queued::<WalletInvitationMail>()[0].mailable().invite_url);

    app.post(format!("/invitations/{decline_token}/decline"))
        .acting_as(&decliner)
        .json(json!({}))
        .await
        .assert_no_content();

    app.post(format!("/invitations/{decline_token}/accept"))
        .acting_as(&decliner)
        .json(json!({}))
        .await
        .assert_status(410);

    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": late_user.email }))
        .await
        .assert_created();
    let expire_token = extract_token_from_url(&mail.queued::<WalletInvitationMail>()[1].mailable().invite_url);

    app.travel(49.hours());

    let expired_view = app
        .get(format!("/invitations/{expire_token}"))
        .acting_as(&late_user)
        .json(json!({}))
        .await;
    expired_view.assert_ok();
    assert_eq!(expired_view.json()["valid"], false);
    assert!(expired_view.json()["wallet_name"].is_null());

    app.post(format!("/invitations/{expire_token}/accept"))
        .acting_as(&late_user)
        .json(json!({}))
        .await
        .assert_status(410);

    Ok(())
}

#[laravel::test]
async fn concurrent_claims_allow_only_one_success(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let invitee = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Tabungan Bersama").await;
    let mail = mail::fake();

    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": invitee.email }))
        .await
        .assert_created();
    let raw_token = extract_token_from_url(&mail.queued::<WalletInvitationMail>()[0].mailable().invite_url);

    let req1 = app
        .post(format!("/invitations/{raw_token}/accept"))
        .acting_as(&invitee)
        .json(json!({}));
    let req2 = app
        .post(format!("/invitations/{raw_token}/accept"))
        .acting_as(&invitee)
        .json(json!({}));

    let (res1, res2) = tokio::join!(req1, req2);
    let mut statuses = [res1.status().as_u16(), res2.status().as_u16()];
    statuses.sort_unstable();
    assert_eq!(statuses, [200, 410]);

    let member_count: i64 =
        db::query!("SELECT COUNT(*) FROM wallet_members WHERE wallet_id = {wallet_id} AND user_id = {invitee.id}")
            .scalar()
            .await?
            .unwrap_or(0);
    assert_eq!(member_count, 1);

    Ok(())
}

#[laravel::test]
async fn host_controls_members_resend_revoke_and_blocks_contributor(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let contributor = User::factory().create().await?;
    let target = User::factory().create().await?;
    let outsider = User::factory().create().await?;
    let wallet_id = create_wallet(&app, &owner, "Tabungan Liburan").await;
    let mail = mail::fake();

    // Add contributor directly so we can test host-only denials cleanly.
    let now = laravel::now().timestamp();
    db::query!(
        "INSERT INTO wallet_members (wallet_id, user_id, role, created_at)
        VALUES ({wallet_id}, {contributor.id}, 'contributor', {now})"
    )
    .insert()
    .await?;

    let created = app
        .post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&owner)
        .json(json!({ "email": target.email }))
        .await;
    created.assert_created();
    let inv_id: Uuid = created.json()["id"].as_str().unwrap().parse().unwrap();
    let first_token = extract_token_from_url(&mail.queued::<WalletInvitationMail>()[0].mailable().invite_url);

    // Members listing excludes token_hash.
    let members_res = app
        .get(format!("/wallets/{wallet_id}/members"))
        .acting_as(&contributor)
        .await;
    members_res.assert_ok();
    let members_json = members_res.json();
    assert_eq!(members_json["members"].as_array().unwrap().len(), 2);
    assert_eq!(members_json["pending_invitations"].as_array().unwrap().len(), 1);
    assert!(members_json["pending_invitations"][0].get("token_hash").is_none());

    // Contributor cannot perform host-only actions.
    app.post(format!("/wallets/{wallet_id}/invitations"))
        .acting_as(&contributor)
        .json(json!({ "email": "other@bonds.test" }))
        .await
        .assert_forbidden();
    app.post(format!("/wallets/{wallet_id}/invitations/{inv_id}/resend"))
        .acting_as(&contributor)
        .json(json!({}))
        .await
        .assert_forbidden();
    app.delete(format!("/wallets/{wallet_id}/invitations/{inv_id}"))
        .acting_as(&contributor)
        .json(json!({}))
        .await
        .assert_forbidden();
    app.delete(format!("/wallets/{wallet_id}/members/{}", owner.id))
        .acting_as(&contributor)
        .json(json!({}))
        .await
        .assert_forbidden();

    // Non-member receives 404.
    app.get(format!("/wallets/{wallet_id}/members"))
        .acting_as(&outsider)
        .await
        .assert_not_found();

    // Resend rotates token and invalidates old token.
    app.post(format!("/wallets/{wallet_id}/invitations/{inv_id}/resend"))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_ok();
    let second_token = extract_token_from_url(&mail.queued::<WalletInvitationMail>()[1].mailable().invite_url);
    assert_ne!(first_token, second_token);

    app.post(format!("/invitations/{first_token}/accept"))
        .acting_as(&target)
        .json(json!({}))
        .await
        .assert_status(410);

    // Revoke kills the new token too.
    app.delete(format!("/wallets/{wallet_id}/invitations/{inv_id}"))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_no_content();

    app.post(format!("/invitations/{second_token}/accept"))
        .acting_as(&target)
        .json(json!({}))
        .await
        .assert_status(410);

    // Owner cannot remove themselves, but can remove contributor.
    app.delete(format!("/wallets/{wallet_id}/members/{}", owner.id))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_unprocessable();
    app.delete(format!("/wallets/{wallet_id}/members/{}", contributor.id))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_no_content();

    Ok(())
}

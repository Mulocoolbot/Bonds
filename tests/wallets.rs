use app::models::User;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;

#[laravel::test]
async fn creating_wallet_inserts_owner_membership_and_isolates_access(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let contributor = User::factory().create().await?;
    let outsider = User::factory().create().await?;

    let created = app
        .post("/wallets")
        .acting_as(&owner)
        .json(json!({
            "name": "Tabungan Liburan Bali",
            "initial_balance": 25_000_000_i64,
            "account_identifier": "4821",
        }))
        .await;

    created.assert_created();
    let wallet_id: Uuid = created.json()["id"]
        .as_str()
        .expect("wallet id")
        .parse()
        .expect("valid uuid");

    let role: String =
        db::query!("SELECT role FROM wallet_members WHERE wallet_id = {wallet_id} AND user_id = {owner.id}")
            .scalar()
            .await?
            .expect("owner membership row");
    assert_eq!(role, "owner");

    // Outsider cannot read, mutate, query transactions, adjust balance, or delete.
    app.get(format!("/wallets/{wallet_id}"))
        .acting_as(&outsider)
        .json(json!({}))
        .await
        .assert_not_found();
    app.patch(format!("/wallets/{wallet_id}"))
        .acting_as(&outsider)
        .json(json!({ "name": "Hacked" }))
        .await
        .assert_not_found();
    app.delete(format!("/wallets/{wallet_id}"))
        .acting_as(&outsider)
        .json(json!({}))
        .await
        .assert_not_found();
    app.get(format!("/wallets/{wallet_id}/transactions"))
        .acting_as(&outsider)
        .await
        .assert_not_found();
    app.post(format!("/wallets/{wallet_id}/adjust-balance"))
        .acting_as(&outsider)
        .json(json!({ "target_balance": 0 }))
        .await
        .assert_not_found();

    let outsider_list = app.get("/wallets").acting_as(&outsider).json(json!({})).await;
    outsider_list.assert_ok();
    assert_eq!(outsider_list.json()["wallets"].as_array().unwrap().len(), 0);

    // Add contributor directly to verify role boundary (can rename, cannot change identifier or delete).
    let now = laravel::now().timestamp();
    db::query!(
        "INSERT INTO wallet_members (wallet_id, user_id, role, created_at)
        VALUES ({wallet_id}, {contributor.id}, 'contributor', {now})"
    )
    .insert()
    .await?;

    app.get(format!("/wallets/{wallet_id}"))
        .acting_as(&contributor)
        .json(json!({}))
        .await
        .assert_ok()
        .assert_json_path("role", "contributor");

    app.patch(format!("/wallets/{wallet_id}"))
        .acting_as(&contributor)
        .json(json!({ "account_identifier": "9999" }))
        .await
        .assert_forbidden();

    app.delete(format!("/wallets/{wallet_id}"))
        .acting_as(&contributor)
        .json(json!({}))
        .await
        .assert_forbidden();

    app.patch(format!("/wallets/{wallet_id}"))
        .acting_as(&contributor)
        .json(json!({ "name": "Liburan Bali 2027" }))
        .await
        .assert_forbidden();

    app.patch(format!("/wallets/{wallet_id}"))
        .acting_as(&owner)
        .json(json!({ "account_identifier": "9999" }))
        .await
        .assert_ok()
        .assert_json_path("account_identifier", "9999");

    app.delete(format!("/wallets/{wallet_id}"))
        .acting_as(&owner)
        .json(json!({}))
        .await
        .assert_no_content();

    Ok(())
}

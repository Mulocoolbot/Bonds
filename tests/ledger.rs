use app::actions::ledger;
use app::models::User;
use laravel::db;
use laravel::str::Uuid;
use laravel::testing::prelude::*;
use laravel::time::{Dates, ToSpan};

#[laravel::test]
async fn ledger_calculates_exact_i64_balance_and_period_filters(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    let created = app
        .post("/wallets")
        .acting_as(&owner)
        .json(json!({
            "name": "Tabungan Rumah",
            "initial_balance": 500_000_000_i64,
            "account_identifier": "Saku Utama",
        }))
        .await;
    created.assert_created();

    let wallet_id: Uuid = created.json()["id"]
        .as_str()
        .expect("wallet id")
        .parse()
        .expect("valid uuid");

    let now = laravel::now();
    let old_tx_at = now.minus(45.days()).timestamp();
    let recent_income_at = now.minus(2.days()).timestamp();
    let recent_expense_at = now.minus(1.day()).timestamp();

    // Seed an older income outside 7H/1B ranges to verify opening_balance handling.
    db::query!(
        "INSERT INTO transactions (wallet_id, recorded_by, type, amount, description, source, transacted_at, created_at)
        VALUES ({wallet_id}, {owner.id}, 'income', 100000000, 'Bonus tahunan', 'manual', {old_tx_at}, {old_tx_at})"
    )
    .insert()
    .await?;

    app.post(format!("/wallets/{wallet_id}/transactions"))
        .acting_as(&owner)
        .json(json!({
            "type": "income",
            "amount": 250_000_000_i64,
            "description": "Transfer proyek",
            "transacted_at": recent_income_at,
        }))
        .await
        .assert_created();

    app.post(format!("/wallets/{wallet_id}/transactions"))
        .acting_as(&owner)
        .json(json!({
            "type": "expense",
            "amount": 125_750_000_i64,
            "description": "DP renovasi",
            "transacted_at": recent_expense_at,
        }))
        .await
        .assert_created();

    let adj_at = now.timestamp();
    db::query!(
        "INSERT INTO transactions (wallet_id, recorded_by, type, amount, description, source, transacted_at, created_at)
        VALUES ({wallet_id}, {owner.id}, 'adjustment', -4250000, 'Koreksi biaya admin', 'manual', {adj_at}, {adj_at})"
    )
    .insert()
    .await?;

    // Expected total: 500M + (100M + 250M) - 125.75M - 4.25M = 720,000,000
    assert_eq!(
        ledger::calculate_balance(500_000_000, 350_000_000, 125_750_000, -4_250_000)?,
        720_000_000
    );

    let week = app
        .get(format!("/wallets/{wallet_id}/transactions?range=7H&type=all"))
        .acting_as(&owner)
        .await;
    week.assert_ok();
    let week_json = week.json();

    assert_eq!(week_json["summary"]["current_balance"], 720_000_000_i64);
    assert_eq!(week_json["cashflow"]["total_income"], 250_000_000_i64);
    assert_eq!(week_json["cashflow"]["total_expense"], 125_750_000_i64);
    assert_eq!(week_json["cashflow"]["net_cashflow"], 124_250_000_i64);
    assert_eq!(week_json["transactions"].as_array().unwrap().len(), 3);
    assert_eq!(
        week_json["daily_series"].as_array().unwrap().last().unwrap()["ending_balance"],
        720_000_000_i64
    );

    let max_expenses = app
        .get(format!("/wallets/{wallet_id}/transactions?range=MAX&type=expense"))
        .acting_as(&owner)
        .await;
    max_expenses.assert_ok();
    let exp_json = max_expenses.json();
    assert_eq!(exp_json["transactions"].as_array().unwrap().len(), 1);
    assert_eq!(exp_json["cashflow"]["total_income"], 350_000_000_i64);

    let only_adjustments = app
        .get(format!("/wallets/{wallet_id}/transactions?range=MAX&type=adjustment"))
        .acting_as(&owner)
        .await;
    only_adjustments.assert_ok();
    assert_eq!(only_adjustments.json()["transactions"].as_array().unwrap().len(), 1);

    Ok(())
}

#[laravel::test]
async fn adjust_balance_handles_positive_negative_and_zero_deltas(app: Application) -> laravel::Result<()> {
    let owner = User::factory().create().await?;

    let created = app
        .post("/wallets")
        .acting_as(&owner)
        .json(json!({
            "name": "Dana Darurat",
            "initial_balance": 100_000_000_i64,
        }))
        .await;
    created.assert_created();
    let wallet_id: Uuid = created.json()["id"]
        .as_str()
        .expect("wallet id")
        .parse()
        .expect("valid uuid");

    let zero = app
        .post(format!("/wallets/{wallet_id}/adjust-balance"))
        .acting_as(&owner)
        .json(json!({ "target_balance": 100_000_000_i64 }))
        .await;
    zero.assert_ok();
    assert_eq!(zero.json()["delta"], 0);
    assert!(zero.json()["transaction"].is_null());

    let count_after_zero: i64 = db::query!("SELECT COUNT(*) FROM transactions WHERE wallet_id = {wallet_id}")
        .scalar()
        .await?
        .unwrap_or(0);
    assert_eq!(count_after_zero, 0);

    let positive = app
        .post(format!("/wallets/{wallet_id}/adjust-balance"))
        .acting_as(&owner)
        .json(json!({
            "target_balance": 115_500_000_i64,
            "note": "Bunga tabungan Superbank",
        }))
        .await;
    positive.assert_ok();
    let pos_json = positive.json();
    assert_eq!(pos_json["delta"], 15_500_000_i64);
    assert_eq!(pos_json["current_balance"], 115_500_000_i64);
    assert_eq!(pos_json["transaction"]["type"], "adjustment");
    assert_eq!(pos_json["transaction"]["source"], "manual");
    assert_eq!(pos_json["transaction"]["description"], "Bunga tabungan Superbank");
    assert_eq!(pos_json["transaction"]["recorded_by"], owner.id.to_string());

    let negative = app
        .post(format!("/wallets/{wallet_id}/adjust-balance"))
        .acting_as(&owner)
        .json(json!({
            "target_balance": 110_000_000_i64,
            "note": "   ",
        }))
        .await;
    negative.assert_ok();
    let neg_json = negative.json();
    assert_eq!(neg_json["delta"], -5_500_000_i64);
    assert_eq!(neg_json["current_balance"], 110_000_000_i64);
    assert_eq!(neg_json["transaction"]["description"], "Penyesuaian saldo");

    let count_final: i64 = db::query!("SELECT COUNT(*) FROM transactions WHERE wallet_id = {wallet_id}")
        .scalar()
        .await?
        .unwrap_or(0);
    assert_eq!(count_final, 2);

    Ok(())
}

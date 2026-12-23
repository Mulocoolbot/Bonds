use laravel::db;
use laravel::prelude::Enum;
use laravel::str::Uuid;
use laravel::time::{Dates, Timestamp, ToSpan, ZonedDateTime};
use serde::{Deserialize, Serialize};

use crate::support::DomainError;

pub const MAX_MONETARY_AMOUNT: i64 = 1_000_000_000_000_000;
pub const MIN_MONETARY_AMOUNT: i64 = -MAX_MONETARY_AMOUNT;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
pub enum LedgerRange {
    #[serde(rename = "7H")]
    SevenDays,
    #[default]
    #[serde(rename = "1B")]
    OneMonth,
    #[serde(rename = "1T")]
    OneYear,
    #[serde(rename = "MAX")]
    Max,
}

impl LedgerRange {
    pub fn cutoff(self, now: ZonedDateTime) -> Option<Timestamp> {
        match self {
            Self::SevenDays => Some(now.minus(7.days()).timestamp()),
            Self::OneMonth => Some(now.minus(1.month()).timestamp()),
            Self::OneYear => Some(now.minus(1.year()).timestamp()),
            Self::Max => None,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize, Enum)]
#[serde(rename_all = "snake_case")]
pub enum TransactionFilterType {
    #[default]
    All,
    Income,
    Expense,
    Adjustment,
}

impl TransactionFilterType {
    fn as_sql_str(self) -> Option<&'static str> {
        match self {
            Self::All => None,
            Self::Income => Some("income"),
            Self::Expense => Some("expense"),
            Self::Adjustment => Some("adjustment"),
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, db::FromRow)]
pub struct TransactionRecord {
    pub id: Uuid,
    pub wallet_id: Uuid,
    pub recorded_by: Option<Uuid>,
    #[db(rename = "type")]
    #[serde(rename = "type")]
    pub kind: String,
    pub amount: i64,
    pub description: String,
    pub source: String,
    pub external_ref: Option<String>,
    pub transacted_at: Timestamp,
    pub created_at: Timestamp,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct WalletLedgerSummary {
    pub initial_balance: i64,
    pub total_income: i64,
    pub total_expense: i64,
    pub total_adjustment: i64,
    pub current_balance: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct CashflowSummary {
    pub total_income: i64,
    pub total_expense: i64,
    pub net_cashflow: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct DailyBalancePoint {
    pub date: String,
    pub income: i64,
    pub expense: i64,
    pub adjustment: i64,
    pub net_change: i64,
    pub ending_balance: i64,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct LedgerQueryResult {
    pub range: LedgerRange,
    pub filter_type: TransactionFilterType,
    pub summary: WalletLedgerSummary,
    pub cashflow: CashflowSummary,
    pub daily_series: Vec<DailyBalancePoint>,
    pub transactions: Vec<TransactionRecord>,
}

#[derive(Debug, db::FromRow)]
struct AggregateTotals {
    total_income: i64,
    total_expense: i64,
    total_adjustment: i64,
}

#[derive(Debug, db::FromRow)]
struct DailyAggregateRow {
    date: String,
    income: i64,
    expense: i64,
    adjustment: i64,
}

// income and expense are strictly positive; adjustment is signed non-zero.
pub fn calculate_balance(
    initial_balance: i64,
    total_income: i64,
    total_expense: i64,
    total_adjustment: i64,
) -> Result<i64, DomainError> {
    initial_balance
        .checked_add(total_income)
        .and_then(|v| v.checked_sub(total_expense))
        .and_then(|v| v.checked_add(total_adjustment))
        .ok_or(DomainError::BalanceOverflow)
}

pub async fn summary_for_wallet(wallet_id: Uuid, initial_balance: i64) -> laravel::Result<WalletLedgerSummary> {
    let totals = db::query!(
        "SELECT
            COALESCE(SUM(amount) FILTER (WHERE type = 'income'), 0)::BIGINT AS total_income,
            COALESCE(SUM(amount) FILTER (WHERE type = 'expense'), 0)::BIGINT AS total_expense,
            COALESCE(SUM(amount) FILTER (WHERE type = 'adjustment'), 0)::BIGINT AS total_adjustment
        FROM transactions
        WHERE wallet_id = {wallet_id}"
    )
    .select_one_as::<AggregateTotals>()
    .await?
    .unwrap_or(AggregateTotals {
        total_income: 0,
        total_expense: 0,
        total_adjustment: 0,
    });

    let current_balance = calculate_balance(
        initial_balance,
        totals.total_income,
        totals.total_expense,
        totals.total_adjustment,
    )?;

    Ok(WalletLedgerSummary {
        initial_balance,
        total_income: totals.total_income,
        total_expense: totals.total_expense,
        total_adjustment: totals.total_adjustment,
        current_balance,
    })
}

pub async fn balance_in_tx(
    tx: &mut db::Transaction<'_>,
    wallet_id: Uuid,
    initial_balance: i64,
) -> laravel::Result<i64> {
    let totals = db::query!(
        tx,
        "SELECT
            COALESCE(SUM(amount) FILTER (WHERE type = 'income'), 0)::BIGINT AS total_income,
            COALESCE(SUM(amount) FILTER (WHERE type = 'expense'), 0)::BIGINT AS total_expense,
            COALESCE(SUM(amount) FILTER (WHERE type = 'adjustment'), 0)::BIGINT AS total_adjustment
        FROM transactions
        WHERE wallet_id = {wallet_id}"
    )
    .select_one_as::<AggregateTotals>()
    .await?
    .unwrap_or(AggregateTotals {
        total_income: 0,
        total_expense: 0,
        total_adjustment: 0,
    });

    Ok(calculate_balance(
        initial_balance,
        totals.total_income,
        totals.total_expense,
        totals.total_adjustment,
    )?)
}

pub async fn query_wallet_ledger(
    wallet_id: Uuid,
    initial_balance: i64,
    range: LedgerRange,
    filter_type: TransactionFilterType,
) -> laravel::Result<LedgerQueryResult> {
    let summary = summary_for_wallet(wallet_id, initial_balance).await?;
    let cutoff = range.cutoff(laravel::now());
    let opening_balance = opening_balance_before(wallet_id, initial_balance, cutoff).await?;
    let daily_rows = fetch_daily_aggregates(wallet_id, cutoff).await?;
    let (daily_series, cashflow) = build_series_and_cashflow(opening_balance, daily_rows)?;
    let transactions = fetch_transactions(wallet_id, cutoff, filter_type).await?;

    Ok(LedgerQueryResult {
        range,
        filter_type,
        summary,
        cashflow,
        daily_series,
        transactions,
    })
}

async fn opening_balance_before(
    wallet_id: Uuid,
    initial_balance: i64,
    cutoff: Option<Timestamp>,
) -> laravel::Result<i64> {
    let Some(since) = cutoff else {
        return Ok(initial_balance);
    };

    let totals = db::query!(
        "SELECT
            COALESCE(SUM(amount) FILTER (WHERE type = 'income'), 0)::BIGINT AS total_income,
            COALESCE(SUM(amount) FILTER (WHERE type = 'expense'), 0)::BIGINT AS total_expense,
            COALESCE(SUM(amount) FILTER (WHERE type = 'adjustment'), 0)::BIGINT AS total_adjustment
        FROM transactions
        WHERE wallet_id = {wallet_id} AND transacted_at < {since}"
    )
    .select_one_as::<AggregateTotals>()
    .await?
    .unwrap_or(AggregateTotals {
        total_income: 0,
        total_expense: 0,
        total_adjustment: 0,
    });

    Ok(calculate_balance(
        initial_balance,
        totals.total_income,
        totals.total_expense,
        totals.total_adjustment,
    )?)
}

async fn fetch_daily_aggregates(wallet_id: Uuid, cutoff: Option<Timestamp>) -> laravel::Result<Vec<DailyAggregateRow>> {
    match cutoff {
        Some(since) => {
            db::query!(
                "SELECT
                    TO_CHAR(transacted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS date,
                    COALESCE(SUM(amount) FILTER (WHERE type = 'income'), 0)::BIGINT AS income,
                    COALESCE(SUM(amount) FILTER (WHERE type = 'expense'), 0)::BIGINT AS expense,
                    COALESCE(SUM(amount) FILTER (WHERE type = 'adjustment'), 0)::BIGINT AS adjustment
                FROM transactions
                WHERE wallet_id = {wallet_id} AND transacted_at >= {since}
                GROUP BY date
                ORDER BY date ASC"
            )
            .select_as::<DailyAggregateRow>()
            .await
        }
        None => {
            db::query!(
                "SELECT
                    TO_CHAR(transacted_at AT TIME ZONE 'UTC', 'YYYY-MM-DD') AS date,
                    COALESCE(SUM(amount) FILTER (WHERE type = 'income'), 0)::BIGINT AS income,
                    COALESCE(SUM(amount) FILTER (WHERE type = 'expense'), 0)::BIGINT AS expense,
                    COALESCE(SUM(amount) FILTER (WHERE type = 'adjustment'), 0)::BIGINT AS adjustment
                FROM transactions
                WHERE wallet_id = {wallet_id}
                GROUP BY date
                ORDER BY date ASC"
            )
            .select_as::<DailyAggregateRow>()
            .await
        }
    }
}

fn build_series_and_cashflow(
    opening_balance: i64,
    rows: Vec<DailyAggregateRow>,
) -> Result<(Vec<DailyBalancePoint>, CashflowSummary), DomainError> {
    let mut running = opening_balance;
    let mut total_income: i64 = 0;
    let mut total_expense: i64 = 0;
    let mut series = Vec::with_capacity(rows.len());

    for row in rows {
        let net_change = row
            .income
            .checked_sub(row.expense)
            .and_then(|v| v.checked_add(row.adjustment))
            .ok_or(DomainError::BalanceOverflow)?;
        running = running.checked_add(net_change).ok_or(DomainError::BalanceOverflow)?;
        total_income = total_income
            .checked_add(row.income)
            .ok_or(DomainError::BalanceOverflow)?;
        total_expense = total_expense
            .checked_add(row.expense)
            .ok_or(DomainError::BalanceOverflow)?;

        series.push(DailyBalancePoint {
            date: row.date,
            income: row.income,
            expense: row.expense,
            adjustment: row.adjustment,
            net_change,
            ending_balance: running,
        });
    }

    let net_cashflow = total_income
        .checked_sub(total_expense)
        .ok_or(DomainError::BalanceOverflow)?;

    Ok((
        series,
        CashflowSummary {
            total_income,
            total_expense,
            net_cashflow,
        },
    ))
}

async fn fetch_transactions(
    wallet_id: Uuid,
    cutoff: Option<Timestamp>,
    filter_type: TransactionFilterType,
) -> laravel::Result<Vec<TransactionRecord>> {
    match (cutoff, filter_type.as_sql_str()) {
        (Some(since), Some(kind)) => {
            db::query!(
                "SELECT id, wallet_id, recorded_by, type, amount, description, source, external_ref, transacted_at, created_at
                FROM transactions
                WHERE wallet_id = {wallet_id} AND transacted_at >= {since} AND type = {kind}
                ORDER BY transacted_at DESC, created_at DESC, id DESC"
            )
            .select_as::<TransactionRecord>()
            .await
        }
        (Some(since), None) => {
            db::query!(
                "SELECT id, wallet_id, recorded_by, type, amount, description, source, external_ref, transacted_at, created_at
                FROM transactions
                WHERE wallet_id = {wallet_id} AND transacted_at >= {since}
                ORDER BY transacted_at DESC, created_at DESC, id DESC"
            )
            .select_as::<TransactionRecord>()
            .await
        }
        (None, Some(kind)) => {
            db::query!(
                "SELECT id, wallet_id, recorded_by, type, amount, description, source, external_ref, transacted_at, created_at
                FROM transactions
                WHERE wallet_id = {wallet_id} AND type = {kind}
                ORDER BY transacted_at DESC, created_at DESC, id DESC"
            )
            .select_as::<TransactionRecord>()
            .await
        }
        (None, None) => {
            db::query!(
                "SELECT id, wallet_id, recorded_by, type, amount, description, source, external_ref, transacted_at, created_at
                FROM transactions
                WHERE wallet_id = {wallet_id}
                ORDER BY transacted_at DESC, created_at DESC, id DESC"
            )
            .select_as::<TransactionRecord>()
            .await
        }
    }
}

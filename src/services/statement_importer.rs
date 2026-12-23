use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use laravel::db;
use laravel::str::Uuid;
use laravel::time::Timestamp;
use regex::Regex;
use serde::Serialize;
use sha2::{Digest, Sha256};

use crate::models::TransactionType;
use crate::services::bank_parser::text::{parse_rupiah_to_i64, parse_wib_timestamp, strip_html_to_plain_text};
use crate::support::DomainError;

static PDF_TEXT_OP_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(([^()\\]*(?:\\.[^()\\]*)*)\)\s*Tj").expect("valid pdf Tj regex"));
static PDF_INNER_STRING_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(([^()\\]*(?:\\.[^()\\]*)*)\)").expect("valid pdf inner regex"));
static PDF_ARRAY_OP_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(.*?)\]\s*TJ").expect("valid pdf TJ regex"));
static PDF_LINE_AMOUNT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)([+-]?\s*(?:rp\.?|idr)?\s*[\d.,]+(?:\s*,-)?)\s*$").expect("valid pdf line amount regex")
});
static PDF_LINE_DATE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(\d{4}-\d{2}-\d{2}(?:[ T]\d{2}:\d{2}(?::\d{2})?)?|\d{1,2}/\d{1,2}/\d{4}(?:\s+\d{2}:\d{2}(?::\d{2})?)?)",
    )
    .expect("valid pdf line date regex")
});

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportMode {
    Preview,
    Commit,
}

impl ImportMode {
    pub fn from_input(raw: Option<&str>) -> Self {
        match raw.map(|s| s.trim().to_ascii_lowercase()).as_deref() {
            Some("preview") => Self::Preview,
            _ => Self::Commit,
        }
    }

    fn as_str(self) -> &'static str {
        match self {
            Self::Preview => "preview",
            Self::Commit => "commit",
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ParsedImportRow {
    pub transacted_at: Timestamp,
    #[serde(rename = "type")]
    pub tx_type: TransactionType,
    pub amount: i64,
    pub description: String,
    pub external_ref: String,
    pub duplicate: bool,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize)]
pub struct ImportOutcome {
    pub mode: &'static str,
    pub imported_count: usize,
    pub duplicate_count: usize,
    pub skipped_count: usize,
    pub rows: Vec<ParsedImportRow>,
}

struct RawImportRow {
    transacted_at: Timestamp,
    tx_type: TransactionType,
    amount: i64,
    description: String,
}

pub async fn import_statement(
    user_id: Uuid,
    wallet_id: Uuid,
    filename: &str,
    bytes: &[u8],
    mode: ImportMode,
) -> laravel::Result<ImportOutcome> {
    let lower_name = filename.to_ascii_lowercase();
    let (raw_rows, skipped_count) = if lower_name.ends_with(".pdf") || bytes.starts_with(b"%PDF") {
        parse_pdf_rows(bytes)
    } else {
        parse_csv_rows(bytes)?
    };

    let mut occurrences: HashMap<String, usize> = HashMap::new();
    let mut rows: Vec<ParsedImportRow> = raw_rows
        .into_iter()
        .map(|row| {
            let base_key = format!(
                "{wallet_id}|{}|{}|{}|{}",
                row.transacted_at.as_second(),
                row.amount,
                tx_type_sql(row.tx_type),
                row.description.trim().to_ascii_lowercase()
            );
            let occ = occurrences.entry(base_key.clone()).or_insert(0);
            *occ += 1;
            let ref_digest = hex::encode(Sha256::digest(format!("{base_key}|{occ}").as_bytes()));
            ParsedImportRow {
                transacted_at: row.transacted_at,
                tx_type: row.tx_type,
                amount: row.amount,
                description: row.description,
                external_ref: format!("import:{ref_digest}"),
                duplicate: false,
            }
        })
        .collect();

    let refs: Vec<String> = rows.iter().map(|r| r.external_ref.clone()).collect();
    let existing: HashSet<String> = if refs.is_empty() {
        HashSet::new()
    } else {
        db::query!(
            "SELECT external_ref FROM transactions
            WHERE wallet_id = {wallet_id} AND external_ref IN ({...refs})"
        )
        .select_as::<String>()
        .await?
        .into_iter()
        .collect()
    };

    let mut duplicate_count = 0usize;
    let mut imported_count = 0usize;

    for row in &mut rows {
        if existing.contains(&row.external_ref) {
            row.duplicate = true;
            duplicate_count += 1;
        }
    }

    if mode == ImportMode::Commit && !rows.is_empty() {
        let now = laravel::now().timestamp();
        db::transaction(async |tx| {
            for row in &mut rows {
                if row.duplicate {
                    continue;
                }
                let kind_sql = tx_type_sql(row.tx_type);
                let inserted: Option<Uuid> = db::query!(
                    tx,
                    "INSERT INTO transactions (wallet_id, recorded_by, type, amount, description, source, external_ref, transacted_at, created_at)
                    VALUES ({wallet_id}, {user_id}, {kind_sql}, {row.amount}, {row.description}, 'manual', {row.external_ref}, {row.transacted_at}, {now})
                    ON CONFLICT (external_ref) DO NOTHING
                    RETURNING id"
                )
                .scalar()
                .await?;

                if inserted.is_some() {
                    imported_count += 1;
                } else {
                    row.duplicate = true;
                    duplicate_count += 1;
                }
            }
            Ok(())
        })
        .await?;
    }

    Ok(ImportOutcome {
        mode: mode.as_str(),
        imported_count,
        duplicate_count,
        skipped_count,
        rows,
    })
}

fn tx_type_sql(kind: TransactionType) -> &'static str {
    match kind {
        TransactionType::Income => "income",
        TransactionType::Expense => "expense",
        TransactionType::Adjustment => "adjustment",
    }
}

fn parse_csv_rows(bytes: &[u8]) -> Result<(Vec<RawImportRow>, usize), DomainError> {
    let text = String::from_utf8_lossy(bytes);
    let mut lines = text.lines().map(str::trim).filter(|line| !line.is_empty());

    let Some(header_line) = lines.next() else {
        return Err(DomainError::InvalidImportFile("CSV file is empty".to_owned()));
    };

    let delimiter = if header_line.matches(';').count() > header_line.matches(',').count() {
        ';'
    } else {
        ','
    };

    let headers: Vec<String> = parse_csv_line(header_line, delimiter)
        .into_iter()
        .map(|h| h.trim().to_ascii_lowercase())
        .collect();

    let date_idx = find_col(&headers, &["tanggal", "date", "waktu", "transacted_at"]);
    let desc_idx = find_col(&headers, &["deskripsi", "description", "keterangan", "catatan"]);
    let type_idx = find_col(&headers, &["tipe", "type", "jenis"]);
    let amount_idx = find_col(&headers, &["nominal", "amount", "jumlah"]);
    let income_idx = find_col(&headers, &["masuk", "credit", "kredit", "income"]);
    let expense_idx = find_col(&headers, &["keluar", "debit", "expense"]);

    let (Some(date_col), Some(desc_col)) = (date_idx, desc_idx) else {
        return Err(DomainError::InvalidImportFile(
            "CSV requires date and description headers".to_owned(),
        ));
    };

    if amount_idx.is_none() && income_idx.is_none() && expense_idx.is_none() {
        return Err(DomainError::InvalidImportFile(
            "CSV requires amount or debit/credit headers".to_owned(),
        ));
    }

    let mut parsed = Vec::new();
    let mut skipped = 0usize;

    for line in lines {
        let cols = parse_csv_line(line, delimiter);
        let Some(raw_date) = cols.get(date_col).map(|s| s.trim()).filter(|s| !s.is_empty()) else {
            skipped += 1;
            continue;
        };

        let transacted_at = parse_import_date(raw_date);
        let Ok(transacted_at) = transacted_at else {
            skipped += 1;
            continue;
        };

        let description = cols
            .get(desc_col)
            .map(|s| strip_html_to_plain_text(s))
            .filter(|s| !s.is_empty())
            .unwrap_or_else(|| "Impor Mutasi".to_owned());

        let parsed_pair = if let Some(amt_col) = amount_idx {
            let raw_amt = cols.get(amt_col).map(|s| s.trim()).unwrap_or("");
            let explicit_type = type_idx
                .and_then(|i| cols.get(i))
                .map(|s| s.trim().to_ascii_lowercase());
            parse_signed_amount(raw_amt, explicit_type.as_deref())
        } else {
            let inc = income_idx
                .and_then(|i| cols.get(i))
                .map(String::as_str)
                .unwrap_or("")
                .trim();
            let exp = expense_idx
                .and_then(|i| cols.get(i))
                .map(String::as_str)
                .unwrap_or("")
                .trim();
            if !inc.is_empty() && inc != "0" {
                parse_rupiah_to_i64(inc).ok().map(|v| (TransactionType::Income, v))
            } else if !exp.is_empty() && exp != "0" {
                parse_rupiah_to_i64(exp).ok().map(|v| (TransactionType::Expense, v))
            } else {
                None
            }
        };

        let Some((tx_type, amount)) = parsed_pair else {
            skipped += 1;
            continue;
        };

        parsed.push(RawImportRow {
            transacted_at,
            tx_type,
            amount,
            description,
        });
    }

    Ok((parsed, skipped))
}

fn find_col(headers: &[String], candidates: &[&str]) -> Option<usize> {
    headers.iter().position(|h| candidates.iter().any(|c| h == c))
}

fn parse_csv_line(line: &str, delimiter: char) -> Vec<String> {
    let mut fields = Vec::new();
    let mut current = String::new();
    let mut chars = line.chars().peekable();
    let mut in_quotes = false;

    while let Some(ch) = chars.next() {
        match ch {
            '"' if in_quotes => {
                if chars.peek() == Some(&'"') {
                    chars.next();
                    current.push('"');
                } else {
                    in_quotes = false;
                }
            }
            '"' => in_quotes = true,
            c if c == delimiter && !in_quotes => {
                fields.push(std::mem::take(&mut current));
            }
            c => current.push(c),
        }
    }
    fields.push(current);
    fields
}

fn parse_import_date(raw: &str) -> Result<Timestamp, ()> {
    if let Ok(ts) = parse_wib_timestamp(raw) {
        return Ok(ts);
    }
    let with_midnight = format!("{raw} 00:00:00");
    parse_wib_timestamp(&with_midnight).map_err(|_| ())
}

fn parse_signed_amount(raw_amt: &str, explicit_type: Option<&str>) -> Option<(TransactionType, i64)> {
    let is_negative = raw_amt.trim_start().starts_with('-');
    let amount = parse_rupiah_to_i64(raw_amt).ok()?;

    let tx_type = match explicit_type {
        Some("income" | "masuk" | "kredit" | "credit" | "cr") => TransactionType::Income,
        Some("expense" | "keluar" | "debit" | "db") => TransactionType::Expense,
        _ if is_negative => TransactionType::Expense,
        _ => TransactionType::Income,
    };

    Some((tx_type, amount))
}

fn parse_pdf_rows(bytes: &[u8]) -> (Vec<RawImportRow>, usize) {
    let raw = String::from_utf8_lossy(bytes);
    let mut lines = Vec::new();

    for caps in PDF_TEXT_OP_RE.captures_iter(&raw) {
        lines.push(unescape_pdf_string(&caps[1]));
    }

    for caps in PDF_ARRAY_OP_RE.captures_iter(&raw) {
        let mut combined = String::new();
        for inner in PDF_INNER_STRING_RE.captures_iter(&caps[1]) {
            combined.push_str(&unescape_pdf_string(&inner[1]));
        }
        if !combined.trim().is_empty() {
            lines.push(combined);
        }
    }

    let mut rows = Vec::new();
    let mut skipped = 0usize;

    for line in lines {
        let trimmed = line.trim();
        let Some(date_caps) = PDF_LINE_DATE_RE.captures(trimmed) else {
            continue;
        };
        let Ok(transacted_at) = parse_import_date(&date_caps[1]) else {
            skipped += 1;
            continue;
        };
        let rest = trimmed[date_caps[0].len()..].trim();
        let Some(amt_caps) = PDF_LINE_AMOUNT_RE.captures(rest) else {
            skipped += 1;
            continue;
        };

        let raw_amt = amt_caps[1].trim();
        let body_part = rest[..amt_caps.get(0).map(|m| m.start()).unwrap_or(0)].trim();
        let lower_body = body_part.to_ascii_lowercase();
        let explicit_type = if lower_body.contains("debit")
            || lower_body.contains("keluar")
            || lower_body.contains("expense")
            || lower_body.contains("qris")
        {
            Some("expense")
        } else if lower_body.contains("kredit")
            || lower_body.contains("credit")
            || lower_body.contains("masuk")
            || lower_body.contains("income")
        {
            Some("income")
        } else {
            None
        };

        let Some((tx_type, amount)) = parse_signed_amount(raw_amt, explicit_type) else {
            skipped += 1;
            continue;
        };

        let description = strip_html_to_plain_text(body_part);
        rows.push(RawImportRow {
            transacted_at,
            tx_type,
            amount,
            description: if description.is_empty() {
                "Impor PDF".to_owned()
            } else {
                description
            },
        });
    }

    (rows, skipped)
}

fn unescape_pdf_string(input: &str) -> String {
    input.replace("\\(", "(").replace("\\)", ")").replace("\\\\", "\\")
}

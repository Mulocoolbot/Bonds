use std::sync::LazyLock;

use laravel::time::Timestamp;
use regex::Regex;

use crate::models::TransactionType;
use crate::services::bank_parser::text::{parse_rupiah_to_i64, parse_wib_timestamp, strip_html_to_plain_text};
use crate::services::bank_parser::{BankEmailParser, ParseError, ParsedTransaction};

static LABELED_AMOUNT_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?im)(?:nominal|jumlah(?:\s+transaksi)?|total(?:\s+pembayaran|\s+transaksi)?|amount)\s*[:=-]?\s*(?:rp\.?|idr)?\s*([\d.,]+(?:\s*,-)?)",
    )
    .expect("valid labeled amount regex")
});
static CURRENCY_AMOUNT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(?:rp\.?|idr)\s*([\d.,]+)").expect("valid currency amount regex"));
static REF_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?im)(?:no\.?\s*referensi|id\s*transaksi|nomor\s*referensi|reference\s*(?:id|no\.?)|ref\.?\s*no\.?)\s*[:=-]\s*([A-Za-z0-9._-]+)",
    )
    .expect("valid reference regex")
});
static ACCOUNT_LABEL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?im)(?:saku(?:\s+superbank)?|sumber\s+dana|rekening(?:\s+tujuan|\s+asal|\s+sumber)?)\s*[:=-]\s*([^\n]+)",
    )
    .expect("valid account label regex")
});
static MASKED_DIGITS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:\*{2,}|[xX•]{2,})\s*(\d{4})\b").expect("valid masked digits regex"));
static DESC_LABEL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)(?:merchant|penerima|pengirim|tujuan|catatan|keterangan|berita)\s*[:=-]\s*([^\n]+)")
        .expect("valid description label regex")
});
static DATE_LABEL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?im)(?:tanggal(?:\s*&\s*waktu)?|waktu(?:\s+transaksi)?|date)\s*[:=-]\s*([^\n]+)")
        .expect("valid date label regex")
});

const NON_TRANSACTION_KEYWORDS: &[&str] = &[
    "otp",
    "kode verifikasi",
    "verification code",
    "peringatan login",
    "login baru",
    "perangkat baru",
    "new device",
    "reset password",
    "ganti kata sandi",
    "promo",
    "diskon",
    "voucher",
    "cashback spesial",
    "pengumuman",
    "newsletter",
    "syarat dan ketentuan",
];

const TRANSACTION_KEYWORDS: &[&str] = &[
    "transaksi berhasil",
    "dana masuk",
    "uang masuk",
    "transfer masuk",
    "transfer keluar",
    "pembayaran berhasil",
    "pembayaran qris",
    "qris",
    "virtual account",
    "pembayaran va",
    "tarik tunai",
    "setor tunai",
    "top up berhasil",
    "debit",
    "kredit",
    "mutasi",
];

pub struct SuperbankParser;

impl BankEmailParser for SuperbankParser {
    fn bank_name(&self) -> &'static str {
        "superbank"
    }

    fn can_handle(&self, sender: &str, subject: &str, body: &str) -> bool {
        let sender_lower = sender.to_ascii_lowercase();
        let subject_lower = subject.to_ascii_lowercase();
        let body_lower = body.to_ascii_lowercase();

        sender_lower.contains("superbank.id") || subject_lower.contains("superbank") || body_lower.contains("superbank")
    }

    fn parse(&self, subject: &str, body: &str) -> Result<ParsedTransaction, ParseError> {
        let clean_subject = strip_html_to_plain_text(subject);
        let clean_body = strip_html_to_plain_text(body);
        let combined_lower = format!("{clean_subject}\n{clean_body}").to_ascii_lowercase();

        if let Some(keyword) = NON_TRANSACTION_KEYWORDS.iter().find(|kw| combined_lower.contains(**kw)) {
            return Err(ParseError::NonTransaction(format!(
                "ignored non-transaction keyword: {keyword}"
            )));
        }

        if !TRANSACTION_KEYWORDS.iter().any(|kw| combined_lower.contains(*kw)) {
            return Err(ParseError::NonTransaction(
                "missing transaction mutation keyword".to_owned(),
            ));
        }

        let tx_type = detect_transaction_type(&combined_lower)?;
        let amount = extract_amount(&clean_body, &clean_subject)?;
        let account_identifier = extract_account_identifier(&clean_body, &clean_subject)?;
        let external_ref = extract_external_ref(&clean_body);
        let description = extract_description(&clean_subject, &clean_body);
        let transacted_at = extract_timestamp(&clean_body).unwrap_or_else(|| laravel::now().timestamp());

        Ok(ParsedTransaction {
            tx_type,
            amount,
            description,
            account_identifier,
            external_ref,
            transacted_at,
        })
    }
}

fn detect_transaction_type(lower: &str) -> Result<TransactionType, ParseError> {
    let income_hits = [
        "dana masuk",
        "uang masuk",
        "transfer masuk",
        "setor tunai",
        "menerima transfer",
        "terima dana",
        "kredit",
    ];
    let expense_hits = [
        "transfer keluar",
        "pembayaran berhasil",
        "pembayaran qris",
        "qris",
        "pembayaran va",
        "virtual account",
        "tarik tunai",
        "top up berhasil",
        "transaksi berhasil",
        "debit",
    ];

    if income_hits.iter().any(|kw| lower.contains(*kw)) {
        return Ok(TransactionType::Income);
    }

    if expense_hits.iter().any(|kw| lower.contains(*kw)) {
        return Ok(TransactionType::Expense);
    }

    Err(ParseError::MissingTransactionType)
}

fn extract_amount(body: &str, subject: &str) -> Result<i64, ParseError> {
    if let Some(caps) = LABELED_AMOUNT_RE.captures(body) {
        return parse_rupiah_to_i64(&caps[1]);
    }
    if let Some(caps) = CURRENCY_AMOUNT_RE.captures(body) {
        return parse_rupiah_to_i64(&caps[1]);
    }
    if let Some(caps) = CURRENCY_AMOUNT_RE.captures(subject) {
        return parse_rupiah_to_i64(&caps[1]);
    }
    Err(ParseError::MissingAmount)
}

fn extract_account_identifier(body: &str, subject: &str) -> Result<String, ParseError> {
    if let Some(caps) = ACCOUNT_LABEL_RE.captures(body) {
        let value = caps[1].trim();
        if let Some(digit_caps) = MASKED_DIGITS_RE.captures(value) {
            return Ok(digit_caps[1].to_owned());
        }
        if !value.is_empty() {
            return Ok(value.to_owned());
        }
    }

    if let Some(digit_caps) = MASKED_DIGITS_RE.captures(body) {
        return Ok(digit_caps[1].to_owned());
    }

    if let Some(digit_caps) = MASKED_DIGITS_RE.captures(subject) {
        return Ok(digit_caps[1].to_owned());
    }

    Err(ParseError::MissingAccountIdentifier)
}

fn extract_external_ref(body: &str) -> Option<String> {
    REF_RE
        .captures(body)
        .map(|caps| format!("superbank:{}", caps[1].trim()))
}

fn extract_description(subject: &str, body: &str) -> String {
    if let Some(caps) = DESC_LABEL_RE.captures(body) {
        let cleaned = strip_html_to_plain_text(&caps[1]);
        if !cleaned.is_empty() {
            return cleaned;
        }
    }

    let fallback = subject.trim();
    if fallback.is_empty() {
        "Mutasi Superbank".to_owned()
    } else {
        fallback.to_owned()
    }
}

fn extract_timestamp(body: &str) -> Option<Timestamp> {
    if let Some(caps) = DATE_LABEL_RE.captures(body)
        && let Ok(ts) = parse_wib_timestamp(&caps[1])
    {
        return Some(ts);
    }

    parse_wib_timestamp(body).ok()
}

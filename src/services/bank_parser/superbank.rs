use std::sync::LazyLock;

use laravel::time::Timestamp;
use regex::Regex;

use crate::models::TransactionType;
use crate::services::bank_parser::text::{
    parse_email_date_header, parse_rupiah_to_i64, parse_wib_timestamp, strip_html_to_plain_text,
};
use crate::services::bank_parser::{BankEmailParser, ParseError, ParsedTransaction};

static DETAIL_OPEN_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<([a-z][a-z0-9]*)\b[^>]*\bid\s*=\s*["']transaction-detail["'][^>]*>"#)
        .expect("valid transaction-detail regex")
});
static P_CLASS_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r#"(?is)<p\b[^>]*\bclass\s*=\s*["']([^"']*)["'][^>]*>(.*?)</p>"#).expect("valid p class regex")
});
static MASKED_DIGITS_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?:\*{2,}|[xX•]{2,})\s*(\d{4})\b").expect("valid masked digits regex"));

// Login security emails contain "masuk" and must be filtered before mutation detection.
const NON_TRANSACTION_KEYWORDS: &[&str] = &[
    "aktivitas masuk",
    "perangkat baru",
    "masuk ke akun",
    "masuk di perangkat",
    "kode otp",
    "otp",
    "verifikasi",
    "verification code",
    "peringatan login",
    "login baru",
    "new device",
    "reset password",
    "ganti kata sandi",
    "promo",
    "diskon",
    "voucher",
    "cashback spesial",
    "pengumuman",
    "newsletter",
];

const AMOUNT_LABELS: &[&str] = &["total bayar", "nominal bayar", "nominal transfer"];
const EXPENSE_ACCOUNT_LABELS: &[&str] = &[
    "sumber dana",
    "saku",
    "saku superbank",
    "rekening sumber",
    "rekening asal",
    "dikirim ke",
];
const INCOME_ACCOUNT_LABELS: &[&str] = &["dikirim ke", "rekening tujuan", "saku", "saku superbank", "sumber dana"];
const DATE_LABELS: &[&str] = &["tanggal & waktu", "waktu transaksi", "tanggal", "waktu"];
const REF_LABELS: &[&str] = &[
    "id transaksi",
    "no. referensi",
    "no referensi",
    "nomor referensi",
    "rrn",
    "reference id",
    "reference no",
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
        self.parse_with_date_header(subject, body, None)
    }

    fn parse_with_date_header(
        &self,
        subject: &str,
        body: &str,
        date_header: Option<&str>,
    ) -> Result<ParsedTransaction, ParseError> {
        let clean_subject = strip_html_to_plain_text(subject);
        let clean_body = strip_html_to_plain_text(body);
        let combined_lower = format!("{clean_subject}\n{clean_body}").to_ascii_lowercase();

        if let Some(keyword) = NON_TRANSACTION_KEYWORDS.iter().find(|kw| combined_lower.contains(**kw)) {
            return Err(ParseError::NonTransaction(format!(
                "ignored non-transaction keyword: {keyword}"
            )));
        }

        let fields = extract_detail_fields(body, &clean_body)
            .ok_or_else(|| ParseError::NonTransaction("missing transaction detail block".to_owned()))?;

        let raw_amount = find_field(&fields, AMOUNT_LABELS)
            .ok_or_else(|| ParseError::NonTransaction("missing nominal label in transaction detail".to_owned()))?;
        let amount = parse_rupiah_to_i64(first_line(raw_amount).unwrap_or(raw_amount))?;

        let tx_type = detect_transaction_type(&clean_subject.to_ascii_lowercase(), &fields)?;
        let account_identifier = extract_account_identifier(tx_type, &fields)?;
        let description = extract_description(tx_type, &clean_subject, &combined_lower, &fields);
        let external_ref = find_field(&fields, REF_LABELS)
            .and_then(first_line)
            .map(|value| format!("superbank:{value}"));
        let transacted_at = extract_timestamp(&fields, date_header);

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

fn extract_detail_fields(raw_body: &str, clean_body: &str) -> Option<Vec<(String, String)>> {
    if let Some(inner_html) = extract_transaction_detail_html(raw_body) {
        let pairs = parse_label_value_pairs(inner_html);
        if !pairs.is_empty() {
            return Some(pairs);
        }
    }

    let body_lower = clean_body.to_ascii_lowercase();
    let marker_idx = body_lower.find("detail transaksi")?;
    let section = &clean_body[marker_idx..];

    let mut pairs = Vec::new();
    for line in section.lines().skip(1) {
        let Some((raw_label, raw_value)) = line.split_once(':') else {
            continue;
        };
        let label = normalize_label(raw_label);
        let value = raw_value.trim().to_owned();
        if !label.is_empty() && !value.is_empty() {
            pairs.push((label, value));
        }
    }

    Some(pairs)
}

fn extract_transaction_detail_html(html: &str) -> Option<&str> {
    let caps = DETAIL_OPEN_RE.captures(html)?;
    let tag_match = caps.get(0)?;
    let tag_name = caps.get(1)?.as_str();
    let content_start = tag_match.end();

    let open_re = Regex::new(&format!(r"(?is)<{tag_name}\b[^>]*>")).ok()?;
    let close_re = Regex::new(&format!(r"(?is)</{tag_name}\s*>")).ok()?;

    let mut depth = 1usize;
    let mut cursor = content_start;

    while cursor < html.len() {
        let next_open = open_re.find_at(html, cursor);
        let next_close = close_re.find_at(html, cursor)?;

        match next_open {
            Some(open) if open.start() < next_close.start() => {
                if !open.as_str().trim_end().ends_with("/>") {
                    depth += 1;
                }
                cursor = open.end();
            }
            _ => {
                depth -= 1;
                if depth == 0 {
                    return Some(&html[content_start..next_close.start()]);
                }
                cursor = next_close.end();
            }
        }
    }

    Some(&html[content_start..])
}

fn parse_label_value_pairs(html: &str) -> Vec<(String, String)> {
    let mut pairs = Vec::new();
    let mut pending_label: Option<String> = None;

    for caps in P_CLASS_RE.captures_iter(html) {
        let class_attr = &caps[1];
        let inner = &caps[2];
        let is_label = has_css_class(class_attr, "label");
        let is_value = has_css_class(class_attr, "label-value");

        if is_label {
            let label = normalize_label(&strip_html_to_plain_text(inner));
            pending_label = (!label.is_empty()).then_some(label);
        } else if is_value && let Some(label) = pending_label.take() {
            let value = strip_html_to_plain_text(inner);
            if !value.is_empty() {
                pairs.push((label, value));
            }
        }
    }

    pairs
}

fn has_css_class(class_attr: &str, target: &str) -> bool {
    class_attr
        .split_ascii_whitespace()
        .any(|token| token.eq_ignore_ascii_case(target))
}

fn normalize_label(raw: &str) -> String {
    raw.split_whitespace()
        .collect::<Vec<_>>()
        .join(" ")
        .trim_end_matches(':')
        .trim()
        .to_ascii_lowercase()
}

fn find_field<'a>(fields: &'a [(String, String)], candidates: &[&str]) -> Option<&'a str> {
    for candidate in candidates {
        if let Some((_, value)) = fields.iter().find(|(label, _)| label == candidate) {
            return Some(value.as_str());
        }
    }
    None
}

fn first_line(value: &str) -> Option<&str> {
    value.lines().map(str::trim).find(|line| !line.is_empty())
}

fn detect_transaction_type(subject_lower: &str, fields: &[(String, String)]) -> Result<TransactionType, ParseError> {
    let income_subject_hits = ["udah masuk", "sudah masuk", "dana masuk", "transfer masuk"];
    if income_subject_hits.iter().any(|kw| subject_lower.contains(*kw)) {
        return Ok(TransactionType::Income);
    }

    let expense_subject_hits = ["pembayaran", "qris berhasil", "transfer ke", "berhasil bayar"];
    if expense_subject_hits.iter().any(|kw| subject_lower.contains(*kw)) {
        return Ok(TransactionType::Expense);
    }

    let has = |label: &str| fields.iter().any(|(key, _)| key == label);
    if has("dikirim ke") && has("pengirim") {
        return Ok(TransactionType::Income);
    }

    if has("sumber dana") && (has("nominal bayar") || has("total bayar") || has("penerima")) {
        return Ok(TransactionType::Expense);
    }

    Err(ParseError::MissingTransactionType)
}

fn extract_account_identifier(tx_type: TransactionType, fields: &[(String, String)]) -> Result<String, ParseError> {
    let candidates = match tx_type {
        TransactionType::Expense => EXPENSE_ACCOUNT_LABELS,
        TransactionType::Income | TransactionType::Adjustment => INCOME_ACCOUNT_LABELS,
    };

    let raw = find_field(fields, candidates)
        .and_then(first_line)
        .ok_or(ParseError::MissingAccountIdentifier)?;

    if let Some(caps) = MASKED_DIGITS_RE.captures(raw) {
        return Ok(caps[1].to_owned());
    }

    Ok(raw.to_owned())
}

fn extract_description(
    tx_type: TransactionType,
    clean_subject: &str,
    combined_lower: &str,
    fields: &[(String, String)],
) -> String {
    let raw = match tx_type {
        TransactionType::Expense => {
            let recipient = find_field(fields, &["penerima", "merchant", "tujuan"]).and_then(first_line);
            let method = find_field(fields, &["metode pembayaran", "metode transaksi", "jenis transaksi"])
                .and_then(first_line)
                .or_else(|| combined_lower.contains("qris").then_some("QRIS"));

            match (method, recipient) {
                (Some(m), Some(r)) => format!("{m} - {r}"),
                (None, Some(r)) => r.to_owned(),
                _ => find_field(fields, &["catatan", "keterangan", "berita"])
                    .and_then(first_line)
                    .or_else(|| first_line(clean_subject))
                    .unwrap_or("Mutasi Superbank")
                    .to_owned(),
            }
        }
        TransactionType::Income | TransactionType::Adjustment => {
            if let Some(sender_name) = find_field(fields, &["pengirim"]).and_then(first_line) {
                format!("Transfer masuk dari {sender_name}")
            } else {
                find_field(fields, &["catatan", "keterangan", "berita"])
                    .and_then(first_line)
                    .or_else(|| first_line(clean_subject))
                    .unwrap_or("Mutasi Superbank")
                    .to_owned()
            }
        }
    };

    strip_html_to_plain_text(&raw)
}

fn extract_timestamp(fields: &[(String, String)], date_header: Option<&str>) -> Timestamp {
    if let Some(raw_date) = find_field(fields, DATE_LABELS)
        && let Ok(ts) = parse_wib_timestamp(raw_date)
    {
        return ts;
    }

    if let Some(header) = date_header
        && let Ok(ts) = parse_email_date_header(header)
    {
        return ts;
    }

    laravel::now().timestamp()
}

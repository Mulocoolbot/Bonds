use std::sync::LazyLock;

use laravel::str::Uuid;
use laravel::time::Timestamp;
use regex::Regex;
use sha2::{Digest, Sha256};

use crate::actions::ledger::MAX_MONETARY_AMOUNT;
use crate::models::TransactionType;
use crate::services::bank_parser::ParseError;

static SCRIPT_STYLE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?is)<(script|style)\b[^>]*>.*?</(script|style)>").expect("valid script regex"));
static BLOCK_TAG_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)</?(br|p|div|tr|li|h[1-6]|table|thead|tbody)\b[^>]*>").expect("valid block tag regex")
});
static ANY_TAG_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?s)<[^>]+>").expect("valid html tag regex"));
static UNCLOSED_TAG_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?s)<[^>]*$").expect("valid unclosed tag regex"));
static MULTI_SPACE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t\r]+").expect("valid whitespace regex"));

static SLASH_DATE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d{1,2})/(\d{1,2})/(\d{4})[,\s]+(\d{1,2}):(\d{2})(?::(\d{2}))?").expect("valid slash date regex")
});
static ISO_SPACE_DATE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(\d{4})-(\d{2})-(\d{2})[ T](\d{1,2}):(\d{2})(?::(\d{2}))?").expect("valid iso date regex")
});
static NAMED_DATE_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"(?i)(\d{1,2})\s+(jan(?:uari|uary)?|feb(?:ruari|ruary)?|mar(?:et|ch)?|apr(?:il)?|mei|may|jun(?:i|e)?|jul(?:i|y)?|agu(?:stus)?|aug(?:ust)?|sep(?:t(?:ember)?)?|okt(?:ober)?|oct(?:ober)?|nov(?:ember)?|des(?:ember)?|dec(?:ember)?)\s+(\d{4})[,\s]+(\d{1,2}):(\d{2})(?::(\d{2}))?",
    )
    .expect("valid named date regex")
});

const WIB_OFFSET_SECONDS: i64 = 7 * 3600;

pub fn strip_html_to_plain_text(input: &str) -> String {
    let once = strip_tags_once(input);
    let decoded = decode_entities(&once);
    // Strip a second time so double-encoded tags like &lt;script&gt; never survive.
    let twice = strip_tags_once(&decoded);
    let no_trailing_tag = UNCLOSED_TAG_RE.replace_all(&twice, "");

    no_trailing_tag
        .replace(['<', '>'], "")
        .lines()
        .map(|line| MULTI_SPACE_RE.replace_all(line.trim(), " ").into_owned())
        .filter(|line| !line.is_empty())
        .collect::<Vec<_>>()
        .join("\n")
}

fn strip_tags_once(input: &str) -> String {
    let no_scripts = SCRIPT_STYLE_RE.replace_all(input, " ");
    let with_newlines = BLOCK_TAG_RE.replace_all(&no_scripts, "\n");
    ANY_TAG_RE.replace_all(&with_newlines, " ").into_owned()
}

fn decode_entities(input: &str) -> String {
    input
        .replace("&nbsp;", " ")
        .replace("&amp;", "&")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&apos;", "'")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
}

// Parse Indonesian/international Rupiah strings directly into i64 without floats.
pub fn parse_rupiah_to_i64(raw: &str) -> Result<i64, ParseError> {
    let cleaned = raw
        .trim()
        .trim_start_matches(|c: char| !c.is_ascii_digit())
        .trim_end_matches(|c: char| !c.is_ascii_digit());

    if cleaned.is_empty() {
        return Err(ParseError::InvalidAmount(raw.to_owned()));
    }

    let integer_part = strip_fractional_suffix(cleaned);
    let digits: String = integer_part.chars().filter(|c| c.is_ascii_digit()).collect();

    if digits.len() != integer_part.chars().filter(|c| !matches!(c, '.' | ',')).count() {
        return Err(ParseError::InvalidAmount(raw.to_owned()));
    }

    let amount = digits
        .parse::<i64>()
        .map_err(|_| ParseError::InvalidAmount(raw.to_owned()))?;

    if amount <= 0 || amount > MAX_MONETARY_AMOUNT {
        return Err(ParseError::InvalidAmount(raw.to_owned()));
    }

    Ok(amount)
}

fn strip_fractional_suffix(value: &str) -> &str {
    if let Some((head, tail)) = value.rsplit_once(',')
        && tail.len() <= 2
        && tail.chars().all(|c| c.is_ascii_digit())
        && !head.is_empty()
    {
        return head;
    }

    if let Some((head, tail)) = value.rsplit_once('.')
        && tail.len() <= 2
        && tail.chars().all(|c| c.is_ascii_digit())
        && head.contains(',')
        && !head.is_empty()
    {
        return head;
    }

    value
}

pub fn parse_wib_timestamp(raw: &str) -> Result<Timestamp, ParseError> {
    let trimmed = raw.trim();

    if let Ok(ts) = trimmed.parse::<Timestamp>() {
        return Ok(ts);
    }

    if let Some(caps) = NAMED_DATE_RE.captures(trimmed) {
        let day: i64 = parse_cap(&caps, 1, raw)?;
        let month = parse_month(&caps[2]).ok_or_else(|| ParseError::InvalidTimestamp(raw.to_owned()))?;
        let year: i64 = parse_cap(&caps, 3, raw)?;
        let hour: i64 = parse_cap(&caps, 4, raw)?;
        let minute: i64 = parse_cap(&caps, 5, raw)?;
        let second: i64 = caps
            .get(6)
            .map(|m| m.as_str().parse::<i64>())
            .transpose()
            .map_err(|_| ParseError::InvalidTimestamp(raw.to_owned()))?
            .unwrap_or(0);
        return wib_components_to_utc(year, month, day, hour, minute, second, raw);
    }

    if let Some(caps) = SLASH_DATE_RE.captures(trimmed) {
        let day: i64 = parse_cap(&caps, 1, raw)?;
        let month: i64 = parse_cap(&caps, 2, raw)?;
        let year: i64 = parse_cap(&caps, 3, raw)?;
        let hour: i64 = parse_cap(&caps, 4, raw)?;
        let minute: i64 = parse_cap(&caps, 5, raw)?;
        let second: i64 = caps
            .get(6)
            .map(|m| m.as_str().parse::<i64>())
            .transpose()
            .map_err(|_| ParseError::InvalidTimestamp(raw.to_owned()))?
            .unwrap_or(0);
        return wib_components_to_utc(year, month, day, hour, minute, second, raw);
    }

    if let Some(caps) = ISO_SPACE_DATE_RE.captures(trimmed) {
        let year: i64 = parse_cap(&caps, 1, raw)?;
        let month: i64 = parse_cap(&caps, 2, raw)?;
        let day: i64 = parse_cap(&caps, 3, raw)?;
        let hour: i64 = parse_cap(&caps, 4, raw)?;
        let minute: i64 = parse_cap(&caps, 5, raw)?;
        let second: i64 = caps
            .get(6)
            .map(|m| m.as_str().parse::<i64>())
            .transpose()
            .map_err(|_| ParseError::InvalidTimestamp(raw.to_owned()))?
            .unwrap_or(0);
        return wib_components_to_utc(year, month, day, hour, minute, second, raw);
    }

    Err(ParseError::InvalidTimestamp(raw.to_owned()))
}

fn parse_cap(caps: &regex::Captures<'_>, index: usize, raw: &str) -> Result<i64, ParseError> {
    caps[index]
        .parse::<i64>()
        .map_err(|_| ParseError::InvalidTimestamp(raw.to_owned()))
}

fn parse_month(name: &str) -> Option<i64> {
    match name.to_ascii_lowercase().as_str() {
        "jan" | "januari" | "january" => Some(1),
        "feb" | "februari" | "february" => Some(2),
        "mar" | "maret" | "march" => Some(3),
        "apr" | "april" => Some(4),
        "mei" | "may" => Some(5),
        "jun" | "juni" | "june" => Some(6),
        "jul" | "juli" | "july" => Some(7),
        "agu" | "agustus" | "aug" | "august" => Some(8),
        "sep" | "sept" | "september" => Some(9),
        "okt" | "oktober" | "oct" | "october" => Some(10),
        "nov" | "november" => Some(11),
        "des" | "desember" | "dec" | "december" => Some(12),
        _ => None,
    }
}

// Convert civil date-time in WIB (UTC+7) to UTC Unix Timestamp using Hinnant's formula.
fn wib_components_to_utc(
    year: i64,
    month: i64,
    day: i64,
    hour: i64,
    minute: i64,
    second: i64,
    raw: &str,
) -> Result<Timestamp, ParseError> {
    if !(1..=12).contains(&month)
        || !(1..=31).contains(&day)
        || !(0..=23).contains(&hour)
        || !(0..=59).contains(&minute)
        || !(0..=59).contains(&second)
    {
        return Err(ParseError::InvalidTimestamp(raw.to_owned()));
    }

    let y = if month <= 2 { year - 1 } else { year };
    let era = y.div_euclid(400);
    let yoe = y - era * 400;
    let m = month + if month > 2 { -3 } else { 9 };
    let doy = (153 * m + 2) / 5 + day - 1;
    let doe = yoe * 365 + yoe / 4 - yoe / 100 + doy;
    let days = era * 146_097 + doe - 719_468;

    let unix_seconds = days * 86_400 + hour * 3_600 + minute * 60 + second - WIB_OFFSET_SECONDS;
    Timestamp::from_second(unix_seconds).map_err(|_| ParseError::InvalidTimestamp(raw.to_owned()))
}

pub fn fallback_external_ref(
    wallet_id: Uuid,
    transacted_at: Timestamp,
    amount: i64,
    tx_type: TransactionType,
    description: &str,
) -> String {
    let kind = match tx_type {
        TransactionType::Income => "income",
        TransactionType::Expense => "expense",
        TransactionType::Adjustment => "adjustment",
    };
    let normalized_desc = description.trim().to_ascii_lowercase();
    let payload = format!(
        "{wallet_id}|{}|{amount}|{kind}|{normalized_desc}",
        transacted_at.as_second()
    );
    format!("email:{}", hex::encode(Sha256::digest(payload.as_bytes())))
}

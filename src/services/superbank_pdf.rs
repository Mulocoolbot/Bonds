use std::collections::HashSet;
use std::panic::{AssertUnwindSafe, catch_unwind};
use std::sync::LazyLock;

use laravel::time::Timestamp;
use regex::Regex;

use crate::actions::ledger::MAX_MONETARY_AMOUNT;
use crate::models::TransactionType;
use crate::services::bank_parser::text::{civil_components_to_utc, parse_month, strip_html_to_plain_text};
use crate::support::DomainError;

const WIB_OFFSET_SECONDS: i64 = 7 * 3600;

const STANDALONE_PRODUCT_NAMES: &[&str] = &["ovo nabung", "kartu untung", "celengan", "deposito", "tabungan utama"];

const STANDALONE_PRODUCT_PREFIXES: &[&str] = &["ovo ", "saku ", "celengan", "deposito", "kartu untung"];

static PDF_TEXT_OP_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(([^()\\]*(?:\\.[^()\\]*)*)\)\s*Tj").expect("valid pdf Tj regex"));
static PDF_ARRAY_OP_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"\[(.*?)\]\s*TJ").expect("valid pdf TJ regex"));
static PDF_INNER_STRING_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\(([^()\\]*(?:\\.[^()\\]*)*)\)").expect("valid pdf inner regex"));

static MULTI_SPACE_RE: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"[ \t\r\u{00A0}]+").expect("valid space regex"));
static PERIOD_FULL_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(\d{1,2})\s+([A-Za-z]+)\s+(\d{4})\s*[-–—]\s*(\d{1,2})\s+([A-Za-z]+)\s+(\d{4})")
        .expect("valid full period regex")
});
static PERIOD_CROSS_MONTH_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(\d{1,2})\s+([A-Za-z]+)\s*[-–—]\s*(\d{1,2})\s+([A-Za-z]+)\s+(\d{4})")
        .expect("valid cross-month period regex")
});
static PERIOD_SAME_MONTH_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)(\d{1,2})\s*[-–—]\s*(\d{1,2})\s+([A-Za-z]+)\s+(\d{4})").expect("valid same-month period regex")
});
static FULL_DATE_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)(\d{1,2})\s+([A-Za-z]+)\s+(\d{4})").expect("valid full date regex"));
static SECTION_WITH_ACCOUNT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^(.+?)\s*[-–—]\s*(\d{6,20})$").expect("valid section regex"));
static ROW_DATE_START_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)^(\d{1,2})\s+([A-Za-z]+)(?:\s+(\d{4}))?(?:\s+(.*))?$").expect("valid row date start regex")
});
static TIME_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)\b(\d{1,2}):(\d{2})(?::(\d{2}))?(?:\s*(AM|PM))?\b").expect("valid time regex"));
static CURRENCY_TOKEN_RE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"(?i)([+-])?Rp\.?\s*(\d{1,3}(?:\.\d{3})*(?:,\d{1,2})?|\d+(?:,\d{1,2})?)")
        .expect("valid currency token regex")
});
static PAGE_NUMBER_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:halaman\s+)?\d+\s+(?:of|dari)\s+\d+$").expect("valid page number regex"));
static COPYRIGHT_RE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^(?:©|\(c\))\s*20\d{2}\b").expect("valid copyright regex"));

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct DetectedSection {
    pub name: String,
    pub account_number: Option<String>,
}

impl DetectedSection {
    pub fn last_four_digits(&self) -> Option<&str> {
        let number = self.account_number.as_deref()?;
        if number.len() >= 4 && number.bytes().all(|b| b.is_ascii_digit()) {
            Some(&number[number.len() - 4..])
        } else {
            None
        }
    }

    pub fn display_label(&self) -> String {
        match self.last_four_digits() {
            Some(last4) => format!("{} (****{last4})", self.name),
            None => self.name.clone(),
        }
    }

    pub fn matches_identifier(&self, identifier: &str) -> bool {
        let needle = identifier.trim();
        if needle.is_empty() {
            return false;
        }
        if self.name.eq_ignore_ascii_case(needle) {
            return true;
        }
        if let Some(number) = self.account_number.as_deref()
            && number == needle
        {
            return true;
        }
        needle.len() == 4 && needle.bytes().all(|b| b.is_ascii_digit()) && self.last_four_digits() == Some(needle)
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedPdfRow {
    pub section: String,
    pub transacted_at: Timestamp,
    pub tx_type: TransactionType,
    pub amount: i64,
    pub description: String,
    pub running_balance_raw: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ParsedSuperbankStatement {
    pub sections: Vec<DetectedSection>,
    pub matched_section: String,
    pub rows: Vec<ParsedPdfRow>,
    pub skipped_sub_rupiah: usize,
    pub skipped_count: usize,
}

#[derive(Clone, Copy, Debug)]
struct PeriodContext {
    start_month: i64,
    start_year: i64,
    end_year: i64,
}

impl PeriodContext {
    fn year_for_month(self, month: i64) -> i64 {
        if self.start_year < self.end_year && month >= self.start_month {
            self.start_year
        } else {
            self.end_year
        }
    }
}

#[derive(Default)]
struct SectionOutcome {
    rows: Vec<ParsedPdfRow>,
    skipped_sub_rupiah: usize,
    skipped_count: usize,
}

struct PendingRow {
    section: DetectedSection,
    lines: Vec<String>,
}

struct CurrencyToken {
    start: usize,
    sign: Option<char>,
    raw_token: String,
    number_part: String,
}

pub fn parse_superbank_pdf_bytes(
    bytes: &[u8],
    wallet_account_identifier: Option<&str>,
) -> Result<ParsedSuperbankStatement, DomainError> {
    let text = extract_pdf_text(bytes)?;
    parse_superbank_statement_text(&text, wallet_account_identifier)
}

pub fn extract_pdf_text(bytes: &[u8]) -> Result<String, DomainError> {
    if let Ok(Ok(pages)) = catch_unwind(AssertUnwindSafe(|| pdf_extract::extract_text_from_mem_by_pages(bytes))) {
        let joined = pages.join("\n");
        if !joined.trim().is_empty() {
            return Ok(joined);
        }
    }

    let fallback = extract_raw_pdf_streams(bytes);
    if !fallback.trim().is_empty() {
        return Ok(fallback);
    }

    Err(DomainError::InvalidImportFile(
        "File PDF tidak mengandung teks mutasi yang dapat dibaca.".to_owned(),
    ))
}

pub fn parse_superbank_statement_text(
    text: &str,
    wallet_account_identifier: Option<&str>,
) -> Result<ParsedSuperbankStatement, DomainError> {
    let lines = normalize_lines(text);
    if lines.is_empty() {
        return Err(DomainError::InvalidImportFile(
            "File PDF tidak mengandung teks mutasi yang dapat dibaca.".to_owned(),
        ));
    }

    let period = extract_period_context(&lines)?;
    let repeating_header = collect_repeating_header_lines(&lines);

    let mut sections: Vec<DetectedSection> = Vec::new();
    let mut section_outcomes: Vec<SectionOutcome> = Vec::new();
    let mut current_section: Option<usize> = None;
    let mut in_summary_table = false;
    let mut in_table = false;
    let mut pending_row: Option<PendingRow> = None;

    let mut idx = 0usize;
    while idx < lines.len() {
        let line = &lines[idx];

        if is_end_of_statement(line) {
            flush_pending_row(&mut pending_row, period, &sections, &mut section_outcomes);
            break;
        }

        if let Some(consumed) = match_summary_header(&lines, idx) {
            flush_pending_row(&mut pending_row, period, &sections, &mut section_outcomes);
            in_summary_table = true;
            in_table = false;
            idx += consumed;
            continue;
        }

        if in_summary_table {
            if line.to_ascii_lowercase().starts_with("total saldo") {
                in_summary_table = false;
                idx += 1;
                while idx < lines.len() && is_pure_amounts_or_dashes(&lines[idx]) {
                    idx += 1;
                }
                continue;
            }
            if match_table_header(&lines, idx).is_some()
                || detect_section_title(&lines, idx, &repeating_header).is_some()
            {
                in_summary_table = false;
            } else {
                idx += 1;
                continue;
            }
        }

        if let Some(consumed) = match_table_header(&lines, idx) {
            // Preserve current_section across mid-table page breaks where headers repeat without a new title.
            flush_pending_row(&mut pending_row, period, &sections, &mut section_outcomes);
            in_table = current_section.is_some();
            idx += consumed;
            continue;
        }

        if let Some(detected) = detect_section_title(&lines, idx, &repeating_header) {
            flush_pending_row(&mut pending_row, period, &sections, &mut section_outcomes);
            let sec_idx = register_section(&mut sections, &mut section_outcomes, detected);
            current_section = Some(sec_idx);
            in_table = false;
            idx += 1;
            continue;
        }

        if is_page_chrome(line, &repeating_header) {
            flush_pending_row(&mut pending_row, period, &sections, &mut section_outcomes);
            idx += 1;
            continue;
        }

        if !in_table {
            idx += 1;
            continue;
        }

        if is_subtotal_or_footer_line(line) {
            flush_pending_row(&mut pending_row, period, &sections, &mut section_outcomes);
            in_table = false;
            idx += 1;
            continue;
        }

        if is_pure_amounts_or_dashes(line) {
            let should_append = pending_row
                .as_ref()
                .is_some_and(|pending| count_currency_tokens(&pending.lines.join(" ")) < 2);
            if should_append {
                if let Some(pending) = pending_row.as_mut() {
                    pending.lines.push(line.clone());
                }
            } else {
                flush_pending_row(&mut pending_row, period, &sections, &mut section_outcomes);
                in_table = false;
            }
            idx += 1;
            continue;
        }

        if is_row_date_start(line) {
            flush_pending_row(&mut pending_row, period, &sections, &mut section_outcomes);
            if let Some(sec_idx) = current_section {
                pending_row = Some(PendingRow {
                    section: sections[sec_idx].clone(),
                    lines: vec![line.clone()],
                });
            }
            idx += 1;
            continue;
        }

        if let Some(pending) = pending_row.as_mut() {
            pending.lines.push(line.clone());
        }

        idx += 1;
    }

    flush_pending_row(&mut pending_row, period, &sections, &mut section_outcomes);

    if sections.is_empty() {
        return Err(DomainError::InvalidImportFile(
            "Tidak ditemukan section rekening/kantong Superbank pada file PDF.".to_owned(),
        ));
    }

    let identifier = wallet_account_identifier.map(str::trim).unwrap_or("");
    let matched_indices: Vec<usize> = sections
        .iter()
        .enumerate()
        .filter(|(_, section)| section.matches_identifier(identifier))
        .map(|(idx, _)| idx)
        .collect();

    if matched_indices.is_empty() {
        let detected = sections
            .iter()
            .map(DetectedSection::display_label)
            .collect::<Vec<_>>()
            .join(", ");
        let active_label = if identifier.is_empty() {
            "(belum diatur)".to_owned()
        } else {
            format!("'{identifier}'")
        };
        return Err(DomainError::InvalidImportFile(format!(
            "Tidak ada section yang cocok dengan account_identifier {active_label}. Section terdeteksi di PDF: {detected}."
        )));
    }

    let matched_section = sections[matched_indices[0]].name.clone();
    let mut rows = Vec::new();
    let mut skipped_sub_rupiah = 0usize;
    let mut skipped_count = 0usize;

    for sec_idx in matched_indices {
        let outcome = &mut section_outcomes[sec_idx];
        rows.append(&mut outcome.rows);
        skipped_sub_rupiah += outcome.skipped_sub_rupiah;
        skipped_count += outcome.skipped_count;
    }

    Ok(ParsedSuperbankStatement {
        sections,
        matched_section,
        rows,
        skipped_sub_rupiah,
        skipped_count,
    })
}

fn extract_raw_pdf_streams(bytes: &[u8]) -> String {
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

    lines.join("\n")
}

fn unescape_pdf_string(input: &str) -> String {
    let mut out = String::with_capacity(input.len());
    let mut chars = input.chars();
    while let Some(ch) = chars.next() {
        if ch == '\\' {
            match chars.next() {
                Some('(') => out.push('('),
                Some(')') => out.push(')'),
                Some('\\') => out.push('\\'),
                Some('n') => out.push('\n'),
                Some('r') => out.push('\r'),
                Some('t') => out.push('\t'),
                Some(other) => {
                    out.push('\\');
                    out.push(other);
                }
                None => out.push('\\'),
            }
        } else {
            out.push(ch);
        }
    }
    out
}

fn normalize_lines(text: &str) -> Vec<String> {
    text.replace('\r', "\n")
        .lines()
        .map(|line| MULTI_SPACE_RE.replace_all(line.trim(), " ").into_owned())
        .filter(|line| !line.is_empty())
        .collect()
}

fn extract_period_context(lines: &[String]) -> Result<PeriodContext, DomainError> {
    for (idx, line) in lines.iter().enumerate() {
        let lower = line.to_ascii_lowercase();
        if let Some(pos) = lower.find("periode") {
            let mut window = line[pos + "periode".len()..].trim().to_owned();
            for offset in 1..=2 {
                if let Some(next) = lines.get(idx + offset) {
                    if !window.is_empty() {
                        window.push(' ');
                    }
                    window.push_str(next);
                }
            }
            if let Some(ctx) = parse_period_range(&window) {
                return Ok(ctx);
            }
        }
    }

    for (idx, line) in lines.iter().enumerate() {
        if is_end_of_statement(line) {
            break;
        }
        if line.to_ascii_lowercase().contains("saldo awal") {
            let start = idx.saturating_sub(1);
            let end = (idx + 2).min(lines.len());
            for candidate in &lines[start..end] {
                if let Some(ctx) = parse_fallback_year(candidate) {
                    return Ok(ctx);
                }
            }
        }
    }

    Err(DomainError::InvalidImportFile(
        "Tidak dapat menemukan blok Periode atau tahun Saldo awal pada e-Statement PDF.".to_owned(),
    ))
}

fn parse_period_range(text: &str) -> Option<PeriodContext> {
    if let Some(caps) = PERIOD_FULL_RE.captures(text) {
        let start_month = parse_month(&caps[2])?;
        let start_year = caps[3].parse::<i64>().ok()?;
        let _end_month = parse_month(&caps[5])?;
        let end_year = caps[6].parse::<i64>().ok()?;
        return Some(PeriodContext {
            start_month,
            start_year,
            end_year,
        });
    }

    if let Some(caps) = PERIOD_CROSS_MONTH_RE.captures(text) {
        let start_month = parse_month(&caps[2])?;
        let _end_month = parse_month(&caps[4])?;
        let year = caps[5].parse::<i64>().ok()?;
        return Some(PeriodContext {
            start_month,
            start_year: year,
            end_year: year,
        });
    }

    if let Some(caps) = PERIOD_SAME_MONTH_RE.captures(text) {
        let month = parse_month(&caps[3])?;
        let year = caps[4].parse::<i64>().ok()?;
        return Some(PeriodContext {
            start_month: month,
            start_year: year,
            end_year: year,
        });
    }

    None
}

fn parse_fallback_year(line: &str) -> Option<PeriodContext> {
    let caps = FULL_DATE_RE.captures(line)?;
    let month = parse_month(&caps[2])?;
    let year = caps[3].parse::<i64>().ok()?;
    Some(PeriodContext {
        start_month: month,
        start_year: year,
        end_year: year,
    })
}

fn collect_repeating_header_lines(lines: &[String]) -> HashSet<String> {
    let mut header = HashSet::new();
    for (idx, line) in lines.iter().enumerate() {
        if is_end_of_statement(line)
            || match_summary_header(lines, idx).is_some()
            || match_table_header(lines, idx).is_some()
            || parse_section_candidate(line).is_some()
        {
            break;
        }
        let lower = line.to_ascii_lowercase();
        if !lower.starts_with("periode") && parse_period_range(line).is_none() {
            header.insert(lower);
        }
    }
    header
}

fn is_end_of_statement(line: &str) -> bool {
    let normalized = line.trim().trim_end_matches(':').trim().to_ascii_lowercase();
    normalized == "catatan" || normalized == "ringkasan pajak" || normalized.starts_with("ringkasan pajak ")
}

fn is_page_chrome(line: &str, repeating_header: &HashSet<String>) -> bool {
    let lower = line.trim().to_ascii_lowercase();
    if repeating_header.contains(&lower) {
        return true;
    }
    if PAGE_NUMBER_RE.is_match(&lower) || COPYRIGHT_RE.is_match(&lower) {
        return true;
    }
    if lower.starts_with("periode") || parse_period_range(line).is_some() {
        return true;
    }
    const CHROME_MARKERS: &[&str] = &[
        "pt super bank indonesia",
        "revenue tower",
        "district 8",
        "scbd lot",
        "no. npwp",
        "no npwp",
        "npwp:",
        "e-statement",
        "laporan bulanan",
        "super care",
        "superbank.id",
        "berizin dan diawasi",
    ];
    CHROME_MARKERS.iter().any(|marker| lower.contains(*marker))
}

fn match_summary_header(lines: &[String], start: usize) -> Option<usize> {
    let mut combined = String::new();
    for offset in 0..5 {
        let line = lines.get(start + offset)?;
        if !combined.is_empty() {
            combined.push(' ');
        }
        combined.push_str(line);
        let lower = combined.to_ascii_lowercase();
        if lower.contains("asset")
            && lower.contains("saldo awal")
            && lower.contains("uang keluar")
            && lower.contains("uang masuk")
            && lower.contains("saldo akhir")
        {
            return Some(offset + 1);
        }
        if offset == 0 && !lower.contains("asset") {
            return None;
        }
    }
    None
}

fn match_table_header(lines: &[String], start: usize) -> Option<usize> {
    let mut combined = String::new();
    for offset in 0..5 {
        let line = lines.get(start + offset)?;
        if !combined.is_empty() {
            combined.push(' ');
        }
        combined.push_str(line);
        let lower = combined.to_ascii_lowercase();
        if lower.contains("tanggal")
            && lower.contains("deskripsi")
            && lower.contains("uang keluar")
            && lower.contains("uang masuk")
            && lower.contains("saldo")
        {
            return Some(offset + 1);
        }
        if offset == 0 && !lower.contains("tanggal") {
            return None;
        }
    }
    None
}

fn parse_section_candidate(line: &str) -> Option<DetectedSection> {
    let trimmed = line.trim();
    if trimmed.is_empty() || trimmed.len() > 80 {
        return None;
    }

    if let Some(caps) = SECTION_WITH_ACCOUNT_RE.captures(trimmed) {
        let name = caps[1].trim().to_owned();
        let account = caps[2].trim().to_owned();
        if !name.is_empty()
            && !name.to_ascii_lowercase().starts_with("periode")
            && parse_period_range(trimmed).is_none()
        {
            return Some(DetectedSection {
                name,
                account_number: Some(account),
            });
        }
    }

    let lower = trimmed.to_ascii_lowercase();
    if STANDALONE_PRODUCT_NAMES.contains(&lower.as_str())
        || (STANDALONE_PRODUCT_PREFIXES.iter().any(|p| lower.starts_with(*p))
            && !lower.contains("rp")
            && !is_row_date_start(trimmed))
    {
        return Some(DetectedSection {
            name: trimmed.to_owned(),
            account_number: None,
        });
    }

    None
}

fn detect_section_title(lines: &[String], idx: usize, repeating_header: &HashSet<String>) -> Option<DetectedSection> {
    let line = &lines[idx];
    if is_page_chrome(line, repeating_header) || is_end_of_statement(line) {
        return None;
    }

    let candidate = parse_section_candidate(line)?;
    if next_non_chrome_is_table_header(lines, idx + 1, repeating_header) {
        Some(candidate)
    } else {
        None
    }
}

fn next_non_chrome_is_table_header(lines: &[String], start: usize, repeating_header: &HashSet<String>) -> bool {
    let mut idx = start;
    while idx < lines.len() {
        let line = &lines[idx];
        if is_end_of_statement(line) {
            return false;
        }
        if match_table_header(lines, idx).is_some() {
            return true;
        }
        if is_page_chrome(line, repeating_header) {
            idx += 1;
            continue;
        }
        return false;
    }
    false
}

fn register_section(
    sections: &mut Vec<DetectedSection>,
    outcomes: &mut Vec<SectionOutcome>,
    detected: DetectedSection,
) -> usize {
    if let Some(existing) = sections
        .iter()
        .position(|s| s.name.eq_ignore_ascii_case(&detected.name) && s.account_number == detected.account_number)
    {
        return existing;
    }
    sections.push(detected);
    outcomes.push(SectionOutcome::default());
    sections.len() - 1
}

fn is_row_date_start(line: &str) -> bool {
    let Some(caps) = ROW_DATE_START_RE.captures(line.trim()) else {
        return false;
    };
    let Ok(day) = caps[1].parse::<i64>() else {
        return false;
    };
    (1..=31).contains(&day) && parse_month(&caps[2]).is_some()
}

fn is_subtotal_or_footer_line(line: &str) -> bool {
    let lower = line.trim().to_ascii_lowercase();
    lower.starts_with("total ") || lower.starts_with("total:") || lower == "total" || lower.starts_with("subtotal")
}

fn is_pure_amounts_or_dashes(line: &str) -> bool {
    let without_tokens = CURRENCY_TOKEN_RE.replace_all(line, " ");
    let remainder = without_tokens.trim();
    !remainder.is_empty()
        && remainder
            .chars()
            .all(|c| c.is_whitespace() || matches!(c, '-' | '–' | '—'))
        || (remainder.is_empty() && CURRENCY_TOKEN_RE.is_match(line))
}

fn count_currency_tokens(text: &str) -> usize {
    CURRENCY_TOKEN_RE.find_iter(text).count()
}

fn flush_pending_row(
    pending_row: &mut Option<PendingRow>,
    period: PeriodContext,
    sections: &[DetectedSection],
    outcomes: &mut [SectionOutcome],
) {
    let Some(pending) = pending_row.take() else {
        return;
    };
    let Some(sec_idx) = sections
        .iter()
        .position(|s| s.name == pending.section.name && s.account_number == pending.section.account_number)
    else {
        return;
    };
    let outcome = &mut outcomes[sec_idx];

    match parse_buffered_row(&pending.section.name, &pending.lines, period) {
        RowParseResult::Parsed(row) => outcome.rows.push(row),
        RowParseResult::Ignored => {}
        RowParseResult::SkippedSubRupiah => outcome.skipped_sub_rupiah += 1,
        RowParseResult::SkippedInvalid => outcome.skipped_count += 1,
    }
}

enum RowParseResult {
    Parsed(ParsedPdfRow),
    Ignored,
    SkippedSubRupiah,
    SkippedInvalid,
}

fn parse_buffered_row(section_name: &str, lines: &[String], period: PeriodContext) -> RowParseResult {
    let joined = lines.join(" ");
    let joined_lower = joined.to_ascii_lowercase();
    if joined_lower.contains("saldo awal") {
        return RowParseResult::Ignored;
    }

    let Some(date_caps) = ROW_DATE_START_RE.captures(lines[0].trim()) else {
        return RowParseResult::Ignored;
    };
    let Ok(day) = date_caps[1].parse::<i64>() else {
        return RowParseResult::SkippedInvalid;
    };
    let Some(month) = parse_month(&date_caps[2]) else {
        return RowParseResult::Ignored;
    };
    let year = date_caps
        .get(3)
        .and_then(|m| m.as_str().parse::<i64>().ok())
        .unwrap_or_else(|| period.year_for_month(month));

    let after_date = if let Some(rest) = date_caps.get(4) {
        let mut parts = vec![rest.as_str()];
        for extra in &lines[1..] {
            parts.push(extra.as_str());
        }
        parts.join(" ")
    } else {
        lines[1..].join(" ")
    };

    let (hour, minute, second, after_datetime) = match parse_leading_time(&after_date) {
        Some(parsed) => parsed,
        None => (0, 0, 0, after_date.as_str()),
    };

    let Ok(transacted_at) =
        civil_components_to_utc(year, month, day, hour, minute, second, WIB_OFFSET_SECONDS, &joined)
    else {
        return RowParseResult::SkippedInvalid;
    };

    let tokens = extract_currency_tokens(after_datetime);
    if tokens.is_empty() {
        return RowParseResult::Ignored;
    }

    let (tx_type, amount, running_balance_raw, desc_end) = match resolve_transaction_columns(after_datetime, &tokens) {
        Some(resolved) => resolved,
        None => return RowParseResult::SkippedInvalid,
    };

    let raw_desc = after_datetime[..desc_end]
        .trim()
        .trim_end_matches(['-', '–', '—'])
        .trim();
    let description = strip_html_to_plain_text(raw_desc);
    if description.is_empty() {
        return RowParseResult::Ignored;
    }

    // Skip sub-Rupiah postings (e.g. +Rp0,60 interest) since ledger amounts are whole-Rupiah i64.
    if amount == 0 {
        return RowParseResult::SkippedSubRupiah;
    }

    RowParseResult::Parsed(ParsedPdfRow {
        section: section_name.to_owned(),
        transacted_at,
        tx_type,
        amount,
        description,
        running_balance_raw,
    })
}

fn parse_leading_time(text: &str) -> Option<(i64, i64, i64, &str)> {
    let trimmed = text.trim_start();
    let caps = TIME_RE.captures(trimmed)?;
    let m = caps.get(0)?;
    if m.start() != 0 {
        return None;
    }

    let raw_hour = caps[1].parse::<i64>().ok()?;
    let minute = caps[2].parse::<i64>().ok()?;
    let second = caps.get(3).and_then(|s| s.as_str().parse::<i64>().ok()).unwrap_or(0);

    let hour = match caps.get(4).map(|s| s.as_str().to_ascii_uppercase()).as_deref() {
        Some("AM") => {
            if !(1..=12).contains(&raw_hour) {
                return None;
            }
            if raw_hour == 12 { 0 } else { raw_hour }
        }
        Some("PM") => {
            if !(1..=12).contains(&raw_hour) {
                return None;
            }
            if raw_hour == 12 { 12 } else { raw_hour + 12 }
        }
        _ => {
            if !(0..=23).contains(&raw_hour) {
                return None;
            }
            raw_hour
        }
    };

    Some((hour, minute, second, trimmed[m.end()..].trim_start()))
}

fn extract_currency_tokens(text: &str) -> Vec<CurrencyToken> {
    CURRENCY_TOKEN_RE
        .captures_iter(text)
        .filter_map(|caps| {
            let whole = caps.get(0)?;
            let sign = caps.get(1).and_then(|m| m.as_str().chars().next());
            Some(CurrencyToken {
                start: whole.start(),
                sign,
                raw_token: whole.as_str().trim().to_owned(),
                number_part: caps[2].to_owned(),
            })
        })
        .collect()
}

fn resolve_transaction_columns(text: &str, tokens: &[CurrencyToken]) -> Option<(TransactionType, i64, String, usize)> {
    match tokens.len() {
        2 => {
            let tx = &tokens[0];
            let bal = &tokens[1];
            let amount = parse_rupiah_integer_allow_zero(&tx.number_part)?;
            let tx_type = match tx.sign {
                Some('+') => TransactionType::Income,
                Some('-') => TransactionType::Expense,
                _ => {
                    let prefix = text[..tx.start].trim_end();
                    if has_standalone_dash_column(prefix) {
                        TransactionType::Income
                    } else {
                        TransactionType::Expense
                    }
                }
            };
            Some((tx_type, amount, bal.raw_token.clone(), tx.start))
        }
        len if len >= 3 => {
            let out_tok = &tokens[len - 3];
            let in_tok = &tokens[len - 2];
            let bal_tok = &tokens[len - 1];
            let out_amt = parse_rupiah_integer_allow_zero(&out_tok.number_part)?;
            let in_amt = parse_rupiah_integer_allow_zero(&in_tok.number_part)?;

            let (tx_type, amount) = if in_amt > 0 || (in_tok.sign == Some('+') && out_amt == 0) {
                (TransactionType::Income, in_amt)
            } else if out_amt > 0 || out_tok.sign == Some('-') {
                (TransactionType::Expense, out_amt)
            } else {
                (TransactionType::Income, 0)
            };
            Some((tx_type, amount, bal_tok.raw_token.clone(), out_tok.start))
        }
        1 => {
            let tx = &tokens[0];
            let amount = parse_rupiah_integer_allow_zero(&tx.number_part)?;
            let tx_type = match tx.sign {
                Some('+') => TransactionType::Income,
                _ => TransactionType::Expense,
            };
            Some((tx_type, amount, String::new(), tx.start))
        }
        _ => None,
    }
}

fn has_standalone_dash_column(prefix: &str) -> bool {
    matches!(prefix.split_whitespace().last(), Some("-" | "–" | "—"))
}

fn parse_rupiah_integer_allow_zero(raw: &str) -> Option<i64> {
    let trimmed = raw.trim();
    let integer_part = match trimmed.rsplit_once(',') {
        Some((head, tail)) if tail.len() <= 2 && tail.chars().all(|c| c.is_ascii_digit()) => head,
        Some(_) => return None,
        None => trimmed,
    };

    if integer_part.is_empty() {
        return None;
    }

    let digits: String = integer_part.chars().filter(|c| c.is_ascii_digit()).collect();
    let non_sep_len = integer_part.chars().filter(|c| *c != '.').count();
    if digits.len() != non_sep_len {
        return None;
    }

    let value = digits.parse::<i64>().ok()?;
    if !(0..=MAX_MONETARY_AMOUNT).contains(&value) {
        return None;
    }
    Some(value)
}

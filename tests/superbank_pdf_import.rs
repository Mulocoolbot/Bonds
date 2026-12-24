use app::models::{TransactionType, User};
use app::services::superbank_pdf::{extract_pdf_text, parse_superbank_statement_text};
use laravel::db;
use laravel::http::client::Attachment;
use laravel::str::Uuid;
use laravel::testing::prelude::*;

const ESTATEMENT_4PAGES: &str = include_str!("fixtures/superbank/estatement_4pages.txt");

fn escape_pdf_text(line: &str) -> String {
    let mut out = String::with_capacity(line.len());
    for ch in line.chars() {
        match ch {
            '\\' => out.push_str("\\\\"),
            '(' => out.push_str("\\("),
            ')' => out.push_str("\\)"),
            '©' => out.push_str("(c)"),
            c if c.is_ascii() => out.push(c),
            _ => out.push(' '),
        }
    }
    out
}

fn build_synthetic_pdf(pages: &[Vec<String>]) -> Vec<u8> {
    let mut pdf = Vec::from(b"%PDF-1.4\n".as_slice());
    let mut offsets = vec![0usize];

    let font_obj_id = 3 + pages.len() * 2;
    let page_kids: Vec<String> = (0..pages.len()).map(|i| format!("{} 0 R", 3 + i * 2)).collect();

    let push_obj = |buf: &mut Vec<u8>, offs: &mut Vec<usize>, id: usize, body: &[u8]| {
        offs.push(buf.len());
        buf.extend_from_slice(format!("{id} 0 obj\n").as_bytes());
        buf.extend_from_slice(body);
        buf.extend_from_slice(b"\nendobj\n");
    };

    push_obj(&mut pdf, &mut offsets, 1, b"<< /Type /Catalog /Pages 2 0 R >>");
    push_obj(
        &mut pdf,
        &mut offsets,
        2,
        format!(
            "<< /Type /Pages /Kids [{}] /Count {} >>",
            page_kids.join(" "),
            pages.len()
        )
        .as_bytes(),
    );

    for (idx, lines) in pages.iter().enumerate() {
        let page_id = 3 + idx * 2;
        let stream_id = page_id + 1;
        let mut content = String::from("BT\n/F1 10 Tf\n40 760 Td\n12 TL\n");
        for line in lines {
            content.push('(');
            content.push_str(&escape_pdf_text(line));
            content.push_str(") Tj T*\n");
        }
        content.push_str("ET\n");

        push_obj(
            &mut pdf,
            &mut offsets,
            page_id,
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 612 792] /Resources << /Font << /F1 {font_obj_id} 0 R >> >> /Contents {stream_id} 0 R >>"
            )
            .as_bytes(),
        );
        push_obj(
            &mut pdf,
            &mut offsets,
            stream_id,
            format!("<< /Length {} >>\nstream\n{}endstream", content.len(), content).as_bytes(),
        );
    }

    push_obj(
        &mut pdf,
        &mut offsets,
        font_obj_id,
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica >>",
    );

    let xref_offset = pdf.len();
    pdf.extend_from_slice(format!("xref\n0 {}\n0000000000 65535 f \n", offsets.len()).as_bytes());
    for offset in offsets.iter().skip(1) {
        pdf.extend_from_slice(format!("{offset:010} 00000 n \n").as_bytes());
    }
    pdf.extend_from_slice(
        format!(
            "trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{xref_offset}\n%%EOF\n",
            offsets.len()
        )
        .as_bytes(),
    );
    pdf
}

fn split_fixture_into_pages(text: &str) -> Vec<Vec<String>> {
    let mut pages = Vec::new();
    let mut current = Vec::new();
    for line in text.lines() {
        let trimmed = line.trim();
        if trimmed.is_empty() {
            continue;
        }
        current.push(trimmed.to_owned());
        if trimmed.ends_with(" of 4") {
            pages.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        pages.push(current);
    }
    pages
}

async fn create_wallet(app: &Application, owner: &User, name: &str, identifier: Option<&str>, initial: i64) -> Uuid {
    let res = app
        .post("/wallets")
        .acting_as(owner)
        .json(json!({
            "name": name,
            "initial_balance": initial,
            "account_identifier": identifier,
        }))
        .await;
    res.assert_created();
    res.json()["id"].as_str().unwrap().parse().unwrap()
}

#[test]
fn parses_multi_section_page_breaks_sub_rupiah_and_ignores_footer_pages() {
    // Tabungan Utama matched by name; skips +Rp0,01 sub-Rupiah interest and Saldo awal.
    let utama = parse_superbank_statement_text(ESTATEMENT_4PAGES, Some("Tabungan Utama")).unwrap();
    assert_eq!(utama.matched_section, "Tabungan Utama");
    assert_eq!(utama.skipped_sub_rupiah, 1);
    assert_eq!(utama.rows.len(), 2);
    assert_eq!(utama.rows[0].tx_type, TransactionType::Income);
    assert_eq!(utama.rows[0].amount, 1_250_000);
    assert_eq!(utama.rows[0].transacted_at.to_string(), "2026-11-05T02:15:00Z");
    assert_eq!(utama.rows[0].description, "Transfer dari Andi Wijaya");
    assert_eq!(utama.rows[0].running_balance_raw, "Rp6.250.000,00");
    assert_eq!(utama.rows[1].tx_type, TransactionType::Expense);
    assert_eq!(utama.rows[1].amount, 75_000);
    assert_eq!(utama.rows[1].transacted_at.to_string(), "2026-11-12T07:30:00Z");

    // Saku Savings matched by last 4 digits (8005); skips +Rp0,60 interest.
    let savings = parse_superbank_statement_text(ESTATEMENT_4PAGES, Some("8005")).unwrap();
    assert_eq!(savings.matched_section, "Saku Savings");
    assert_eq!(savings.skipped_sub_rupiah, 1);
    assert_eq!(savings.rows.len(), 1);
    assert_eq!(savings.rows[0].tx_type, TransactionType::Income);
    assert_eq!(savings.rows[0].amount, 300_000);
    assert_eq!(savings.rows[0].transacted_at.to_string(), "2026-11-29T08:14:00Z");

    // Saku Investment spans page 1 -> page 2 mid-table page break.
    let investment = parse_superbank_statement_text(ESTATEMENT_4PAGES, Some("saku investment")).unwrap();
    assert_eq!(investment.matched_section, "Saku Investment");
    assert_eq!(investment.rows.len(), 2);
    assert_eq!(investment.rows[0].amount, 200_000);
    assert_eq!(investment.rows[0].tx_type, TransactionType::Expense);
    assert_eq!(investment.rows[0].transacted_at.to_string(), "2026-11-10T03:00:00Z");
    assert_eq!(investment.rows[1].amount, 50_000);
    assert_eq!(investment.rows[1].tx_type, TransactionType::Income);
    assert_eq!(investment.rows[1].transacted_at.to_string(), "2026-11-15T09:45:00Z");

    // Standalone product section without account number.
    let ovo = parse_superbank_statement_text(ESTATEMENT_4PAGES, Some("OVO Nabung")).unwrap();
    assert_eq!(ovo.rows.len(), 1);
    assert_eq!(ovo.rows[0].amount, 15_000);
    assert_eq!(ovo.rows[0].transacted_at.to_string(), "2026-11-18T01:05:00Z");

    // Saku Rewards title at bottom of page 2 with table starting on page 3; skips +Rp0,60.
    let rewards = parse_superbank_statement_text(ESTATEMENT_4PAGES, Some("8009")).unwrap();
    assert_eq!(rewards.matched_section, "Saku Rewards");
    assert_eq!(rewards.skipped_sub_rupiah, 1);
    assert_eq!(rewards.rows.len(), 1);
    assert_eq!(rewards.rows[0].amount, 10_000);
    assert_eq!(rewards.rows[0].transacted_at.to_string(), "2026-11-20T05:05:00Z");

    // Ensure decoy lines in Catatan / Ringkasan Pajak never leak into any section.
    for section_id in ["5678", "8005", "8007", "OVO Nabung", "8009"] {
        let parsed = parse_superbank_statement_text(ESTATEMENT_4PAGES, Some(section_id)).unwrap();
        assert!(parsed.rows.iter().all(|r| r.amount != 9_999_999 && r.amount != 123_456));
    }
}

#[test]
fn handles_cross_year_period_saldo_awal_fallback_and_bilingual_months() {
    let cross_year = "\
PT Super Bank Indonesia Tbk
Budi Santoso
Periode
15 Des 2025 - 14 Jan 2026
Tabungan Utama - 000012345678
Tanggal Deskripsi Uang Keluar Uang Masuk Saldo
15 Des 2025 Saldo awal Rp1.000.000,00
20 Des
09:00 AM
Bonus Akhir Tahun +Rp500.000,00 Rp1.500.000,00
5 Jan
12:05 AM
Kopi Pagi -Rp25.000,00 Rp1.475.000,00
10 May
11:30 PM
Penyesuaian Mei - Rp10.000,00 Rp1.485.000,00
12 Agu
08:00
Tagihan Agu -Rp15.000,00 Rp1.470.000,00
14 Okt
13:45
Transfer Okt +Rp20.000,00 Rp1.490.000,00
";
    let parsed = parse_superbank_statement_text(cross_year, Some("5678")).unwrap();
    assert_eq!(parsed.rows.len(), 5);
    assert_eq!(parsed.rows[0].transacted_at.to_string(), "2025-12-20T02:00:00Z");
    assert_eq!(parsed.rows[1].transacted_at.to_string(), "2026-01-04T17:05:00Z");
    assert_eq!(parsed.rows[2].transacted_at.to_string(), "2026-05-10T16:30:00Z");
    assert_eq!(parsed.rows[2].tx_type, TransactionType::Income);
    assert_eq!(parsed.rows[3].transacted_at.to_string(), "2026-08-12T01:00:00Z");
    assert_eq!(parsed.rows[4].transacted_at.to_string(), "2026-10-14T06:45:00Z");

    let fallback_year = "\
Tabungan Utama - 000012345678
Tanggal Deskripsi Uang Keluar Uang Masuk Saldo
1 Nov 2026 Saldo awal Rp500.000,00
2 Nov
07:00
Sarapan -Rp30.000,00 Rp470.000,00
";
    let fallback_parsed = parse_superbank_statement_text(fallback_year, Some("5678")).unwrap();
    assert_eq!(fallback_parsed.rows.len(), 1);
    assert_eq!(
        fallback_parsed.rows[0].transacted_at.to_string(),
        "2026-11-02T00:00:00Z"
    );
}

#[test]
fn reports_all_detected_sections_when_identifier_does_not_match() {
    let err = parse_superbank_statement_text(ESTATEMENT_4PAGES, Some("9999")).unwrap_err();
    let message = err.to_string();
    for expected in [
        "Tabungan Utama (****5678)",
        "Saku Savings (****8005)",
        "Saku Investment (****8007)",
        "OVO Nabung",
        "Saku Rewards (****8009)",
    ] {
        assert!(message.contains(expected), "missing '{expected}' in '{message}'");
    }

    let missing_id = parse_superbank_statement_text(ESTATEMENT_4PAGES, None).unwrap_err();
    assert!(missing_id.to_string().contains("belum diatur"));
}

#[laravel::test]
async fn pdf_import_endpoint_filters_sections_skips_sub_rupiah_and_deduplicates(
    app: Application,
) -> laravel::Result<()> {
    let owner = User::factory().create().await?;
    let utama_wallet = create_wallet(&app, &owner, "Utama", Some("5678"), 5_000_000).await;
    let savings_wallet = create_wallet(&app, &owner, "Savings", Some("Saku Savings"), 2_000_000).await;
    let mismatch_wallet = create_wallet(&app, &owner, "Lainnya", Some("9999"), 0).await;

    let pages = split_fixture_into_pages(ESTATEMENT_4PAGES);
    assert_eq!(pages.len(), 4);
    let pdf_bytes = build_synthetic_pdf(&pages);
    let extracted = extract_pdf_text(&pdf_bytes)?;
    assert!(extracted.contains("Saku Investment - 000012345678007"));

    // Preview Tabungan Utama.
    let preview = app
        .post(format!("/wallets/{utama_wallet}/transactions/import"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .attach(
            "file",
            Attachment::from_data(pdf_bytes.clone(), "superbank-nov-2026.pdf"),
        )
        .form([("mode", "preview")])
        .await;
    preview
        .assert_ok()
        .assert_json_path("mode", "preview")
        .assert_json_path("matched_section", "Tabungan Utama")
        .assert_json_path("imported_count", 0)
        .assert_json_path("skipped_sub_rupiah", 1);
    assert_eq!(preview.json()["rows"].as_array().unwrap().len(), 2);

    // Commit Tabungan Utama and verify deterministic superbank-pdf:<sha256> external_ref.
    let commit = app
        .post(format!("/wallets/{utama_wallet}/transactions/import"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .attach(
            "file",
            Attachment::from_data(pdf_bytes.clone(), "superbank-nov-2026.pdf"),
        )
        .form([("mode", "commit")])
        .await;
    commit
        .assert_ok()
        .assert_json_path("imported_count", 2)
        .assert_json_path("duplicate_count", 0)
        .assert_json_path("skipped_sub_rupiah", 1);

    let refs: Vec<String> = db::query!("SELECT external_ref FROM transactions WHERE wallet_id = {utama_wallet}")
        .select_as::<String>()
        .await?;
    assert_eq!(refs.len(), 2);
    for external_ref in &refs {
        assert!(external_ref.starts_with("superbank-pdf:"));
        assert_eq!(external_ref.len(), "superbank-pdf:".len() + 64);
    }

    // Re-importing the exact same PDF is idempotent.
    let recommit = app
        .post(format!("/wallets/{utama_wallet}/transactions/import"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .attach(
            "file",
            Attachment::from_data(pdf_bytes.clone(), "superbank-nov-2026.pdf"),
        )
        .form([("mode", "commit")])
        .await;
    recommit
        .assert_ok()
        .assert_json_path("imported_count", 0)
        .assert_json_path("duplicate_count", 2);

    // 5,000,000 + 1,250,000 - 75,000 = 6,175,000
    let utama_ledger = app
        .get(format!("/wallets/{utama_wallet}/transactions?range=MAX&type=all"))
        .acting_as(&owner)
        .await;
    utama_ledger.assert_ok();
    assert_eq!(utama_ledger.json()["summary"]["current_balance"], 6_175_000_i64);

    // Importing same PDF into Saku Savings wallet only imports Saku Savings rows.
    let savings_commit = app
        .post(format!("/wallets/{savings_wallet}/transactions/import"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .attach(
            "file",
            Attachment::from_data(pdf_bytes.clone(), "superbank-nov-2026.pdf"),
        )
        .form([("mode", "commit")])
        .await;
    savings_commit
        .assert_ok()
        .assert_json_path("matched_section", "Saku Savings")
        .assert_json_path("imported_count", 1)
        .assert_json_path("skipped_sub_rupiah", 1);

    let savings_ledger = app
        .get(format!("/wallets/{savings_wallet}/transactions?range=MAX&type=all"))
        .acting_as(&owner)
        .await;
    savings_ledger.assert_ok();
    assert_eq!(savings_ledger.json()["summary"]["current_balance"], 2_300_000_i64);

    // Unmatched account_identifier returns 422 listing detected sections.
    let mismatch = app
        .post(format!("/wallets/{mismatch_wallet}/transactions/import"))
        .acting_as(&owner)
        .header("accept", "application/json")
        .attach("file", Attachment::from_data(pdf_bytes, "superbank-nov-2026.pdf"))
        .form([("mode", "preview")])
        .await;
    mismatch.assert_unprocessable();
    let msg = mismatch.json()["message"].as_str().unwrap_or("").to_owned();
    assert!(msg.contains("Tabungan Utama"));
    assert!(msg.contains("Saku Savings"));
    assert!(msg.contains("Saku Investment"));
    assert!(msg.contains("OVO Nabung"));
    assert!(msg.contains("Saku Rewards"));

    Ok(())
}

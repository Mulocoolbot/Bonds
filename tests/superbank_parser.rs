use app::models::TransactionType;
use app::services::bank_parser::text::{
    parse_email_date_header, parse_rupiah_to_i64, parse_wib_timestamp, strip_html_to_plain_text,
};
use app::services::bank_parser::{BankEmailParser, ParseError, SuperbankParser};

const LOGIN_ACTIVITY_HTML: &str = include_str!("fixtures/superbank/login_activity.html");
const NEW_DEVICE_LOGIN_HTML: &str = include_str!("fixtures/superbank/new_device_login.html");
const QRIS_PAYMENT_HTML: &str = include_str!("fixtures/superbank/qris_payment.html");
const INCOMING_TRANSFER_HTML: &str = include_str!("fixtures/superbank/incoming_transfer.html");

#[test]
fn parses_indonesian_rupiah_formats_as_exact_i64() {
    assert_eq!(parse_rupiah_to_i64("Rp78.000,00").unwrap(), 78_000);
    assert_eq!(parse_rupiah_to_i64("Rp50.000,00").unwrap(), 50_000);
    assert_eq!(parse_rupiah_to_i64("Rp150.000").unwrap(), 150_000);
    assert_eq!(parse_rupiah_to_i64("Rp 1.250.000,00").unwrap(), 1_250_000);
    assert_eq!(parse_rupiah_to_i64("Rp. 2.500.000,-").unwrap(), 2_500_000);
    assert_eq!(parse_rupiah_to_i64("IDR 50.000").unwrap(), 50_000);
    assert_eq!(parse_rupiah_to_i64("1,250,000.00").unwrap(), 1_250_000);
    assert!(parse_rupiah_to_i64("Rp 0").is_err());
    assert!(parse_rupiah_to_i64("gratis").is_err());
}

#[test]
fn converts_indonesian_months_and_timezones_to_utc() {
    let cases = [
        ("10 Jan 2026, 08:00 WIB", "2026-01-10T01:00:00Z"),
        ("10 Feb 2026, 08:00 WIB", "2026-02-10T01:00:00Z"),
        ("10 Mar 2026, 08:00 WIB", "2026-03-10T01:00:00Z"),
        ("10 Apr 2026, 08:00 WIB", "2026-04-10T01:00:00Z"),
        ("10 Mei 2026, 08:00 WIB", "2026-05-10T01:00:00Z"),
        ("10 Jun 2026, 08:00 WIB", "2026-06-10T01:00:00Z"),
        ("10 Jul 2026, 08:00 WIB", "2026-07-10T01:00:00Z"),
        ("10 Agu 2026, 08:00 WIB", "2026-08-10T01:00:00Z"),
        ("10 Ags 2026, 08:00 WITA", "2026-08-10T00:00:00Z"),
        ("10 Sep 2026, 10:00 WIT", "2026-09-10T01:00:00Z"),
        ("10 Okt 2026, 08:00 WIB", "2026-10-10T01:00:00Z"),
        ("10 Nov 2026, 08:00 WIB", "2026-11-10T01:00:00Z"),
        ("19 Des 2026, 10:47 WIB", "2026-12-19T03:47:00Z"),
        ("24/12/2026 09:15:30 WIB", "2026-12-24T02:15:30Z"),
    ];

    for (raw, expected) in cases {
        assert_eq!(parse_wib_timestamp(raw).unwrap().to_string(), expected, "raw={raw}");
    }

    assert_eq!(
        parse_email_date_header("Sat, 19 Dec 2026 03:47:12 +0000")
            .unwrap()
            .to_string(),
        "2026-12-19T03:47:12Z"
    );
    assert_eq!(
        parse_email_date_header("Sat, 19 Dec 2026 10:47:12 +0700")
            .unwrap()
            .to_string(),
        "2026-12-19T03:47:12Z"
    );
    assert_eq!(
        parse_email_date_header("19 Dec 2026 03:47:12 GMT").unwrap().to_string(),
        "2026-12-19T03:47:12Z"
    );
}

#[test]
fn strips_html_script_tags_and_decodes_entities() {
    let dirty = r#"<p>BRI &#8226;&nbsp;1234567890 &amp; Kopi <script>alert("xss")</script>&lt;script&gt;evil()&lt;/script&gt;</p><style>.a{color:red}</style>"#;
    let clean = strip_html_to_plain_text(dirty);
    assert!(!clean.to_lowercase().contains("script"));
    assert!(!clean.to_lowercase().contains("alert"));
    assert!(!clean.to_lowercase().contains("evil"));
    assert!(!clean.contains('<'));
    assert!(clean.contains("BRI • 1234567890 & Kopi"));
}

#[test]
fn rejects_superbank_login_security_fixtures_as_non_transaction() {
    let parser = SuperbankParser;

    let login = parser.parse("Aktivitas masuk ke akun Superbank", LOGIN_ACTIVITY_HTML);
    assert!(matches!(login, Err(ParseError::NonTransaction(_))));

    let new_device = parser.parse("Berhasil masuk di perangkat baru", NEW_DEVICE_LOGIN_HTML);
    assert!(matches!(new_device, Err(ParseError::NonTransaction(_))));
}

#[test]
fn parses_superbank_qris_fixture() {
    let parser = SuperbankParser;
    assert!(parser.can_handle("no-reply@no-reply.superbank.id", "Pembayaran QRIS berhasil", ""));

    let parsed = parser.parse("Pembayaran QRIS berhasil", QRIS_PAYMENT_HTML).unwrap();
    assert_eq!(parsed.tx_type, TransactionType::Expense);
    assert_eq!(parsed.amount, 78_000);
    assert_eq!(parsed.account_identifier, "Tabungan Utama");
    assert_eq!(parsed.description, "QRIS - WARUNG KOPI NUSANTARA");
    assert_eq!(parsed.external_ref.as_deref(), Some("superbank:261219TEST0001"));
    assert_eq!(parsed.transacted_at.to_string(), "2026-12-19T03:47:00Z");
}

#[test]
fn parses_superbank_incoming_transfer_fixture() {
    let parser = SuperbankParser;

    let parsed = parser
        .parse("Transfer dari Budi Santoso udah masuk", INCOMING_TRANSFER_HTML)
        .unwrap();
    assert_eq!(parsed.tx_type, TransactionType::Income);
    assert_eq!(parsed.amount, 50_000);
    assert_eq!(parsed.account_identifier, "Tabungan Utama");
    assert_eq!(parsed.description, "Transfer masuk dari Budi Santoso");
    assert_eq!(parsed.external_ref.as_deref(), Some("superbank:261217TEST0002"));
    assert_eq!(parsed.transacted_at.to_string(), "2026-12-17T11:35:00Z");
}

#[test]
fn enforces_detail_block_and_nominal_labels_and_supports_fallbacks() {
    let parser = SuperbankParser;

    // Without #transaction-detail or "Detail Transaksi", even a QRIS mention is ignored.
    let no_detail = parser.parse(
        "Pembayaran QRIS berhasil",
        "<p>Total Bayar: Rp50.000,00</p><p>Sumber Dana: Tabungan Utama</p>",
    );
    assert!(matches!(no_detail, Err(ParseError::NonTransaction(_))));

    // With #transaction-detail but no nominal label, email is ignored.
    let no_nominal = parser.parse(
        "Pembayaran QRIS berhasil",
        r#"<div id="transaction-detail"><p class="label">Sumber Dana</p><p class="label-value">Tabungan Utama</p></div>"#,
    );
    assert!(matches!(no_nominal, Err(ParseError::NonTransaction(_))));

    // Prioritizes Total Bayar over Nominal Bayar, falls back to RRN and email Date header, strips XSS.
    let html = r#"
        <div id="transaction-detail">
          <div class="row"><p class="label">Tanggal &amp; waktu</p><p class="label-value">invalid-date</p></div>
          <div class="row"><p class="label">RRN</p><p class="label-value">RRN99887766</p></div>
          <div class="row"><p class="label">Penerima</p><p class="label-value">WARUNG <script>steal()</script>SEHAT<br />9360000000</p></div>
          <div class="row"><p class="label">Metode Pembayaran</p><p class="label-value">QRIS</p></div>
          <div class="row"><p class="label">Sumber Dana</p><p class="label-value">Saku Liburan</p></div>
          <div class="row"><p class="label">Nominal Bayar</p><p class="label-value">Rp100.000,00</p></div>
          <div class="row"><p class="label">Total Bayar</p><p class="label-value">Rp102.500,00</p></div>
        </div>
    "#;
    let parsed = parser
        .parse_with_date_header(
            "Pembayaran QRIS berhasil",
            html,
            Some("Thu, 17 Dec 2026 11:35:45 +0000"),
        )
        .unwrap();
    assert_eq!(parsed.tx_type, TransactionType::Expense);
    assert_eq!(parsed.amount, 102_500);
    assert_eq!(parsed.account_identifier, "Saku Liburan");
    assert_eq!(parsed.external_ref.as_deref(), Some("superbank:RRN99887766"));
    assert_eq!(parsed.transacted_at.to_string(), "2026-12-17T11:35:45Z");
    assert!(!parsed.description.to_ascii_lowercase().contains("script"));
    assert!(!parsed.description.contains('<'));
}

#[test]
fn ignores_otp_verification_and_promo_emails() {
    let parser = SuperbankParser;

    for (subject, body) in [
        (
            "Kode Verifikasi OTP Superbank",
            "Jangan bagikan kode OTP 123456 kepada siapa pun.",
        ),
        (
            "Promo Cashback Spesial Desember!",
            "Nikmati diskon 20% untuk pembayaran QRIS di merchant pilihan.",
        ),
        ("Verifikasi email Anda", "Klik tautan untuk melakukan verifikasi akun."),
    ] {
        assert!(matches!(
            parser.parse(subject, body),
            Err(ParseError::NonTransaction(_))
        ));
    }
}

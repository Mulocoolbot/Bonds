use app::models::TransactionType;
use app::services::bank_parser::text::{parse_rupiah_to_i64, parse_wib_timestamp, strip_html_to_plain_text};
use app::services::bank_parser::{BankEmailParser, ParseError, SuperbankParser};

#[test]
fn parses_indonesian_rupiah_formats_as_exact_i64() {
    assert_eq!(parse_rupiah_to_i64("Rp150.000").unwrap(), 150_000);
    assert_eq!(parse_rupiah_to_i64("Rp 1.250.000,00").unwrap(), 1_250_000);
    assert_eq!(parse_rupiah_to_i64("Rp. 2.500.000,-").unwrap(), 2_500_000);
    assert_eq!(parse_rupiah_to_i64("IDR 50.000").unwrap(), 50_000);
    assert_eq!(parse_rupiah_to_i64("1,250,000.00").unwrap(), 1_250_000);
    assert!(parse_rupiah_to_i64("Rp 0").is_err());
    assert!(parse_rupiah_to_i64("gratis").is_err());
}

#[test]
fn converts_wib_timestamp_to_utc() {
    let ts = parse_wib_timestamp("24 Des 2026, 14:30 WIB").unwrap();
    // 14:30 WIB (UTC+7) must equal 07:30 UTC.
    assert_eq!(ts.to_string(), "2026-12-24T07:30:00Z");

    let slash = parse_wib_timestamp("24/12/2026 09:15:30 WIB").unwrap();
    assert_eq!(slash.to_string(), "2026-12-24T02:15:30Z");
}

#[test]
fn strips_html_script_tags_and_double_encoded_entities() {
    let dirty = r#"<p>Kopi Kenangan <script>alert("xss")</script>&lt;script&gt;evil()&lt;/script&gt;</p><style>.a{color:red}</style>"#;
    let clean = strip_html_to_plain_text(dirty);
    assert!(!clean.to_lowercase().contains("script"));
    assert!(!clean.to_lowercase().contains("alert"));
    assert!(!clean.to_lowercase().contains("evil"));
    assert!(!clean.contains('<'));
    assert!(clean.contains("Kopi Kenangan"));
}

#[test]
fn parses_superbank_incoming_transfer() {
    let parser = SuperbankParser;
    assert!(parser.can_handle("notifikasi@superbank.id", "Dana Masuk", ""));

    let subject = "Dana Masuk ke Rekening Superbank Anda";
    let body = r#"
        Halo,
        Anda menerima transfer masuk ke rekening Anda.
        Nominal: Rp 1.250.000,00
        Pengirim: Nadia Kusuma
        Rekening Tujuan: ****4821
        Tanggal: 24 Des 2026, 14:30 WIB
        No. Referensi: SBK-20261224-001
    "#;

    let parsed = parser.parse(subject, body).unwrap();
    assert_eq!(parsed.tx_type, TransactionType::Income);
    assert_eq!(parsed.amount, 1_250_000);
    assert_eq!(parsed.description, "Nadia Kusuma");
    assert_eq!(parsed.account_identifier, "4821");
    assert_eq!(parsed.external_ref.as_deref(), Some("superbank:SBK-20261224-001"));
    assert_eq!(parsed.transacted_at.to_string(), "2026-12-24T07:30:00Z");
}

#[test]
fn parses_superbank_outgoing_qris_and_sanitizes_html() {
    let parser = SuperbankParser;
    let subject = "Pembayaran QRIS Berhasil";
    let body = r#"
        <html><body>
          <p>Transaksi berhasil dilakukan.</p>
          <p>Total Pembayaran: Rp150.000</p>
          <p>Merchant: Warung Nusantara <script>steal()</script></p>
          <p>Saku: Saku Liburan</p>
          <p>Waktu: 2026-12-24 19:00:00 WIB</p>
          <p>ID Transaksi: QR-998877</p>
        </body></html>
    "#;

    let parsed = parser.parse(subject, body).unwrap();
    assert_eq!(parsed.tx_type, TransactionType::Expense);
    assert_eq!(parsed.amount, 150_000);
    assert_eq!(parsed.description, "Warung Nusantara");
    assert!(!parsed.description.to_lowercase().contains("script"));
    assert_eq!(parsed.account_identifier, "Saku Liburan");
    assert_eq!(parsed.external_ref.as_deref(), Some("superbank:QR-998877"));
    assert_eq!(parsed.transacted_at.to_string(), "2026-12-24T12:00:00Z");
}

#[test]
fn ignores_otp_and_promo_emails() {
    let parser = SuperbankParser;

    let otp = parser.parse(
        "Kode Verifikasi OTP Superbank",
        "Jangan bagikan kode OTP 123456 kepada siapa pun.",
    );
    assert!(matches!(otp, Err(ParseError::NonTransaction(_))));

    let promo = parser.parse(
        "Promo Cashback Spesial Desember!",
        "Nikmati diskon 20% untuk pembayaran QRIS di merchant pilihan.",
    );
    assert!(matches!(promo, Err(ParseError::NonTransaction(_))));
}

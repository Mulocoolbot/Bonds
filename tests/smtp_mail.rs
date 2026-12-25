use std::sync::{Arc, Mutex};

use app::config::mail::{SmtpEncryption, SmtpSettings};
use app::models::User;
use app::services::smtp_transport::SmtpTransport;
use base64::Engine as _;
use base64::engine::general_purpose::STANDARD;
use laravel::config::Env;
use laravel::config::mail::MailerConfig;
use laravel::testing::prelude::*;
use tokio::io::{AsyncBufReadExt, AsyncWriteExt, BufReader};
use tokio::net::TcpListener;

#[derive(Default, Debug)]
struct CapturedSmtpMessage {
    auth_plain: Option<String>,
    mail_from: Option<String>,
    rcpt_to: Vec<String>,
    raw_data: String,
}

async fn spawn_mock_smtp_server() -> (u16, Arc<Mutex<CapturedSmtpMessage>>) {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind mock smtp");
    let port = listener.local_addr().expect("mock smtp addr").port();
    let captured = Arc::new(Mutex::new(CapturedSmtpMessage::default()));
    let state = Arc::clone(&captured);

    tokio::spawn(async move {
        if let Ok((stream, _)) = listener.accept().await {
            let (reader, mut writer) = stream.into_split();
            let mut reader = BufReader::new(reader);
            let mut line = String::new();
            let mut in_data = false;

            let _ = writer.write_all(b"220 127.0.0.1 MockSMTP ready\r\n").await;

            loop {
                line.clear();
                let Ok(bytes) = reader.read_line(&mut line).await else {
                    break;
                };
                if bytes == 0 {
                    break;
                }

                if in_data {
                    if line == ".\r\n" || line == ".\n" {
                        in_data = false;
                        let _ = writer.write_all(b"250 2.0.0 Ok: queued\r\n").await;
                    } else {
                        let content = if let Some(rest) = line.strip_prefix("..") {
                            format!(".{rest}")
                        } else {
                            line.clone()
                        };
                        state.lock().expect("smtp lock").raw_data.push_str(&content);
                    }
                    continue;
                }

                let trimmed = line.trim_end_matches(['\r', '\n']);
                let upper = trimmed.to_ascii_uppercase();

                if upper.starts_with("EHLO ") || upper.starts_with("HELO ") {
                    let _ = writer
                        .write_all(b"250-127.0.0.1\r\n250-AUTH PLAIN\r\n250 8BITMIME\r\n")
                        .await;
                } else if let Some(payload) = trimmed
                    .strip_prefix("AUTH PLAIN ")
                    .or_else(|| trimmed.strip_prefix("auth plain "))
                {
                    let decoded = STANDARD
                        .decode(payload.trim())
                        .ok()
                        .and_then(|bytes| String::from_utf8(bytes).ok());
                    state.lock().expect("smtp lock").auth_plain = decoded;
                    let _ = writer.write_all(b"235 2.7.0 Authentication successful\r\n").await;
                } else if upper == "AUTH PLAIN" {
                    let _ = writer.write_all(b"334 \r\n").await;
                    line.clear();
                    if reader.read_line(&mut line).await.unwrap_or(0) > 0 {
                        let decoded = STANDARD
                            .decode(line.trim())
                            .ok()
                            .and_then(|bytes| String::from_utf8(bytes).ok());
                        state.lock().expect("smtp lock").auth_plain = decoded;
                    }
                    let _ = writer.write_all(b"235 2.7.0 Authentication successful\r\n").await;
                } else if upper.starts_with("MAIL FROM:") {
                    state.lock().expect("smtp lock").mail_from = Some(trimmed.to_owned());
                    let _ = writer.write_all(b"250 2.1.0 Ok\r\n").await;
                } else if upper.starts_with("RCPT TO:") {
                    state.lock().expect("smtp lock").rcpt_to.push(trimmed.to_owned());
                    let _ = writer.write_all(b"250 2.1.5 Ok\r\n").await;
                } else if upper == "DATA" {
                    in_data = true;
                    let _ = writer.write_all(b"354 End data with <CR><LF>.<CR><LF>\r\n").await;
                } else if upper == "QUIT" {
                    let _ = writer.write_all(b"221 2.0.0 Bye\r\n").await;
                    break;
                } else if upper == "RSET" || upper == "NOOP" {
                    let _ = writer.write_all(b"250 2.0.0 Ok\r\n").await;
                } else {
                    let _ = writer.write_all(b"500 5.5.1 Unknown command\r\n").await;
                }
            }
        }
    });

    (port, captured)
}

fn gmail_smtp_app() -> Application {
    app::testing::configure()
        .with_envs([
            ("MAIL_MAILER", "smtp"),
            ("MAIL_HOST", "smtp.gmail.com"),
            ("MAIL_PORT", "587"),
            ("MAIL_USERNAME", "bonds@gmail.com"),
            ("MAIL_PASSWORD", "gmail-app-password"),
            ("MAIL_FROM_ADDRESS", "bonds@gmail.com"),
            ("MAIL_FROM_NAME", "Bonds"),
        ])
        .create()
}

#[laravel::test(app = gmail_smtp_app)]
async fn smtp_gmail_starttls_configuration_and_transport_construction(app: Application) -> laravel::Result<()> {
    let mail_config = &app.config().mail;
    assert_eq!(mail_config.default, "smtp");
    assert_eq!(mail_config.from.email(), "bonds@gmail.com");

    let MailerConfig::Custom(custom) = mail_config.mailers.get("smtp").expect("smtp mailer registered") else {
        panic!("expected custom smtp mailer");
    };
    assert!(custom.settings.is_some(), "smtp settings present");
    assert!(!format!("{custom:?}").contains("gmail-app-password"));
    assert!(format!("{custom:?}").contains("[redacted]"));

    let env = Env::from_iter([
        ("MAIL_HOST", "smtp.gmail.com"),
        ("MAIL_PORT", "587"),
        ("MAIL_USERNAME", "bonds@gmail.com"),
        ("MAIL_PASSWORD", "gmail-app-password"),
    ]);
    let settings = SmtpSettings::from_env(&env);

    assert_eq!(settings.host, "smtp.gmail.com");
    assert_eq!(settings.port, 587);
    assert_eq!(settings.encryption, SmtpEncryption::StartTls);
    assert_eq!(settings.username.as_deref(), Some("bonds@gmail.com"));
    assert!(!format!("{settings:?}").contains("gmail-app-password"));
    assert!(format!("{settings:?}").contains("[redacted]"));

    let _transport = SmtpTransport::from_settings(&settings)?;

    let missing_host = SmtpSettings {
        host: String::new(),
        ..settings.clone()
    };
    assert!(SmtpTransport::from_settings(&missing_host).is_err());

    Ok(())
}

#[laravel::test]
async fn invitation_email_delivers_over_smtp_with_auth_and_mime_payload() -> laravel::Result<()> {
    let (port, captured) = spawn_mock_smtp_server().await;

    let app = app::testing::configure()
        .with_envs([
            ("MAIL_MAILER", "smtp"),
            ("MAIL_HOST", "127.0.0.1"),
            ("MAIL_PORT", &port.to_string()),
            ("MAIL_ENCRYPTION", "none"),
            ("MAIL_USERNAME", "bonds-sender@gmail.com"),
            ("MAIL_PASSWORD", "secret-app-pass"),
            ("MAIL_FROM_ADDRESS", "bonds-sender@gmail.com"),
            ("MAIL_FROM_NAME", "Bonds"),
            ("QUEUE_CONNECTION", "sync"),
        ])
        .create();

    app.scope(async || {
        let owner = User::factory().create().await?;
        let wallet_res = app
            .post("/wallets")
            .acting_as(&owner)
            .json(json!({ "name": "Tabungan Liburan", "initial_balance": 500_000_i64 }))
            .await;
        wallet_res.assert_created();
        let wallet_id = wallet_res.json()["id"].as_str().expect("wallet id").to_owned();

        let invite_res = app
            .post(format!("/wallets/{wallet_id}/invitations"))
            .acting_as(&owner)
            .json(json!({ "email": "invitee@example.com" }))
            .await;
        invite_res.assert_created();

        Ok::<(), laravel::Error>(())
    })
    .await?;

    let msg = captured.lock().expect("smtp captured");
    assert_eq!(
        msg.auth_plain.as_deref(),
        Some("\0bonds-sender@gmail.com\0secret-app-pass")
    );
    assert!(
        msg.mail_from
            .as_deref()
            .is_some_and(|from| from.contains("bonds-sender@gmail.com")),
        "unexpected MAIL FROM: {:?}",
        msg.mail_from
    );
    assert!(
        msg.rcpt_to.iter().any(|rcpt| rcpt.contains("invitee@example.com")),
        "unexpected RCPT TO: {:?}",
        msg.rcpt_to
    );
    assert!(msg.raw_data.contains("From:"), "missing From header");
    assert!(
        msg.raw_data.contains("Subject: Undangan kolaborasi dompet"),
        "missing invitation subject in MIME: {}",
        msg.raw_data
    );
    assert!(msg.raw_data.contains("text/plain"), "missing plain-text MIME part");
    assert!(msg.raw_data.contains("text/html"), "missing HTML MIME part");
    assert!(msg.raw_data.contains("/invitations/"), "missing invitation link");

    Ok(())
}

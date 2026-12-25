use std::time::Duration;

use laravel::mail::{Email, SentMessage, Transport};
use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{Address as LettreAddress, AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

use crate::config::mail::{SmtpEncryption, SmtpSettings};

pub struct SmtpTransport {
    client: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpTransport {
    pub fn from_settings(settings: &SmtpSettings) -> laravel::Result<Self> {
        if settings.host.is_empty() {
            return Err(laravel::Error::msg("MAIL_HOST is required when using the smtp mailer"));
        }
        if settings.port == 0 {
            return Err(laravel::Error::msg(
                "MAIL_PORT must be greater than 0 when using the smtp mailer",
            ));
        }

        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&settings.host)
            .port(settings.port)
            .timeout(Some(Duration::from_secs(settings.timeout_seconds)));

        builder = match settings.encryption {
            SmtpEncryption::StartTls => {
                let tls = TlsParameters::new(settings.host.clone()).map_err(|err| laravel::Error::new(500, err))?;
                builder.tls(Tls::Required(tls))
            }
            SmtpEncryption::ImplicitTls => {
                let tls = TlsParameters::new(settings.host.clone()).map_err(|err| laravel::Error::new(500, err))?;
                builder.tls(Tls::Wrapper(tls))
            }
            SmtpEncryption::None => builder.tls(Tls::None),
        };

        if settings.username.is_some() || settings.password.is_some() {
            let credentials = Credentials::new(
                settings.username.clone().unwrap_or_default(),
                settings.password.clone().unwrap_or_default(),
            );
            builder = builder.credentials(credentials);
        }

        Ok(Self {
            client: builder.build(),
        })
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let mime = email.to_mime().await?;

        let from: LettreAddress = email
            .from()
            .email()
            .parse()
            .map_err(|err| laravel::Error::new(500, err))?;

        let mut recipients = Vec::with_capacity(email.to().len() + email.cc().len() + email.bcc().len());
        for addr in email.to().iter().chain(email.cc()).chain(email.bcc()) {
            let parsed: LettreAddress = addr.email().parse().map_err(|err| laravel::Error::new(500, err))?;
            recipients.push(parsed);
        }

        let envelope = Envelope::new(Some(from), recipients).map_err(|err| laravel::Error::new(500, err))?;

        self.client
            .send_raw(&envelope, &mime)
            .await
            .map_err(|err| laravel::Error::new(500, err))?;

        Ok(SentMessage::new(email.id()))
    }
}

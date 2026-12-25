use std::fmt;
use std::str::FromStr;

use laravel::config::mail::{Mail, MailerConfig};
use laravel::config::{self, Env};

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SmtpEncryption {
    StartTls,
    ImplicitTls,
    None,
}

impl FromStr for SmtpEncryption {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value.trim().to_ascii_lowercase().as_str() {
            "starttls" | "tls" => Ok(Self::StartTls),
            "smtps" | "ssl" | "implicit" => Ok(Self::ImplicitTls),
            "none" | "plain" | "off" => Ok(Self::None),
            other => Err(format!(
                "invalid MAIL_ENCRYPTION `{other}` (expected starttls, smtps, or none)"
            )),
        }
    }
}

#[derive(Clone)]
pub struct SmtpSettings {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    pub encryption: SmtpEncryption,
    pub timeout_seconds: u64,
}

impl fmt::Debug for SmtpSettings {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpSettings")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .field("encryption", &self.encryption)
            .field("timeout_seconds", &self.timeout_seconds)
            .finish()
    }
}

impl SmtpSettings {
    pub fn from_env(env: &Env) -> Self {
        let host = env
            .get::<String>("MAIL_HOST")
            .map(|value| value.trim().to_owned())
            .unwrap_or_default();
        let port = env.get::<u16>("MAIL_PORT").unwrap_or(587);
        let username = env
            .get::<String>("MAIL_USERNAME")
            .map(|value| value.trim().to_owned())
            .filter(|value| !value.is_empty());
        let password = env.get::<String>("MAIL_PASSWORD").filter(|value| !value.is_empty());
        let encryption = env.get::<SmtpEncryption>("MAIL_ENCRYPTION").unwrap_or(if port == 465 {
            SmtpEncryption::ImplicitTls
        } else {
            SmtpEncryption::StartTls
        });
        let timeout_seconds = env.get::<u64>("MAIL_TIMEOUT").unwrap_or(15);

        Self {
            host,
            port,
            username,
            password,
            encryption,
            timeout_seconds,
        }
    }
}

#[config::section]
fn mail(env: &Env) -> Mail {
    let mut mail = Mail::from_env(env);
    mail.add_mailer(
        "smtp",
        MailerConfig::custom("smtp").settings(SmtpSettings::from_env(env)),
    );

    mail
}

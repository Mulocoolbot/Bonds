use laravel::mail::Mailable;

#[derive(Mailable)]
#[mail(
    subject = "Undangan kolaborasi dompet {wallet_name} di Bonds",
    view = "mail.wallet-invitation"
)]
pub struct WalletInvitationMail {
    pub wallet_name: String,
    pub inviter_name: String,
    pub invite_url: String,
    pub expires_hours: u32,
}

pub fn invite_url(raw_token: &str) -> String {
    let config = laravel::config();
    let base = config.app.url.trim_end_matches('/');
    format!("{base}/invitations/{raw_token}")
}

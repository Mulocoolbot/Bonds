use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct Superbank {
    #[env("SUPERBANK_WEBHOOK_SECRET", default = "")]
    pub webhook_secret: String,
    #[env("SUPERBANK_ALLOWED_DOMAINS", default = "no-reply.superbank.id,superbank.id")]
    pub allowed_domains: String,
    #[env("SUPERBANK_AUTH_RESULTS_HEADER", default = "Authentication-Results")]
    pub auth_results_header: String,
    #[env("SUPERBANK_REQUIRE_SPF_PASS", default = true)]
    pub require_spf_pass: bool,
    #[env("SUPERBANK_REQUIRE_DKIM_PASS", default = true)]
    pub require_dkim_pass: bool,
    #[env("SUPERBANK_DKIM_DOMAINS", default = "no-reply.superbank.id,superbank.id")]
    pub dkim_domains: String,
    #[env("SUPERBANK_WEBHOOK_MAX_SKEW_SECONDS", default = 300)]
    pub max_skew_seconds: i64,
}

impl Superbank {
    pub fn allowed_domain_list(&self) -> Vec<String> {
        split_domains(&self.allowed_domains)
    }

    pub fn dkim_domain_list(&self) -> Vec<String> {
        split_domains(&self.dkim_domains)
    }
}

fn split_domains(raw: &str) -> Vec<String> {
    raw.split(',')
        .map(|item| item.trim().to_ascii_lowercase())
        .filter(|item| !item.is_empty())
        .collect()
}

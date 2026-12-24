use laravel::config::Section;

#[derive(Debug, Clone, Section)]
pub struct RateLimit {
    #[env("RATE_LIMIT_ENABLED", default = true)]
    pub enabled: bool,
}

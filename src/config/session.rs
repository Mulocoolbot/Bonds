use laravel::config::session::Session;
use laravel::config::{self, Env};
use laravel::cookie::SameSite;

#[config::section]
fn session(env: &Env) -> Session {
    let mut session = Session::from_env(env);
    session.http_only = true;
    session.same_site = SameSite::Lax;

    let is_https_app_url = env
        .get::<String>("APP_URL")
        .is_some_and(|url| url.trim().to_ascii_lowercase().starts_with("https://"));

    if session.secure.is_none() && (is_https_app_url || env.get::<String>("APP_ENV").as_deref() == Some("production")) {
        session.secure = Some(true);
    }

    session
}

use laravel::config::session::Session;
use laravel::config::{self, Env};
use laravel::cookie::SameSite;

#[config::section]
fn session(env: &Env) -> Session {
    let mut session = Session::from_env(env);
    session.http_only = true;
    session.same_site = SameSite::Lax;

    if session.secure.is_none() && env.get::<String>("APP_ENV").as_deref() == Some("production") {
        session.secure = Some(true);
    }

    session
}

use laravel::auth::Auth;
use laravel::hash::Password;
use laravel::inertia::{self, Inertia, Page, props};
use laravel::model::create;
use laravel::prelude::*;
use laravel::rate_limit::Limit;

use crate::http::handlers::welcome;
use crate::models::User;
use crate::support::redirect::{pull_intended_url, remember_intended_url, sanitize_intended_url};

#[laravel::query]
pub struct IntendedQuery {
    pub intended: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct RegisterInput {
    #[validate(required, max_length(120))]
    pub name: String,
    #[transform(lowercase)]
    #[validate(required, email, unique(User::email))]
    pub email: String,
    #[validate(required, password, confirmed)]
    pub password: Password,
    pub intended: Option<String>,
}

#[laravel::input]
#[validate(anyone)]
pub struct LoginInput {
    #[transform(lowercase)]
    #[validate(required, email)]
    pub email: String,
    #[validate(required)]
    pub password: Password,
    #[serde(default)]
    pub remember: bool,
    pub intended: Option<String>,
}

#[laravel::auth::page(login)]
pub async fn show_login(session: Session, Query(query): Query<IntendedQuery>) -> Page {
    remember_intended_url(&session, query.intended.as_deref());
    let intended = session.get::<String>(crate::support::redirect::INTENDED_URL_KEY);

    inertia::render("Auth/Login", props! { intended })
}

pub async fn show_register(session: Session, Query(query): Query<IntendedQuery>) -> Page {
    remember_intended_url(&session, query.intended.as_deref());
    let intended = session.get::<String>(crate::support::redirect::INTENDED_URL_KEY);

    inertia::render("Auth/Register", props! { intended })
}

pub async fn register(
    auth: Auth<User>,
    session: Session,
    Valid(form): Valid<RegisterInput>,
) -> laravel::Result<Redirect> {
    let user = create!(User {
        name: form.name.trim(),
        email: form.email.trim(),
        password: &form.password,
    })
    .await?;

    auth.login(&user).await?;

    let session_intended = pull_intended_url(&session);
    if let Some(path) = sanitize_intended_url(form.intended.as_deref()).or(session_intended) {
        return Ok(Redirect::to(path));
    }

    Ok(Redirect::intended(welcome::show, ()))
}

pub async fn login(auth: Auth<User>, session: Session, Valid(form): Valid<LoginInput>) -> laravel::Result<Redirect> {
    auth.attempt(&form.email, &form.password)
        .remember(form.remember)
        .throttle(Limit::per_minute(5))
        .await?;

    let session_intended = pull_intended_url(&session);
    if let Some(path) = sanitize_intended_url(form.intended.as_deref()).or(session_intended) {
        return Ok(Redirect::to(path));
    }

    Ok(Redirect::intended(welcome::show, ()))
}

pub async fn logout(auth: Auth<User>, inertia: Inertia) -> laravel::Result<Redirect> {
    auth.logout().await?;
    inertia.clear_history();

    Ok(redirect!(show_login))
}

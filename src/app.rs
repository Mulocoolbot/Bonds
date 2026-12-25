use std::net::IpAddr;

use laravel::foundation::ApplicationBuilder;
use laravel::http::middleware::SecurityHeaders;
use laravel::{Application, inertia, model};

use crate::config::mail::SmtpSettings;
use crate::http::middleware::{HandleInertiaRequests, security_headers};
use crate::models::User;
use crate::routes;
use crate::services::smtp_transport::SmtpTransport;

laravel::db::migrations!(fn migrations = "database/migrations");

fn trusted_hosts(app_url: &str) -> Vec<String> {
    let authority = app_url.split_once("://").map_or(app_url, |(_, rest)| rest);
    let authority = authority.split(['/', '?', '#']).next().unwrap_or_default();
    let app_host = authority.strip_prefix('[').map_or_else(
        || authority.split(':').next().unwrap_or_default(),
        |rest| {
            rest.split_once(']')
                .map_or(authority, |(ip, _)| &authority[..ip.len() + 2])
        },
    );

    let mut hosts = Vec::new();
    if !app_host.is_empty() {
        hosts.push(app_host.to_ascii_lowercase());
        let is_ip = app_host.parse::<IpAddr>().is_ok() || app_host.starts_with('[');
        if !is_ip && !app_host.eq_ignore_ascii_case("localhost") {
            hosts.push(format!("*.{}", app_host.to_ascii_lowercase()));
        }
    }

    for loopback in ["127.0.0.1", "localhost", "[::1]"] {
        if !hosts.iter().any(|host| host.eq_ignore_ascii_case(loopback)) {
            hosts.push(loopback.to_owned());
        }
    }

    hosts
}

pub fn configure() -> ApplicationBuilder {
    Application::configure()
        .with_migrations(migrations())
        .with_schema(laravel::db::schema!("database/schema"))
        .with_auth(|auth, _| {
            auth.session::<model::Users<User>>();
        })
        .with_services(|app| {
            app.mail().extend("smtp", async |_app, definition| {
                let settings = definition.settings::<SmtpSettings>()?;
                SmtpTransport::from_settings(settings)
            });
        })
        .with_routing(|routing, _| {
            routing.web(routes::web::routes).api(routes::api::routes).health("/up");
        })
        .with_middleware(|middleware, config| {
            middleware
                .trust_proxies(["*"])
                .trust_hosts(trusted_hosts(&config.app.url))
                .remove::<SecurityHeaders>()
                .append(security_headers)
                .web(|web| {
                    web.append(inertia::middleware(HandleInertiaRequests));
                });
        })
}

pub fn create() -> Application {
    configure().create()
}

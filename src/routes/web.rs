use laravel::auth::{Authenticate, RedirectIfAuthenticated};
use laravel::http::middleware::PreventRequestForgery;
use laravel::prelude::*;
use laravel::session::StartSession;
use serde_json::json;

use crate::http::handlers::{
    auth, health, invitations, wallet_balance_adjustments, wallet_invitation_resends, wallet_invitations,
    wallet_members, wallet_transaction_imports, wallet_transactions, wallets, welcome,
};
use crate::http::middleware::{IpRateLimit, ip_rate_limit};

const FALLBACK_MANIFEST: &str = r##"{"name":"Bonds","short_name":"Bonds","description":"Tabungan bersama otomatis dari notifikasi email rekening bank.","start_url":"/","scope":"/","display":"standalone","theme_color":"#0B0B0D","background_color":"#0B0B0D","icons":[{"src":"/icons/icon-192.png","sizes":"192x192","type":"image/png"},{"src":"/icons/icon-512.png","sizes":"512x512","type":"image/png"},{"src":"/icons/icon.svg","sizes":"any","type":"image/svg+xml","purpose":"any maskable"}]}"##;

pub fn routes(route: &mut Router) {
    route.get("/", welcome::show);
    route
        .get("/health", health::show)
        .without_middleware::<StartSession>()
        .without_middleware::<PreventRequestForgery>();

    route.get("/manifest.webmanifest", async || {
        let body = std::fs::read_to_string("public/build/manifest.webmanifest")
            .unwrap_or_else(|_| FALLBACK_MANIFEST.to_owned());
        body.into_response()
            .with_header("content-type", "application/manifest+json; charset=utf-8")
    });

    route.get("/sw.js", async || -> laravel::Result<Response> {
        let raw = std::fs::read_to_string("public/build/sw.js").map_err(|_| laravel::abort_with(404, "Not found"))?;
        // Resolve Workbox runtime and precache entries against /build/ when served from root scope /.
        let body = raw
            .replace("./workbox-", "/build/workbox-")
            .replace("url:\"assets/", "url:\"/build/assets/")
            .replace("url:\"manifest.webmanifest\"", "url:\"/manifest.webmanifest\"");
        Ok(body
            .into_response()
            .with_header("content-type", "application/javascript; charset=utf-8")
            .with_header("service-worker-allowed", "/"))
    });

    route.get("/models/availability.json", async || {
        Json(json!({
            "vaultCard": std::path::Path::new("public/models/vault-card.glb").exists(),
            "invitationPass": std::path::Path::new("public/models/invitation-pass.glb").exists(),
        }))
    });

    route.get("/invitations/{token}", invitations::show);
    route.post("/invitations/{token}/register", invitations::register_and_accept);

    route.middleware(RedirectIfAuthenticated).group(|route| {
        route.get("/login", auth::show_login);
        route.post("/login", auth::login).middleware(ip_rate_limit(IpRateLimit {
            bucket: "auth_login",
            max_per_minute: 15,
        }));
        route.get("/register", auth::show_register);
        route
            .post("/register", auth::register)
            .middleware(ip_rate_limit(IpRateLimit {
                bucket: "auth_register",
                max_per_minute: 10,
            }));
    });

    route.middleware(Authenticate).group(|route| {
        route.post("/logout", auth::logout);

        route.post("/invitations/{token}/accept", invitations::accept);
        route.post("/invitations/{token}/decline", invitations::decline);

        route.get("/wallets", wallets::index);
        route.post("/wallets", wallets::store);
        route.get("/wallets/{wallet}", wallets::show);
        route.patch("/wallets/{wallet}", wallets::update);
        route.delete("/wallets/{wallet}", wallets::destroy);

        route.get("/wallets/{wallet}/members", wallet_members::index);
        route.delete("/wallets/{wallet}/members/{member}", wallet_members::destroy);

        route
            .post("/wallets/{wallet}/invitations", wallet_invitations::store)
            .middleware(ip_rate_limit(IpRateLimit {
                bucket: "wallet_invitations",
                max_per_minute: 15,
            }));
        route.delete(
            "/wallets/{wallet}/invitations/{invitation}",
            wallet_invitations::destroy,
        );
        route
            .post(
                "/wallets/{wallet}/invitations/{invitation}/resend",
                wallet_invitation_resends::store,
            )
            .middleware(ip_rate_limit(IpRateLimit {
                bucket: "wallet_invitations",
                max_per_minute: 15,
            }));

        route.get("/transactions", wallet_transactions::page);
        route.get("/wallets/{wallet}/transactions", wallet_transactions::index);
        route.post("/wallets/{wallet}/transactions", wallet_transactions::store);
        route.post(
            "/wallets/{wallet}/transactions/import",
            wallet_transaction_imports::store,
        );
        route.patch(
            "/wallets/{wallet}/transactions/{transaction}",
            wallet_transactions::update,
        );
        route.delete(
            "/wallets/{wallet}/transactions/{transaction}",
            wallet_transactions::destroy,
        );

        route.post("/wallets/{wallet}/adjust-balance", wallet_balance_adjustments::store);
    });

    route.fallback(async || laravel::abort(404));
}

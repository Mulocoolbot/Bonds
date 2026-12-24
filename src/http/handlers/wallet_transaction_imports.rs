use laravel::auth::Authenticated;
use laravel::http::UploadedFile;
use laravel::inertia;
use laravel::prelude::*;
use laravel::str::Uuid;
use laravel::validation::ValidRequest;

use crate::http::handlers::wallets;
use crate::models::{User, WalletPolicy};
use crate::services::statement_importer::{self, ImportMode};

#[laravel::input]
#[validate(authenticated)]
pub struct ImportStatementInput {
    #[validate(required, extensions("csv", "pdf"), max_kilobytes(5120))]
    pub file: UploadedFile,
    pub mode: Option<String>,
}

pub async fn store(
    Authenticated(user): Authenticated<User>,
    Params(wallet_id): Params<Uuid>,
    input: ValidRequest<ImportStatementInput>,
) -> laravel::Result<Response> {
    user.authorize(WalletPolicy::create_manual_transaction, &wallet_id)
        .await?;
    let (form, request) = input.into_parts();
    let bytes = form.file.bytes().await?;
    let mode = ImportMode::from_input(form.mode.as_deref());
    let outcome =
        statement_importer::import_statement(user.id, wallet_id, form.file.client_name(), &bytes, mode).await?;

    if request.wants_json() {
        return Ok(Json(outcome).into_response());
    }

    inertia::flash("import_outcome", &outcome)?;

    Ok(redirect!(wallets::show, wallet_id).into_response())
}

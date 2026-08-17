mod loader;
mod logic;
mod prepare;
mod state;
mod ui;

use axum::{
    Router,
    extract::DefaultBodyLimit,
    routing::{get, post},
};

use crate::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/import", get(logic::import_page))
        // The preparation, step by step. Each one swaps the step block and
        // leaves the rest of the form alone.
        .route("/admin/import/source", post(logic::source_step))
        .route("/admin/import/prepare", post(logic::prepare_step))
        .route("/admin/import/preview", post(logic::preview_step))
        // The two things a prepared import can be: rows in the table, or a file
        // to look at first. Both read the same preparation.
        .route("/admin/import", post(logic::import_csv))
        .route("/admin/import/prepared.csv", post(logic::download_prepared))
        .route("/admin/import/template.csv", post(logic::download_template))
        .layer(DefaultBodyLimit::max(128 * 1024 * 1024))
}

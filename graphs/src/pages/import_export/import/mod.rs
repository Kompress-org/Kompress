mod loader;
mod logic;
mod state;
mod ui;

use axum::{Router, extract::DefaultBodyLimit, routing::{get, post}};

use crate::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/import", get(logic::import_page))
        .route("/admin/import", post(logic::import_csv))
        .layer(DefaultBodyLimit::max(128 * 1024 * 1024))
}

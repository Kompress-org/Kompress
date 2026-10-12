mod loader;
mod logic;
mod state;
mod ui;

use axum::{
    Router,
    routing::{get, post},
};

use crate::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/export", get(logic::export_page))
        .route("/admin/export.csv", post(logic::export_csv))
}

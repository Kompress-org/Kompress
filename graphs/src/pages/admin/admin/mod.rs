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
        .route("/admin", get(logic::admin_page))
        .route("/admin/workspace", get(logic::admin_workspace))
        .route("/logout", post(logic::logout))
}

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
        .route("/admin/logic/new", get(logic::new_logic_page))
        .route("/admin/logic", post(logic::create_logic))
}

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
        .route(
            "/admin/validation/new",
            get(logic::new_field_validation_page),
        )
        .route(
            "/admin/validation/rules/new",
            get(logic::new_validation_rule_page),
        )
        .route(
            "/admin/validation/sets/new",
            get(logic::new_validation_set_page),
        )
        .route("/admin/validation", post(logic::save_field_validation))
        .route("/admin/validation/rules", post(logic::save_validation_rule))
        .route("/admin/validation/sets", post(logic::save_validation_set))
}

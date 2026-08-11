//! Which roles exist: creating them, the tree they inherit through, and
//! removing the ones nobody holds.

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
        .route("/permissions/roles", get(logic::page))
        .route("/permissions/roles/create", post(logic::create))
        .route("/permissions/roles/remove", post(logic::remove))
}

//! What a role may do: the grant matrix, and the shortcuts that fill it in
//! whole rows, whole profiles, or everything at once.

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
        .route("/permissions/grants", get(logic::page))
        .route("/permissions/grants/apply", post(logic::apply))
}

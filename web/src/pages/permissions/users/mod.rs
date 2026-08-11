//! Who holds which role: assigning a role to a user, and resetting a password
//! for a user the caller outranks.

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
        .route("/permissions/users", get(logic::page))
        .route("/permissions/users/role", post(logic::assign_role))
        .route("/permissions/users/password", post(logic::reset_password))
}

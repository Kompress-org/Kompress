//! GET /register  → register.html
//! POST /register → registers the account and reports the outcome inline
//!
//! The form is the TUI client's register page (client/src/pages/register): the
//! same seven fields, the same suggestion lists, the same handling — trim
//! everything, upper-case the country, send it, and let the backend do the
//! validating. Registering does not sign anyone in, exactly as in the client.

use axum::{Router, routing::get};

use crate::AppState;

pub(crate) mod logic;
pub(crate) mod state;
pub(crate) mod suggestions;
pub(crate) mod ui;

pub(crate) fn router() -> Router<AppState> {
    Router::new().route("/register", get(logic::register_page).post(logic::register))
}

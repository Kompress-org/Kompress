//! GET /login  → login.html
//! POST /login → sets the session cookie, then redirects by authorization plane
//!
//! The matching POST /logout lives with the admin page, which owns the button.

use axum::{Router, routing::get};

use crate::AppState;

pub(crate) mod logic;
pub(crate) mod state;
pub(crate) mod ui;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/login", get(logic::login_page).post(logic::login))
        .route(
            "/initial-password",
            get(logic::initial_password_page).post(logic::set_initial_password),
        )
}

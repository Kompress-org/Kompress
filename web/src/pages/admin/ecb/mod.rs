//! Health of the ECB reference-rate pipeline.
//!
//! Read-only, and deliberately not profile-scoped: one importer feeds every
//! profile, so the question "are the rates current" has one answer for the
//! whole deployment. That is also why it is its own page rather than a panel
//! on a profile's — it is not about a profile at all.
//!
//! The page matters because coverage is a precondition, not a detail: a
//! conversion whose publication date falls beyond verified coverage is refused
//! outright by the backend. When posting starts failing for that reason, this
//! is the screen that says so.

mod loader;
mod logic;
mod state;
mod ui;

use axum::{Router, routing::get};

use crate::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/ecb", get(logic::page))
        // The status card on its own, for the poll that keeps it live while a
        // batch is running.
        .route("/admin/ecb/status", get(logic::status_fragment))
}

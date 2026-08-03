//! The analytics page and the three HTMX endpoints that feed it.
//!
//! GET  /              → analytics.html
//! GET  /api/profiles  → profile_options.html
//! POST /api/catalog   → catalog.html
//! POST /api/query     → query_result.html

use axum::{
    Router,
    routing::{get, post},
};

use crate::AppState;

pub(crate) mod loader;
pub(crate) mod logic;
pub(crate) mod state;
pub(crate) mod ui;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/", get(logic::analytics_page))
        .route("/api/profiles", get(logic::load_profiles))
        .route("/api/catalog", post(logic::load_catalog))
        .route("/api/query", post(logic::run_query))
}

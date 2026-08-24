//! Profile configuration, conversion audit tools, and provider health for
//! exchange-rate administration.

mod loader;
mod logic;
mod state;
mod ui;
mod workspace_loader;
mod workspace_logic;
mod workspace_state;
mod workspace_ui;

use axum::{
    Router,
    routing::{get, post},
};

use crate::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/exchange-rates", get(workspace_logic::page))
        .route(
            "/admin/exchange-rates/configuration",
            post(workspace_logic::add_configuration),
        )
        .route(
            "/admin/exchange-rates/preview",
            post(workspace_logic::preview),
        )
        .route(
            "/admin/exchange-rates/evidence",
            post(workspace_logic::evidence),
        )
        .route("/admin/ecb", get(workspace_logic::legacy_ecb))
        .route("/admin/ecb/provider", get(logic::page))
        // The status card on its own, for the poll that keeps it live while a
        // batch is running.
        .route("/admin/ecb/status", get(logic::status_fragment))
}

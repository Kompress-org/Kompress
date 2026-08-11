mod loader;
mod logic;
mod state;
mod ui;

use axum::{Router, routing::{get, post}};

use crate::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/admin/permissions", get(logic::page))
        .route("/admin/permissions/roles", post(logic::add_role))
        .route("/admin/permissions/roles/remove", post(logic::remove_role))
        .route("/admin/permissions/grant", post(logic::grant))
        .route("/admin/permissions/revoke", post(logic::revoke))
        .route("/admin/permissions/users/role", post(logic::assign_user_role))
        .route("/admin/permissions/users/password", post(logic::reset_user_password))
}

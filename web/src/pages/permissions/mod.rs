//! Roles and permissions, as three questions asked separately:
//!
//! * `/permissions/roles` — which roles exist, and what they inherit.
//! * `/permissions/users` — who holds which role.
//! * `/permissions/grants` — what a role may do.
//!
//! It is a nav section of its own rather than a page inside the admin panel,
//! because managing users is not the same job as designing tables, and the two
//! are held by different people.

pub(crate) mod common;
mod grants;
mod roles;
mod users;

use axum::{
    Router,
    extract::State,
    http::HeaderMap,
    response::{IntoResponse, Redirect, Response},
    routing::get,
};

use crate::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .route("/permissions", get(entry))
        .merge(roles::router())
        .merge(users::router())
        .merge(grants::router())
}

/// The navbar link. It lands on the first section the caller may open, so an
/// account that only manages users never sees a forbidden page on the way in.
async fn entry(State(state): State<AppState>, headers: HeaderMap) -> Response {
    let mut auth = state.auth;
    match common::loader::access(&mut auth, &headers).await {
        Ok(access) if access.can_manage_roles => Redirect::to("/permissions/roles").into_response(),
        Ok(_) => Redirect::to("/permissions/users").into_response(),
        Err(error) => common::logic::load_error(&headers, error),
    }
}

pub(crate) mod common;
pub(crate) mod export;
pub(crate) mod import;

use axum::Router;

use crate::AppState;

pub(crate) fn router() -> Router<AppState> {
    Router::new()
        .merge(export::router())
        .merge(import::router())
}

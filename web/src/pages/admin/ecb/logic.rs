//! Two GETs and no writes. The pipeline is driven by a scheduler inside the
//! server, so there is nothing here for a browser to start or stop — only to
//! watch.

use axum::{
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
};

use crate::{AppState, {i18n::Locale, tr}};

use super::{loader::load_ecb_page, state::LoadError, ui};

/// GET /admin/ecb
pub(crate) async fn page(State(state): State<AppState>, headers: HeaderMap) -> Response {
    match load_ecb_page(state, &headers).await {
        Ok(page) => Html(ui::render_page(&page)).into_response(),
        Err(error) => error_response(&headers, error),
    }
}

/// GET /admin/ecb/status — the status card alone.
///
/// Polled only while a batch is running; the card stops asking for itself once
/// the batch it was watching has finished, because the fragment it swaps in
/// carries no trigger.
pub(crate) async fn status_fragment(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    match load_ecb_page(state, &headers).await {
        Ok(page) => Html(ui::render_status(&page)).into_response(),
        Err(error) => error_response(&headers, error),
    }
}

fn error_response(headers: &HeaderMap, error: LoadError) -> Response {
    match error {
        LoadError::Unauthenticated => Redirect::to("/login").into_response(),
        LoadError::Forbidden => (
            StatusCode::FORBIDDEN,
            Html(ui::render_error(
                Locale::from_headers(headers),
                &tr!(
                    Locale::from_headers(headers),
                    "ecb-forbidden"
                ),
            )),
        )
            .into_response(),
        LoadError::Backend(message) => {
            (
                StatusCode::BAD_GATEWAY,
                Html(ui::render_error(Locale::from_headers(headers), &message)),
            )
                .into_response()
        }
    }
}

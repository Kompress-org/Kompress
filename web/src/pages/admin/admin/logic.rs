use axum::{
    extract::{Query, State},
    http::{HeaderMap, HeaderValue, header},
    response::{Html, IntoResponse, Redirect, Response},
};

use crate::AppState;

use super::{
    loader::load_admin_page,
    state::{AdminSelection, LoadError},
    ui,
};

pub(crate) async fn admin_page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(selection): Query<AdminSelection>,
) -> Response {
    match load_admin_page(state, &headers, selection).await {
        Ok(page) => Html(ui::render_page(&page)).into_response(),
        Err(error) => error_response(&headers, error),
    }
}

pub(crate) async fn admin_workspace(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(selection): Query<AdminSelection>,
) -> Response {
    match load_admin_page(state, &headers, selection).await {
        Ok(page) => Html(ui::render_workspace(&page)).into_response(),
        Err(error) => error_response(&headers, error),
    }
}

pub(crate) async fn logout(headers: HeaderMap) -> Response {
    if let Some(rejection) = crate::services::reject_cross_site(&headers) {
        return rejection;
    }
    let mut response = Html(String::new()).into_response();
    response.headers_mut().insert(
        header::SET_COOKIE,
        HeaderValue::from_static(
            "analytics_token=; Path=/; HttpOnly; SameSite=Strict; Max-Age=0",
        ),
    );
    response
        .headers_mut()
        .insert("hx-redirect", HeaderValue::from_static("/login"));
    response
}

fn error_response(headers: &HeaderMap, error: LoadError) -> Response {
    use crate::{i18n::Locale, tr};
    let locale = Locale::from_headers(headers);
    match error {
        LoadError::Unauthenticated => Redirect::to("/login").into_response(),
        LoadError::Forbidden => (
            axum::http::StatusCode::FORBIDDEN,
            Html(ui::render_error(
                locale,
                &tr!(locale, "admin-forbidden"),
            )),
        )
            .into_response(),
        LoadError::InvalidSelection(message) => (
            axum::http::StatusCode::BAD_REQUEST,
            Html(ui::render_error(locale, &message)),
        )
            .into_response(),
        LoadError::Backend(message) => (
            axum::http::StatusCode::BAD_GATEWAY,
            Html(ui::render_error(locale, &message)),
        )
            .into_response(),
    }
}

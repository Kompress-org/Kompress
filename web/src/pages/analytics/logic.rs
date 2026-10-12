use axum::{
    Form,
    extract::State,
    http::HeaderMap,
    response::{Html, IntoResponse, Response},
};

use crate::{
    AppState,
    services::reject_cross_site,
    ui::{Notice, render},
    {i18n::Locale, tr},
};

use super::{
    loader::{self, LoadError},
    state::{CatalogInput, QueryInput},
    ui,
};

pub(crate) async fn analytics_page(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Html<String> {
    Html(ui::render_page(
        crate::ui::Nav::for_request(state, &headers, "analytics").await,
    ))
}

pub(crate) async fn load_profiles(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Html<String> {
    match loader::load_profiles(state, &headers).await {
        Ok(profiles) => Html(ui::render_profile_options(
            crate::ui::Nav::without_authorization(&headers, ""),
            &profiles,
        )),
        Err(LoadError::Unauthenticated) => Html(ui::render_profile_options_error(
            crate::ui::Nav::without_authorization(&headers, ""),
            &tr!(Locale::from_headers(&headers), "analytics-sign-in"),
        )),
        Err(LoadError::Backend(message)) => Html(ui::render_profile_options_error(
            crate::ui::Nav::without_authorization(&headers, ""),
            &message,
        )),
    }
}

pub(crate) async fn load_catalog(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(input): Form<CatalogInput>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    if input.profile_name.trim().is_empty() {
        return notice(Notice::error(
            Locale::from_headers(&headers),
            &tr!(
                Locale::from_headers(&headers),
                "analytics-err-profile-required"
            ),
        ));
    }
    match loader::load_catalog(state, &headers, input.profile_name).await {
        Ok(catalog) => Html(ui::render_catalog(
            crate::ui::Nav::without_authorization(&headers, ""),
            &catalog,
        ))
        .into_response(),
        Err(error) => load_error(&headers, error, "analytics-action-loading-schema"),
    }
}

pub(crate) async fn run_query(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(input): Form<QueryInput>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    if input.profile_name.trim().is_empty() || input.sql.trim().is_empty() {
        return notice(Notice::error(
            Locale::from_headers(&headers),
            &tr!(
                Locale::from_headers(&headers),
                "analytics-err-input-required"
            ),
        ));
    }
    let result = loader::run_query(
        state,
        &headers,
        input.profile_name,
        input.sql,
        input.max_rows,
    )
    .await;
    match result {
        Ok(output) => {
            match ui::render_result(Locale::from_headers(&headers), &output, &input.chart_type) {
                Ok(html) => Html(html).into_response(),
                Err(message) => notice(Notice::error(Locale::from_headers(&headers), &message)),
            }
        }
        Err(error) => load_error(&headers, error, "analytics-action-running-query"),
    }
}

fn load_error(headers: &HeaderMap, error: LoadError, action_key: &str) -> Response {
    let locale = Locale::from_headers(headers);
    match error {
        LoadError::Unauthenticated => notice(Notice::login_required(
            locale,
            &tr!(
                locale,
                "analytics-not-signed-in",
                "action" => tr!(locale, action_key),
            ),
        )),
        LoadError::Backend(message) => notice(Notice::error(locale, &message)),
    }
}

fn notice(notice: Notice<'_>) -> Response {
    Html(render(&notice)).into_response()
}

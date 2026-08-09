use axum::{
    Form,
    extract::State,
    http::HeaderMap,
    response::{Html, IntoResponse, Response},
};

use crate::{
    AppState,
    ui::{Notice, render},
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
    Html(ui::render_page(loader::load_navigation(state, &headers).await))
}

pub(crate) async fn load_profiles(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Html<String> {
    match loader::load_profiles(state, &headers).await {
        Ok(profiles) => Html(ui::render_profile_options(&profiles)),
        Err(LoadError::Unauthenticated) => Html(ui::render_profile_options_error("Sign in to list the profiles you may read.")),
        Err(LoadError::Backend(message)) => Html(ui::render_profile_options_error(&message)),
    }
}

pub(crate) async fn load_catalog(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(input): Form<CatalogInput>,
) -> Response {
    if input.profile_name.trim().is_empty() {
        return notice(Notice::error("Enter a profile name to load its schema"));
    }
    match loader::load_catalog(state, &headers, input.profile_name).await {
        Ok(catalog) => Html(ui::render_catalog(&catalog)).into_response(),
        Err(error) => load_error(error, "loading the schema"),
    }
}

pub(crate) async fn run_query(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(input): Form<QueryInput>,
) -> Response {
    if input.profile_name.trim().is_empty() || input.sql.trim().is_empty() {
        return notice(Notice::error("Profile name and SQL are required"));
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
        Ok(output) => match ui::render_result(&output, &input.chart_type) {
            Ok(html) => Html(html).into_response(),
            Err(message) => notice(Notice::error(&message)),
        },
        Err(error) => load_error(error, "running a query"),
    }
}

fn load_error(error: LoadError, action: &str) -> Response {
    match error {
        LoadError::Unauthenticated => notice(Notice::login_required(&format!(
            "You are not signed in for {action}."
        ))),
        LoadError::Backend(message) => notice(Notice::error(&message)),
    }
}

fn notice(notice: Notice<'_>) -> Response {
    Html(render(&notice)).into_response()
}

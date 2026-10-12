use axum::{
    Form,
    extract::State,
    http::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};

use crate::{
    AppState,
    i18n::Locale,
    services::{authenticated_request, reject_cross_site},
    ui::FormError,
};

use super::{
    loader::{LoadError, load_page, load_set_page},
    state::{ValidationForm, ValidationSetForm},
    ui,
};

/// The message shown when the page load itself was refused.
const PERMISSION_KEY: &str = "validation-err-permission";

pub(crate) async fn new_field_validation_page(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    render_loaded(
        &headers,
        load_page(state, &headers, ValidationForm::default(), false, None).await,
    )
}

pub(crate) async fn new_validation_rule_page(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    render_loaded(
        &headers,
        load_page(state, &headers, ValidationForm::default(), true, None).await,
    )
}

pub(crate) async fn new_validation_set_page(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    render_set_loaded(
        &headers,
        load_set_page(state, &headers, ValidationSetForm::default(), None).await,
    )
}

pub(crate) async fn save_field_validation(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ValidationForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let submitted = form.clone();
    if let Err(error) = load_page(state.clone(), &headers, submitted, false, None).await {
        return load_failed(&headers, error);
    }
    // A set name turns this into "apply that set to this column" instead of
    // "save these checks on this column".
    if !form.validation_set_name.trim().is_empty() {
        let request = match form.apply_set_request(Locale::from_headers(&headers)) {
            Ok(request) => request,
            Err(message) => return reject(&headers, message),
        };
        let mut validations = state.validations;
        let request = match authenticated_request(&headers, request) {
            Ok(request) => request,
            Err(_) => return Redirect::to("/login").into_response(),
        };
        return answer(
            &headers,
            validations
                .apply_validation_set(request)
                .await
                .map(|response| {
                    let response = response.into_inner();
                    (response.success, response.message)
                }),
        );
    }
    let request = match form.field_request(Locale::from_headers(&headers)) {
        Ok(request) => request,
        Err(message) => return reject(&headers, message),
    };
    let mut validations = state.validations;
    let request = match authenticated_request(&headers, request) {
        Ok(request) => request,
        Err(_) => return Redirect::to("/login").into_response(),
    };
    answer(
        &headers,
        validations
            .update_field_validation(request)
            .await
            .map(|response| {
                let response = response.into_inner();
                (response.success, response.message)
            }),
    )
}

pub(crate) async fn save_validation_rule(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ValidationForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let submitted = form.clone();
    if let Err(error) = load_page(state.clone(), &headers, submitted, true, None).await {
        return load_failed(&headers, error);
    }
    let request = match form.rule_request(Locale::from_headers(&headers)) {
        Ok(request) => request,
        Err(message) => return reject(&headers, message),
    };
    let mut validations = state.validations;
    let request = match authenticated_request(&headers, request) {
        Ok(request) => request,
        Err(_) => return Redirect::to("/login").into_response(),
    };
    answer(
        &headers,
        validations
            .upsert_validation_rule(request)
            .await
            .map(|response| {
                let response = response.into_inner();
                (response.success, response.message)
            }),
    )
}

pub(crate) async fn save_validation_set(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ValidationSetForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let submitted = form.clone();
    if let Err(error) = load_set_page(state.clone(), &headers, submitted, None).await {
        return load_failed(&headers, error);
    }
    let request = match form.request(Locale::from_headers(&headers)) {
        Ok(request) => request,
        Err(message) => return reject(&headers, message),
    };
    let mut validations = state.validations;
    let request = match authenticated_request(&headers, request) {
        Ok(request) => request,
        Err(_) => return Redirect::to("/login").into_response(),
    };
    answer(
        &headers,
        validations
            .upsert_validation_set(request)
            .await
            .map(|response| {
                let response = response.into_inner();
                (response.success, response.message)
            }),
    )
}

/// What every one of these three POSTs does with the backend's answer. The
/// endpoints report a refusal in the body (`success: false`) as readily as
/// through a gRPC status, and both are the same thing to the user.
fn answer(headers: &HeaderMap, outcome: Result<(bool, String), tonic::Status>) -> Response {
    let locale = Locale::from_headers(headers);
    match outcome {
        Ok((true, message)) => Html(ui::render_success(locale, &message)).into_response(),
        Ok((false, message)) => {
            FormError::Rejected(message).into_response(locale, ui::render_error)
        }
        Err(status) => FormError::from_status(&status).into_response(locale, ui::render_error),
    }
}

/// A submission this crate rejected before it reached the backend — a pattern
/// line in the wrong shape, a missing column. It answers exactly like a
/// backend rejection: the form's `hx-target` is the status block either way,
/// and the user has to change something either way.
fn reject(headers: &HeaderMap, message: String) -> Response {
    FormError::Rejected(message).into_response(Locale::from_headers(headers), ui::render_error)
}

fn load_failed(headers: &HeaderMap, error: LoadError) -> Response {
    let locale = Locale::from_headers(headers);
    error
        .into_form_error(locale, PERMISSION_KEY)
        .into_response(locale, ui::render_error)
}

fn render_set_loaded(
    headers: &HeaderMap,
    result: Result<(crate::ui::Nav, ValidationSetForm, Option<String>), LoadError>,
) -> Response {
    match result {
        Ok((nav, form, error)) => {
            Html(ui::render_set_page(nav, &form, error.as_deref())).into_response()
        }
        Err(error) => load_failed(headers, error),
    }
}

fn render_loaded(
    headers: &HeaderMap,
    result: Result<super::state::ValidationPageState, LoadError>,
) -> Response {
    match result {
        Ok(page) => Html(ui::render_page(&page)).into_response(),
        Err(error) => load_failed(headers, error),
    }
}

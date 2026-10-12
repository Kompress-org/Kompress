use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::{Html, IntoResponse, Response},
};
use axum_extra::extract::Form;

use crate::{
    AppState,
    auth::{AssignUserRoleRequest, ResetUserPasswordRequest},
    pages::permissions::common::logic::{load_error, mutate},
    services::authenticated_request,
    {i18n::Locale, tr},
};

use super::{
    loader,
    state::{AssignRoleForm, ResetPasswordForm, Selection},
    ui,
};

const DESTINATION: &str = "/permissions/users?updated=true";

pub(crate) async fn page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(selection): Query<Selection>,
) -> Response {
    match loader::load_page(state, &headers, selection).await {
        Ok(page) => Html(ui::render_page(&page)).into_response(),
        Err(error) => load_error(&headers, error),
    }
}

pub(crate) async fn assign_role(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<AssignRoleForm>,
) -> Response {
    let request_headers = headers.clone();
    let locale = Locale::from_headers(&headers);
    mutate(&headers, DESTINATION, async move {
        let mut auth = state.auth;
        auth.assign_user_role(
            authenticated_request(
                &request_headers,
                AssignUserRoleRequest {
                    username: form.username,
                    role: form.role,
                },
            )
            .map_err(|_| tr!(locale, "perm-err-missing-session"))?,
        )
        .await
        .map_err(|error| error.message().to_string())?;
        Ok(())
    })
    .await
}

pub(crate) async fn reset_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ResetPasswordForm>,
) -> Response {
    let request_headers = headers.clone();
    let locale = Locale::from_headers(&headers);
    mutate(&headers, DESTINATION, async move {
        let mut auth = state.auth;
        auth.reset_user_password(
            authenticated_request(
                &request_headers,
                ResetUserPasswordRequest {
                    username: form.username,
                    new_password: form.new_password,
                    new_password_confirmation: form.new_password_confirmation,
                },
            )
            .map_err(|_| tr!(locale, "perm-err-missing-session"))?,
        )
        .await
        .map_err(|error| error.message().to_string())?;
        Ok(())
    })
    .await
}

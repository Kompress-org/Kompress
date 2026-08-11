use axum::{
    Form,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Response},
};
use tonic::Request;

use crate::{
    AppState,
    auth::{ChangePasswordRequest, LoginRequest},
    services::{authenticated_request, reject_cross_site},
    ui::Nav,
};

use super::{state::{ChangePasswordInput, LoginInput}, ui};

pub(crate) async fn login_page(
    headers: HeaderMap,
) -> Html<String> {
    Html(ui::render_page(Nav::new(&headers, "login")))
}

pub(crate) async fn password_page(headers: HeaderMap) -> Response {
    if authenticated_request(&headers, ()).is_err() {
        return axum::response::Redirect::to("/login").into_response();
    }
    Html(ui::render_password_page(Nav::new(&headers, ""))).into_response()
}

pub(crate) async fn change_password(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(input): Form<ChangePasswordInput>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let request = match authenticated_request(&headers, ChangePasswordRequest {
        current_password: input.current_password,
        new_password: input.new_password,
        new_password_confirmation: input.new_password_confirmation,
    }) {
        Ok(request) => request,
        Err(_) => return axum::response::Redirect::to("/login").into_response(),
    };
    let mut auth = state.auth;
    match auth.change_password(request).await {
        Ok(_) => Html(ui::render_password_success()).into_response(),
        Err(status) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Html(ui::render_password_error(status.message())),
        )
            .into_response(),
    }
}

pub(crate) async fn login(
    State(state): State<AppState>,
    Form(input): Form<LoginInput>,
) -> Response {
    if input.identifier.trim().is_empty() {
        return error(StatusCode::BAD_REQUEST, "Username or email is required");
    }

    let mut client = state.auth;
    let login = match client
        .login(Request::new(LoginRequest {
            identifier: input.identifier,
            password: input.password,
        }))
        .await
    {
        Ok(response) => response.into_inner(),
        Err(status) => return error(StatusCode::UNAUTHORIZED, status.message()),
    };

    let cookie = format!(
        "{}={}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}",
        crate::ui::SESSION_COOKIE,
        login.access_token,
        login.expires_in,
    );
    let Ok(cookie) = HeaderValue::try_from(cookie) else {
        return error(
            StatusCode::BAD_GATEWAY,
            "The server returned an invalid access token",
        );
    };

    let mut response = Html(String::new()).into_response();
    response.headers_mut().insert(header::SET_COOKIE, cookie);
    let destination = if login
        .authorization
        .as_ref()
        .is_some_and(crate::authz::can_open_admin)
    {
        "/admin"
    } else {
        "/"
    };
    response.headers_mut().insert(
        "hx-redirect",
        HeaderValue::from_static(destination),
    );
    response
}

fn error(status: StatusCode, message: &str) -> Response {
    (status, Html(ui::render_error(message))).into_response()
}

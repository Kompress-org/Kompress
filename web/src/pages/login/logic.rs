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
    {i18n::Locale, tr},
    services::{authenticated_request, reject_cross_site},
    ui::Nav,
};

use super::{state::{ChangePasswordInput, LoginInput}, ui};

pub(crate) async fn login_page(
    headers: HeaderMap,
) -> Html<String> {
    Html(ui::render_page(Nav::without_authorization(&headers, "login")))
}

pub(crate) async fn password_page(
    State(state): State<AppState>,
    headers: HeaderMap,
) -> Response {
    if authenticated_request(&headers, ()).is_err() {
        return axum::response::Redirect::to("/login").into_response();
    }
    Html(ui::render_password_page(
        Nav::for_request(state, &headers, "").await,
    ))
    .into_response()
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
        Ok(_) => {
            Html(ui::render_password_success(Locale::from_headers(&headers))).into_response()
        }
        Err(status) => (
            StatusCode::UNPROCESSABLE_ENTITY,
            Html(ui::render_password_error(
                Locale::from_headers(&headers),
                status.message(),
            )),
        )
            .into_response(),
    }
}

pub(crate) async fn login(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(input): Form<LoginInput>,
) -> Response {
    // Logging in is state-changing even though it needs no session: without
    // this, another site can post its own credentials here and silently move
    // the browser into an account the attacker controls. `SameSite=Strict`
    // does not stop it — Strict governs sending the cookie, not setting one.
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    if input.identifier.trim().is_empty() {
        let message = tr!(
            Locale::from_headers(&headers),
            "login-error-identifier-required"
        );
        // 422, not 400: the form parsed fine, its contents were refused —
        // the same class as every other rejected submission in the app.
        return error(
            Locale::from_headers(&headers),
            StatusCode::UNPROCESSABLE_ENTITY,
            &message,
        );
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
        Err(status) => {
            return error(
                Locale::from_headers(&headers),
                StatusCode::UNAUTHORIZED,
                status.message(),
            )
        }
    };

    let cookie = format!(
        "{}={}; Path=/; HttpOnly; SameSite=Strict; Max-Age={}",
        crate::ui::SESSION_COOKIE,
        login.access_token,
        login.expires_in,
    );
    let Ok(cookie) = HeaderValue::try_from(cookie) else {
        return error(
            Locale::from_headers(&headers),
            StatusCode::BAD_GATEWAY,
            &tr!(Locale::from_headers(&headers), "login-error-invalid-token"),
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

fn error(locale: Locale, status: StatusCode, message: &str) -> Response {
    (status, Html(ui::render_error(locale, message))).into_response()
}

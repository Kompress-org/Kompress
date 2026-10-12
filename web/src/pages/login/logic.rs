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
    {i18n::Locale, tr},
};

use super::{
    state::{ChangePasswordInput, LoginInput},
    ui,
};

pub(crate) async fn login_page(headers: HeaderMap) -> Html<String> {
    Html(ui::render_page(Nav::without_authorization(
        &headers, "login",
    )))
}

pub(crate) async fn password_page(State(state): State<AppState>, headers: HeaderMap) -> Response {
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
    let request = match authenticated_request(
        &headers,
        ChangePasswordRequest {
            current_password: input.current_password,
            new_password: input.new_password,
            new_password_confirmation: input.new_password_confirmation,
        },
    ) {
        Ok(request) => request,
        Err(_) => return axum::response::Redirect::to("/login").into_response(),
    };
    let mut auth = state.auth;
    match auth.change_password(request).await {
        Ok(_) => Html(ui::render_password_success(Locale::from_headers(&headers))).into_response(),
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
    let identity = match client
        .get_server_identity(Request::new(crate::auth::GetServerIdentityRequest {}))
        .await
    {
        Ok(response) if response.get_ref().connection_management_version == 2 => {
            response.into_inner().instance_id
        }
        _ => {
            return error(
                Locale::from_headers(&headers),
                StatusCode::BAD_GATEWAY,
                "ERP server identity or session protocol is unavailable",
            );
        }
    };
    if let Ok(expected) = std::env::var("WEB_ERP_SERVER_ID") {
        if identity != expected {
            return error(
                Locale::from_headers(&headers),
                StatusCode::BAD_GATEWAY,
                "ERP server identity changed; credentials were not sent",
            );
        }
    }
    let mut login = match client
        .login(Request::new(LoginRequest {
            identifier: input.identifier,
            password: input.password,
            client: None,
        }))
        .await
    {
        Ok(response) => response.into_inner(),
        Err(status) => {
            return error(
                Locale::from_headers(&headers),
                StatusCode::UNAUTHORIZED,
                status.message(),
            );
        }
    };

    if let Some(challenge) = login.second_factor.take() {
        use crate::auth::{
            CancelSecondFactorRequest, CompleteSecondFactorRequest, SecondFactorProof,
            second_factor_proof::Value, two_factor_auth_client::TwoFactorAuthClient,
        };
        let mut factor = TwoFactorAuthClient::new(state.channel.clone());
        let proof = match (
            input.authenticator_code.trim().is_empty(),
            input.recovery_code.trim().is_empty(),
        ) {
            (false, true) => Value::AuthenticatorCode(input.authenticator_code.trim().into()),
            (true, false) => Value::RecoveryCode(input.recovery_code.trim().into()),
            _ => {
                let _ = factor
                    .cancel_login(Request::new(CancelSecondFactorRequest {
                        token: challenge.token,
                    }))
                    .await;
                return error(
                    Locale::from_headers(&headers),
                    StatusCode::UNAUTHORIZED,
                    "Enter an authenticator code or a recovery code to sign in",
                );
            }
        };
        let verified = match factor
            .complete_login(Request::new(CompleteSecondFactorRequest {
                token: challenge.token.clone(),
                proof: Some(SecondFactorProof { value: Some(proof) }),
            }))
            .await
        {
            Ok(response) => response.into_inner(),
            Err(status) => {
                let _ = factor
                    .cancel_login(Request::new(CancelSecondFactorRequest {
                        token: challenge.token,
                    }))
                    .await;
                return error(
                    Locale::from_headers(&headers),
                    StatusCode::UNAUTHORIZED,
                    status.message(),
                );
            }
        };
        login.session = verified.session;
        if let Some(session) = &login.session {
            let mut request = Request::new(crate::auth::GetAuthorizationRequest {});
            if let Ok(value) = format!("Bearer {}", session.access_token).parse() {
                request.metadata_mut().insert("authorization", value);
                login.authorization = client
                    .get_authorization(request)
                    .await
                    .ok()
                    .map(|r| r.into_inner());
            }
        }
    }
    let Some(credentials) = login.session.clone() else {
        return error(
            Locale::from_headers(&headers),
            StatusCode::BAD_GATEWAY,
            "Server did not issue a session",
        );
    };
    if credentials.server_id != identity {
        return error(
            Locale::from_headers(&headers),
            StatusCode::BAD_GATEWAY,
            "ERP server identity changed during sign-in",
        );
    }
    if credentials.requires_security_setup {
        let mut request = Request::new(crate::auth::LogoutRequest {});
        if let Ok(value) = format!("Bearer {}", credentials.access_token).parse() {
            request.metadata_mut().insert("authorization", value);
            let _ = client.logout(request).await;
        }
        return error(
            Locale::from_headers(&headers),
            StatusCode::FORBIDDEN,
            "Complete your security requirements in the desktop or terminal client. This web client cannot verify SSH combinations.",
        );
    }
    let (key, lifetime) = match crate::connection_management::create(credentials) {
        Ok(saved) => saved,
        Err(message) => {
            return error(
                Locale::from_headers(&headers),
                StatusCode::SERVICE_UNAVAILABLE,
                message,
            );
        }
    };
    let cookie = crate::connection_management::cookie(&key, lifetime);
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
    response
        .headers_mut()
        .insert("hx-redirect", HeaderValue::from_static(destination));
    response
}

fn error(locale: Locale, status: StatusCode, message: &str) -> Response {
    (status, Html(ui::render_error(locale, message))).into_response()
}

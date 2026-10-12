use axum::{
    Form,
    extract::State,
    http::HeaderMap,
    response::{Html, IntoResponse, Response},
};
use tonic::Request;

use crate::{AppState, auth::RegisterRequest, i18n::Locale, services::reject_cross_site, ui::Nav};

use super::{state::RegisterInput, ui};

pub(crate) async fn register_page(headers: HeaderMap) -> Html<String> {
    Html(ui::render_page(Nav::without_authorization(
        &headers, "register",
    )))
}

pub(crate) async fn register(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(input): Form<RegisterInput>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    // Same shaping as the client's `RegisterFormState::try_register`: trim
    // every field, upper-case the country code, and leave the checking to the
    // backend.
    let timezone = input.timezone.trim().to_string();
    let phone_country = input.phone_country.trim().to_ascii_uppercase();

    let mut client = state.auth;
    let registered = match client
        .register(Request::new(RegisterRequest {
            username: input.username.trim().to_string(),
            email: input.email.trim().to_string(),
            password: input.password.trim().to_string(),
            password_confirmation: input.password_confirmation.trim().to_string(),
            timezone: timezone.clone(),
            phone_country: phone_country.clone(),
        }))
        .await
    {
        Ok(response) => response.into_inner(),
        Err(status) => {
            // /register is public, so `Unauthenticated` here is the backend
            // refusing this submission, not a lost session to redirect on.
            let failure = match crate::ui::FormError::from_status(&status) {
                crate::ui::FormError::Unauthenticated => {
                    crate::ui::FormError::Rejected(status.message().to_string())
                }
                other => other,
            };
            return failure.into_response(Locale::from_headers(&headers), ui::render_error);
        }
    };

    // The client reports the registered account back to the user and stays on
    // the form — registering does not sign anyone in.
    Html(ui::render_success(
        Locale::from_headers(&headers),
        &registered,
        &timezone,
        &phone_country,
    ))
    .into_response()
}

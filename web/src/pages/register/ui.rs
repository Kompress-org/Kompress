use askama::Template;

use crate::{
    auth::AuthResponse,
    {i18n::Locale, tr},
    ui::{Alert, Nav, render},
};

use super::suggestions;

/// GET /register
#[derive(Template)]
#[template(path = "pages/register/register.html")]
struct RegisterPage {
    nav: Nav,
    timezones: Vec<String>,
    phone_countries: Vec<String>,
}

pub(crate) fn render_page(nav: Nav) -> String {
    render(&RegisterPage {
        nav,
        timezones: suggestions::timezones(),
        phone_countries: suggestions::phone_countries(),
    })
}

/// POST /register — the #register-status swap when the account was created.
/// The lines are the client's success dialog, field for field.
pub(crate) fn render_success(
    locale: Locale,
    registered: &AuthResponse,
    timezone: &str,
    phone_country: &str,
) -> String {
    let message = tr!(
        locale,
        "register-success-message",
        "id" => registered.id.to_string(),
        "username" => registered.username.clone(),
        "email" => registered.email.clone(),
        "role" => registered.role.clone(),
        "timezone" => timezone.to_string(),
        "phone_country" => phone_country.to_string(),
    );
    render(&Alert::success(
        locale,
        &tr!(locale, "register-success-title"),
        &message,
    ))
}

/// POST /register — the #register-status swap when the backend refused.
pub(crate) fn render_error(locale: Locale, message: &str) -> String {
    render(&Alert::error(
        locale,
        &tr!(locale, "register-error-title"),
        message,
    ))
}

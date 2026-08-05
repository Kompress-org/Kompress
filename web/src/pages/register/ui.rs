use askama::Template;

use crate::{
    auth::AuthResponse,
    ui::{Alert, Nav, render},
};

use super::suggestions;

/// GET /register
#[derive(Template)]
#[template(path = "pages/register/register.html")]
struct RegisterPage {
    nav: Nav,
    roles: &'static [&'static str],
    timezones: Vec<String>,
    phone_countries: Vec<String>,
}

pub(crate) fn render_page(nav: Nav) -> String {
    render(&RegisterPage {
        nav,
        roles: suggestions::ROLES,
        timezones: suggestions::timezones(),
        phone_countries: suggestions::phone_countries(),
    })
}

/// POST /register — the #register-status swap when the account was created.
/// The lines are the client's success dialog, field for field.
pub(crate) fn render_success(
    registered: &AuthResponse,
    timezone: &str,
    phone_country: &str,
) -> String {
    let message = format!(
        "User ID: {}\nUsername: {}\nEmail: {}\nRole: {}\nTimezone: {}\nPhone country: {}",
        registered.id,
        registered.username,
        registered.email,
        registered.role,
        timezone,
        phone_country,
    );
    render(&Alert::success(
        "Registration successful. You can sign in now.",
        &message,
    ))
}

/// POST /register — the #register-status swap when the backend refused.
pub(crate) fn render_error(message: &str) -> String {
    render(&Alert::error("Could not register", message))
}

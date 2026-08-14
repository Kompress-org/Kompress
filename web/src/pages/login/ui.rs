use askama::Template;

use crate::{i18n::Locale, tr};
use crate::ui::{Alert, Nav, render};

/// GET /login
#[derive(Template)]
#[template(path = "pages/login/login.html")]
struct LoginPage {
    nav: Nav,
}

pub(crate) fn render_page(nav: Nav) -> String {
    render(&LoginPage { nav })
}

/// POST /login — the #login-status swap when the credentials are rejected.
pub(crate) fn render_error(locale: Locale, message: &str) -> String {
    render(&Alert::error(
        locale,
        &tr!(locale, "login-error-title"),
        message,
    ))
}

#[derive(Template)]
#[template(path = "pages/login/password.html")]
struct PasswordPage {
    nav: Nav,
}

pub(crate) fn render_password_page(nav: Nav) -> String {
    render(&PasswordPage { nav })
}

pub(crate) fn render_password_error(locale: Locale, message: &str) -> String {
    render(&Alert::error(
        locale,
        &tr!(locale, "password-error-title"),
        message,
    ))
}

pub(crate) fn render_password_success(locale: Locale) -> String {
    render(&Alert::success(
        locale,
        &tr!(locale, "password-success-title"),
        &tr!(locale, "password-changed-message"),
    ))
}

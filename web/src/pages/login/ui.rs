use askama::Template;

use crate::ui::{Alert, Nav, render};

/// GET /login
#[derive(Template)]
#[template(path = "pages/login/login.html")]
struct LoginPage {
    nav: Nav,
    permissions_changed: bool,
    initial_password_set: bool,
}

pub(crate) fn render_page(
    nav: Nav,
    permissions_changed: bool,
    initial_password_set: bool,
) -> String {
    render(&LoginPage {
        nav,
        permissions_changed,
        initial_password_set,
    })
}

/// POST /login — the #login-status swap when the credentials are rejected.
pub(crate) fn render_error(message: &str) -> String {
    render(&Alert::error("Could not sign in", message))
}

#[derive(Template)]
#[template(path = "pages/login/initial_password.html")]
struct InitialPasswordPage {
    nav: Nav,
}

pub(crate) fn render_initial_password_page(nav: Nav) -> String {
    render(&InitialPasswordPage { nav })
}

pub(crate) fn render_initial_password_error(message: &str) -> String {
    render(&Alert::error("Could not claim the bootstrap account", message))
}

use askama::Template;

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
pub(crate) fn render_error(message: &str) -> String {
    render(&Alert::error("Could not sign in", message))
}

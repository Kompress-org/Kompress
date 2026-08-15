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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::auth::{AuthorizationSnapshot, Permission};

    /// The password page is not itself a nav entry, which is exactly why it
    /// once rendered with an unresolved `Nav` and lost every capability link
    /// in the navbar. It carries the same navbar as any other page.
    #[test]
    fn the_password_page_carries_the_navbar_the_signed_in_user_has_earned() {
        let authorization = AuthorizationSnapshot {
            role: "admin".to_string(),
            permissions: vec![Permission {
                object: crate::authz::STRUCT_TABLE.to_string(),
                action: crate::authz::MANAGE.to_string(),
            }],
        };
        let nav = Nav::from_authorization(
            &axum::http::HeaderMap::new(),
            "",
            &authorization,
        );

        let rendered = render_password_page(nav);

        assert!(rendered.contains("href=\"/admin\""), "{rendered}");
        assert!(!rendered.contains("href=\"/login\""), "{rendered}");
    }
}

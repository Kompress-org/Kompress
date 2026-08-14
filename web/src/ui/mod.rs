//! The page shell: navbar, layouts, and the status blocks every page reuses.
//!
//! `templates/` mirrors `src/` directory for directory, so this module's
//! markup is in `templates/ui/` and a page's markup is in
//! `templates/<the page's path under src>/`.

use askama::Template;
use axum::http::HeaderMap;

pub(crate) const SESSION_COOKIE: &str = "analytics_token";

/// Navbar state. Every full-page template struct carries one of these, because
/// `ui/base.html` renders `ui/navbar.html` unconditionally.
#[derive(Clone, Debug)]
pub(crate) struct Nav {
    // Used by templates as they are migrated to Fluent. It is intentionally
    // present before the first template string is converted.
    #[allow(dead_code)]
    pub locale: crate::i18n::Locale,
    pub authenticated: bool,
    pub role: String,
    pub can_admin: bool,
    pub can_permissions: bool,
    pub can_import: bool,
    pub can_export: bool,
    pub can_ecb: bool,
    pub active: &'static str,
}

impl Nav {
    /// `active` is the nav link to highlight: `"admin"`, `"permissions"`,
    /// `"analytics"`, `"login"`, or `""` for pages that are not themselves nav
    /// entries.
    pub(crate) fn new(headers: &HeaderMap, active: &'static str) -> Self {
        Self {
            locale: crate::i18n::Locale::from_headers(headers),
            authenticated: crate::cookie_value(headers, SESSION_COOKIE).is_some(),
            role: String::new(),
            can_admin: false,
            can_permissions: false,
            can_import: false,
            can_export: false,
            can_ecb: false,
            active,
        }
    }

    #[allow(dead_code)]
    pub(crate) fn language(&self) -> &'static str {
        self.locale.code()
    }

    #[allow(dead_code)]
    pub(crate) fn tr(&self, key: &str) -> String {
        self.locale.lookup(key)
    }

    /// Like [`Self::tr`], but interpolates named `{ $name }` placeholders.
    /// Values are strings; a template needing a *number* (for Fluent plural
    /// selection) should have the label built in Rust instead, where the
    /// `tr!` macro accepts `i64` arguments.
    #[allow(dead_code)]
    pub(crate) fn tr_args(&self, key: &str, args: &[(&str, String)]) -> String {
        use std::{borrow::Cow, collections::HashMap};
        let map: HashMap<Cow<'static, str>, fluent_templates::fluent_bundle::FluentValue<'_>> =
            args.iter()
                .map(|(name, value)| (Cow::Owned(name.to_string()), value.clone().into()))
                .collect();
        self.locale.lookup_args(key, &map)
    }

    /// Translates a key with one numeric argument, for Fluent plural
    /// selection (`{ $count -> [one] … *[other] … }`).
    #[allow(dead_code)]
    pub(crate) fn tr_count(&self, key: &str, name: &str, count: &i64) -> String {
        use std::{borrow::Cow, collections::HashMap};
        let mut map: HashMap<
            Cow<'static, str>,
            fluent_templates::fluent_bundle::FluentValue<'_>,
        > = HashMap::new();
        map.insert(Cow::Owned(name.to_string()), (*count).into());
        self.locale.lookup_args(key, &map)
    }

    pub(crate) fn with_authorization(
        mut self,
        authorization: &crate::auth::AuthorizationSnapshot,
    ) -> Self {
        self.role = authorization.role.clone();
        self.can_admin = crate::authz::can_open_admin(authorization);
        // Permissions is its own nav section, so it is not gated on the admin
        // panel: managing either roles or users is enough to open it.
        self.can_permissions = crate::authz::can_manage(authorization, crate::authz::STRUCT_ROLE)
            || crate::authz::can_manage(authorization, crate::authz::STRUCT_USER);
        self.can_import = authorization.permissions.iter().any(|permission| {
            permission.action == "insert" && permission.object.starts_with("data:")
        });
        self.can_export = authorization.permissions.iter().any(|permission| {
            permission.action == "read" && permission.object.starts_with("data:")
        });
        self.can_ecb = crate::authz::can_read_ecb(authorization);
        self
    }
}

impl Default for Nav {
    fn default() -> Self {
        Self {
            locale: crate::i18n::Locale::default(),
            authenticated: false,
            role: String::new(),
            can_admin: false,
            can_permissions: false,
            can_import: false,
            can_export: false,
            can_ecb: false,
            active: "",
        }
    }
}

/// The swap target every form POST answers with. An error carries the dialog
/// that puts the message in front of the user; see `ui/alert_fragment.html`.
#[derive(Template)]
#[template(path = "ui/alert_fragment.html")]
pub(crate) struct Alert<'a> {
    /// The request's language, which the shared alert/dialog markup needs for
    /// its own chrome (the dismiss aria-label, the "Back to the form" button).
    locale: crate::i18n::Locale,
    success: bool,
    title: &'a str,
    message: &'a str,
}

impl<'a> Alert<'a> {
    pub(crate) fn error(locale: crate::i18n::Locale, title: &'a str, message: &'a str) -> Self {
        Self {
            locale,
            success: false,
            title,
            message,
        }
    }

    pub(crate) fn success(locale: crate::i18n::Locale, title: &'a str, message: &'a str) -> Self {
        Self {
            locale,
            success: true,
            title,
            message,
        }
    }
}

/// A one-line notice, for places where the alert card is too heavy.
#[derive(Template)]
#[template(path = "ui/notice.html")]
pub(crate) struct Notice<'a> {
    locale: crate::i18n::Locale,
    error: bool,
    message: &'a str,
    login_link: bool,
}

impl<'a> Notice<'a> {
    pub(crate) fn error(locale: crate::i18n::Locale, message: &'a str) -> Self {
        Self {
            locale,
            error: true,
            message,
            login_link: false,
        }
    }

    pub(crate) fn login_required(locale: crate::i18n::Locale, message: &'a str) -> Self {
        Self {
            locale,
            error: true,
            message,
            login_link: true,
        }
    }
}

/// Standalone page for load failures that are not worth a redirect.
#[derive(Template)]
#[template(path = "ui/error.html")]
pub(crate) struct ErrorPage<'a> {
    pub nav: Nav,
    pub heading: &'a str,
    pub message: &'a str,
}

/// Renders a template, or a plain error paragraph if the template itself
/// fails. Askama only fails on `fmt` errors, so this is a formality.
pub(crate) fn render<T: Template>(template: &T) -> String {
    template
        .render()
        .unwrap_or_else(|error| format!("<p class=\"error\">Template error: {error}</p>"))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every form on the site answers through `Alert`, so this is the one
    /// place that decides a failure cannot go unnoticed.
    #[test]
    fn a_failed_form_gets_a_dialog_and_a_successful_one_does_not() {
        let failure = render(&Alert::error(
            crate::i18n::Locale::default(),
            "Could not save",
            "A name is required.",
        ));
        assert!(!failure.contains("Template error"), "{failure}");
        assert!(failure.contains(r#"role="alert""#));
        assert!(failure.contains(r#"role="dialog""#));
        // Once in the inline alert, once in the dialog.
        assert_eq!(failure.matches("A name is required.").count(), 2);

        // A success only asks the toast stack in `ui/base.html` to show it: it
        // dismisses itself, so it neither blocks the page nor stays behind in
        // the layout, and it renders nothing of its own here.
        let success = render(&Alert::success(
            crate::i18n::Locale::default(),
            "Saved",
            "Two rows written.",
        ));
        assert!(!success.contains("Template error"), "{success}");
        assert!(success.contains("$dispatch('notify'"));
        assert!(success.contains(r#"data-message="Two rows written.""#));
        assert!(!success.contains(r#"role="dialog""#));
        assert!(!success.contains(r#"role="alert""#));
    }
}

use crate::{i18n::Locale, tr};
use crate::ui::{Alert, ErrorPage, Nav, render};

pub(crate) fn render_error(locale: Locale, message: &str) -> String {
    render(&ErrorPage {
        nav: Nav::default(),
        heading: &tr!(locale, "perm-unavailable-title"),
        message,
    })
}

pub(crate) fn render_mutation_error(locale: Locale, message: &str) -> String {
    render(&Alert::error(
        locale,
        &tr!(locale, "perm-update-error"),
        message,
    ))
}

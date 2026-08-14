use askama::Template;

use crate::{i18n::Locale, tr};
use crate::ui::{Alert, Nav, render};

use super::state::{ValidationPageState, ValidationSetForm};

/// GET /admin/validation/new
#[derive(Template)]
#[template(path = "pages/add_validation/field.html")]
struct FieldValidationPage<'a> {
    nav: Nav,
    page: &'a ValidationPageState,
}

/// GET /admin/validation/rules/new
#[derive(Template)]
#[template(path = "pages/add_validation/rule.html")]
struct ValidationRulePage<'a> {
    nav: Nav,
    page: &'a ValidationPageState,
}

/// GET /admin/validation/sets/new
#[derive(Template)]
#[template(path = "pages/add_validation/set.html")]
struct ValidationSetPage<'a> {
    nav: Nav,
    form: &'a ValidationSetForm,
    error: Option<&'a str>,
}

pub(crate) fn render_page(page: &ValidationPageState) -> String {
    let nav = page.nav.clone();
    if page.reusable_rule {
        render(&ValidationRulePage { nav, page })
    } else {
        render(&FieldValidationPage { nav, page })
    }
}

pub(crate) fn render_set_page(nav: Nav, form: &ValidationSetForm, error: Option<&str>) -> String {
    render(&ValidationSetPage { nav, form, error })
}

/// The #submission-status swaps for all three validation POST endpoints.
pub(crate) fn render_error(locale: Locale, message: &str) -> String {
    render(&Alert::error(
        locale,
        &tr!(locale, "validation-error-title"),
        message,
    ))
}

pub(crate) fn render_success(locale: Locale, message: &str) -> String {
    render(&Alert::success(
        locale,
        &tr!(locale, "validation-success-title"),
        message,
    ))
}

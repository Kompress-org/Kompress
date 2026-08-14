use askama::Template;

use crate::{i18n::Locale, tr};
use crate::ui::{Alert, Nav, render};

use super::state::ExportPageState;

/// GET /admin/export
#[derive(Template)]
#[template(path = "pages/import_export/export/export.html")]
struct ExportPage<'a> {
    nav: Nav,
    page: &'a ExportPageState,
}

pub(crate) fn render_page(page: &ExportPageState) -> String {
    render(&ExportPage {
        nav: page.nav.clone(),
        page,
    })
}

/// POST /admin/export.csv — shown only when the download cannot be produced.
pub(crate) fn render_error(locale: Locale, message: &str) -> String {
    render(&Alert::error(
        locale,
        &tr!(locale, "export-error-title"),
        message,
    ))
}

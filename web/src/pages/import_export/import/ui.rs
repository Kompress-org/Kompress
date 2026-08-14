use askama::Template;

use crate::{i18n::Locale, tr};
use crate::ui::{Alert, Nav, render};

use super::state::ImportPageState;

/// GET /admin/import
#[derive(Template)]
#[template(path = "pages/import_export/import/import.html")]
struct ImportPage<'a> {
    nav: Nav,
    page: &'a ImportPageState,
}

pub(crate) fn render_page(page: &ImportPageState) -> String {
    render(&ImportPage {
        nav: page.nav.clone(),
        page,
    })
}

/// POST /admin/import — the #submission-status swaps.
pub(crate) fn render_error(locale: Locale, message: &str) -> String {
    render(&Alert::error(
        locale,
        &tr!(locale, "import-error-title"),
        message,
    ))
}

pub(crate) fn render_success(
    locale: Locale,
    inserted: usize,
    source_rows: usize,
    table_count: usize,
) -> String {
    let message = tr!(
        locale,
        "import-success-message",
        "inserted" => inserted as i64,
        "source_rows" => source_rows as i64,
        "table_count" => table_count as i64,
    );
    render(&Alert::success(
        locale,
        &tr!(locale, "import-success-title"),
        &message,
    ))
}

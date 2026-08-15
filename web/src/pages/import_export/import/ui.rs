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
    /// `None` on a fresh page: the included fields template shows its
    /// "normalized" line only after a rewrite has actually run.
    changed: Option<bool>,
}

/// POST /admin/import/normalize — the form comes back with the rewritten CSV
/// in it, so the user reads what changed before importing anything.
#[derive(Template)]
#[template(path = "pages/import_export/import/fields.html")]
struct ImportFields<'a> {
    nav: Nav,
    page: &'a ImportPageState,
    /// Whether the rewrite actually changed the text, so a file that was
    /// already exact says so instead of looking like it was edited.
    changed: Option<bool>,
}

pub(crate) fn render_page(page: &ImportPageState) -> String {
    render(&ImportPage {
        nav: page.nav.clone(),
        page,
        changed: None,
    })
}

pub(crate) fn render_normalized(page: &ImportPageState, changed: bool) -> String {
    render(&ImportFields {
        nav: page.nav.clone(),
        page,
        changed: Some(changed),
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
    ignored_system_columns: &[String],
) -> String {
    let mut message = tr!(
        locale,
        "import-success-message",
        "inserted" => inserted as i64,
        "source_rows" => source_rows as i64,
        "table_count" => table_count as i64,
    );
    // What the file said and what was written differ here, so the result says
    // so rather than leaving the user to assume their ids came across.
    if !ignored_system_columns.is_empty() {
        message.push('\n');
        message.push_str(&tr!(
            locale,
            "import-success-ignored-system",
            "columns" => ignored_system_columns.join(", "),
        ));
    }
    render(&Alert::success(
        locale,
        &tr!(locale, "import-success-title"),
        &message,
    ))
}

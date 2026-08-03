use askama::Template;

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
pub(crate) fn render_error(message: &str) -> String {
    render(&Alert::error("Could not import CSV", message))
}

pub(crate) fn render_success(inserted: usize, source_rows: usize, table_count: usize) -> String {
    let message = format!(
        "Inserted {inserted} record(s) from {source_rows} CSV row(s) across {table_count} table(s)."
    );
    render(&Alert::success("Import complete", &message))
}

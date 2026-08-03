use askama::Template;

use crate::ui::{Alert, Nav, render};

use super::state::AddTablePageState;

/// GET /admin/tables/new
#[derive(Template)]
#[template(path = "pages/add_table/add_table.html")]
struct AddTablePage<'a> {
    nav: Nav,
    page: &'a AddTablePageState,
}

pub(crate) fn render_page(page: &AddTablePageState) -> String {
    render(&AddTablePage {
        nav: page.nav.clone(),
        page,
    })
}

/// POST /admin/tables — the #submission-status swap.
pub(crate) fn render_submission_error(message: &str) -> String {
    render(&Alert::error("Could not create the table", message))
}

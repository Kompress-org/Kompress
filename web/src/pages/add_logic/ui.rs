use askama::Template;

use crate::ui::{Alert, Nav, render};

use super::state::AddLogicPageState;

/// GET /admin/logic/new
#[derive(Template)]
#[template(path = "pages/add_logic/add_logic.html")]
struct AddLogicPage<'a> {
    nav: Nav,
    page: &'a AddLogicPageState,
}

pub(crate) fn render_page(page: &AddLogicPageState) -> String {
    render(&AddLogicPage {
        nav: page.nav.clone(),
        page,
    })
}

/// POST /admin/logic — the #submission-status swaps.
pub(crate) fn render_submission_error(message: &str) -> String {
    render(&Alert::error("Could not save the logic", message))
}

pub(crate) fn render_success(id: i64, warnings: &str) -> String {
    let message = if warnings.trim().is_empty() {
        format!("Script #{id} was saved.")
    } else {
        format!("Script #{id} was saved. Warnings: {warnings}")
    };
    render(&Alert::success("Logic saved", &message))
}

use crate::ui::{Alert, ErrorPage, Nav, render};

pub(crate) fn render_error(message: &str) -> String {
    render(&ErrorPage {
        nav: Nav::default(),
        heading: "Permissions unavailable",
        message,
    })
}

pub(crate) fn render_mutation_error(message: &str) -> String {
    render(&Alert::error("Could not update permissions", message))
}

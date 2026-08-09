use askama::Template;

use crate::ui::{ErrorPage, Nav, render};

use super::state::AdminPageState;

/// GET /admin
#[derive(Template)]
#[template(path = "pages/admin/admin/admin.html")]
struct AdminPage<'a> {
    nav: Nav,
    page: &'a AdminPageState,
}

/// GET /admin/workspace — the HTMX swap for the three-pane browser.
#[derive(Template)]
#[template(path = "pages/admin/admin/workspace.html")]
struct AdminWorkspace<'a> {
    page: &'a AdminPageState,
}

pub(crate) fn render_page(page: &AdminPageState) -> String {
    render(&AdminPage {
        nav: page.nav.clone(),
        page,
    })
}

pub(crate) fn render_workspace(page: &AdminPageState) -> String {
    render(&AdminWorkspace { page })
}

pub(crate) fn render_error(message: &str) -> String {
    render(&ErrorPage {
        nav: Nav::default(),
        heading: "Admin panel unavailable",
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dashboard_links_every_admin_action() {
        // The admin page is only reachable with a session, so the navbar
        // shows the role badge and the log-out button.
        let nav = Nav {
            authenticated: true,
            role: "admin".to_string(),
            can_admin: true,
            can_import: false,
            can_export: false,
            active: "admin",
        };
        let page = AdminPageState {
            nav,
            profiles: Vec::new(),
            selected_profile: None,
            tables: Vec::new(),
            selected_table: None,
            columns: Vec::new(),
            can_manage_tables: true,
            can_manage_scripts: true,
            can_manage_validations: true,
            can_manage_permissions: true,
            can_export: true,
        };
        let html = render_page(&page);
        for route in [
            "/admin/table-definition",
            "/admin/tables/new",
            "/admin/logic/new",
            "/admin/validation/new",
            "/admin/validation/sets/new",
            "/admin/export",
            "/admin/permissions",
            "/logout",
        ] {
            assert!(html.contains(route), "missing admin action route {route}");
        }
    }
}

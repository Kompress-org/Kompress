use askama::Template;

use crate::{i18n::Locale, tr};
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
    nav: Nav,
    page: &'a AdminPageState,
}

pub(crate) fn render_page(page: &AdminPageState) -> String {
    render(&AdminPage {
        nav: page.nav.clone(),
        page,
    })
}

pub(crate) fn render_workspace(page: &AdminPageState) -> String {
    render(&AdminWorkspace {
        nav: page.nav.clone(),
        page,
    })
}

pub(crate) fn render_error(locale: Locale, message: &str) -> String {
    render(&ErrorPage {
        nav: Nav::default(),
        heading: &tr!(locale, "admin-unavailable-title"),
        message,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// What this deployment's server happens to call the shared profile. The
    /// page is handed the name rather than knowing it, so the tests spell it
    /// once here.
    const SHARED_PROFILE: &str = "global";

    #[test]
    fn dashboard_links_every_admin_action() {
        // The admin page is only reachable with a session, so the navbar
        // shows the role badge and the log-out button.
        let nav = Nav {
            locale: Default::default(),
            authenticated: true,
            role: "admin".to_string(),
            can_admin: true,
            can_permissions: true,
            can_import: false,
            can_export: false,
            can_exchange_rates: false,
            active: "admin",
        };
        let page = AdminPageState {
            nav,
            profiles: Vec::new(),
            shared_profile: SHARED_PROFILE.to_string(),
            selected_profile: None,
            tables: Vec::new(),
            selected_table: None,
            columns: Vec::new(),
            can_manage_tables: true,
            can_manage_scripts: true,
            can_manage_validations: true,
            can_import: true,
            can_export: true,
            can_exchange_rates: true,
        };
        let html = render_page(&page);
        for route in [
            "/admin/tables/new",
            "/admin/logic/new",
            "/admin/validation/new",
            "/admin/validation/sets/new",
            "/admin/import",
            "/admin/export",
            "/admin/exchange-rates",
            "/logout",
        ] {
            assert!(html.contains(route), "missing admin action route {route}");
        }
    }

    #[test]
    fn the_profiles_pane_offers_the_global_scope() {
        use crate::pages::admin::admin::state::ProfileView;

        let page = AdminPageState {
            nav: Nav::default(),
            profiles: vec![
                ProfileView {
                    label: "Global".to_string(),
                    scope: SHARED_PROFILE.to_string(),
                    table_count: 2,
                    global: true,
                },
                ProfileView {
                    label: "books".to_string(),
                    scope: "books".to_string(),
                    table_count: 5,
                    global: false,
                },
            ],
            shared_profile: SHARED_PROFILE.to_string(),
            selected_profile: Some(SHARED_PROFILE.to_string()),
            tables: Vec::new(),
            selected_table: None,
            columns: Vec::new(),
            can_manage_tables: true,
            can_manage_scripts: true,
            can_manage_validations: true,
            can_import: true,
            can_export: true,
            can_exchange_rates: true,
        };

        let html = render_workspace(&page);
        assert!(html.contains(r#"name="profile" value="global""#));
        assert!(html.contains("shared by every profile"));
        // Selecting it marks it, and its empty state names the global scope
        // rather than a profile that has no tables.
        assert!(html.contains("browser-item selected"));
        assert!(html.contains("There are no global tables."));
    }

    /// Selecting a table has to put what can be done to it on the screen. It
    /// is the only way in: these pages take their selection from the URL, and
    /// nobody is going to type one.
    #[test]
    fn selecting_a_table_shows_what_can_be_done_to_it() {
        use crate::pages::admin::admin::state::TableView;

        let page = AdminPageState {
            nav: Nav::default(),
            profiles: Vec::new(),
            shared_profile: SHARED_PROFILE.to_string(),
            selected_profile: Some("books".to_string()),
            tables: vec![TableView {
                name: "invoice".to_string(),
                depends_on: Vec::new(),
                row_display_columns: vec!["number".to_string()],
                table_kind: crate::definitions::table_definition::ManagedTableKind::Dynamic,
            }],
            selected_table: Some("invoice".to_string()),
            columns: Vec::new(),
            can_manage_tables: true,
            can_manage_scripts: true,
            can_manage_validations: true,
            can_import: true,
            can_export: true,
            can_exchange_rates: true,
        };

        let html = render_workspace(&page);
        for route in [
            "/admin/tables/columns/add?profile=books&table=invoice",
            "/admin/tables/presentation?profile=books&table=invoice",
            "/admin/tables/delete?profile=books&table=invoice",
            "/admin/tables/new?profile=books",
            "/admin/profiles/copy?profile=books",
        ] {
            assert!(html.contains(route), "missing {route}\n{html}");
        }
    }

    /// A global table is picked in the global scope, and the actions offered
    /// for it carry that scope. The page they lead to has to accept it — see
    /// `the_delete_page_accepts_a_global_table` for the other half of this.
    #[test]
    fn a_global_table_is_offered_the_same_actions() {
        use crate::pages::admin::admin::state::TableView;

        let page = AdminPageState {
            nav: Nav::default(),
            profiles: Vec::new(),
            shared_profile: SHARED_PROFILE.to_string(),
            selected_profile: Some(SHARED_PROFILE.to_string()),
            tables: vec![TableView {
                name: "currencies".to_string(),
                depends_on: Vec::new(),
                row_display_columns: vec!["code".to_string()],
                table_kind: crate::definitions::table_definition::ManagedTableKind::Dynamic,
            }],
            selected_table: Some("currencies".to_string()),
            columns: Vec::new(),
            can_manage_tables: true,
            can_manage_scripts: true,
            can_manage_validations: true,
            can_import: true,
            can_export: true,
            can_exchange_rates: true,
        };

        let html = render_workspace(&page);
        assert!(
            html.contains("/admin/tables/delete?profile=global&table=currencies"),
            "{html}"
        );
        assert!(html.contains("/admin/tables/new?global=true"));
    }

    #[test]
    fn system_columns_render_after_the_user_defined_ones() {
        let column = |name: &str, system: bool| crate::pages::admin::admin::state::ColumnView {
            name: name.to_string(),
            data_type: "TEXT".to_string(),
            nullable: true,
            primary_key: false,
            quantity_ledger: false,
            system,
        };
        let page = AdminPageState {
            nav: Nav::default(),
            profiles: Vec::new(),
            shared_profile: SHARED_PROFILE.to_string(),
            selected_profile: Some("books".to_string()),
            tables: Vec::new(),
            selected_table: Some("invoice".to_string()),
            // The backend reports the physical order, system columns first.
            columns: vec![
                column("id", true),
                column("title", false),
                column("created_at", true),
            ],
            can_manage_tables: true,
            can_manage_scripts: true,
            can_manage_validations: true,
            can_import: true,
            can_export: true,
            can_exchange_rates: true,
        };

        let html = render_workspace(&page);
        let title = html.find(">title<").expect("the user column is rendered");
        let label = html
            .find("System columns")
            .expect("the system group is labelled");
        let id = html.find(">id<").expect("the system column is rendered");
        assert!(title < label && label < id, "system columns must trail");
    }
}

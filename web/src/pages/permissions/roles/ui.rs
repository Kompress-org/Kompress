use askama::Template;

use crate::ui::{Nav, render};

use super::state::RolesPage;

/// GET /permissions/roles
#[derive(Template)]
#[template(path = "pages/permissions/roles/roles.html")]
struct RolesTemplate<'a> {
    nav: Nav,
    page: &'a RolesPage,
}

pub(crate) fn render_page(page: &RolesPage) -> String {
    render(&RolesTemplate {
        nav: page.nav.clone(),
        page,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::permissions::{
        common::state::Tabs,
        roles::state::{RoleRow, RolesPage},
    };

    #[test]
    fn the_role_list_offers_creation_and_holds_back_deletion_of_a_role_in_use() {
        let page = RolesPage {
            nav: Nav {
                locale: Default::default(),
                authenticated: true,
                role: "admin".to_string(),
                can_admin: true,
                can_permissions: true,
                can_import: false,
                can_export: false,
                can_exchange_rates: true,
                active: "permissions",
            },
            tabs: Tabs {
                active: "roles",
                can_manage_roles: true,
                can_manage_users: true,
            },
            roles: vec![
                RoleRow {
                    name: "sales".to_string(),
                    kind: "data".to_string(),
                    parent: "guest".to_string(),
                    built_in: false,
                    users: Some(2),
                    editable: true,
                },
                RoleRow {
                    name: "temp".to_string(),
                    kind: "data".to_string(),
                    parent: String::new(),
                    built_in: false,
                    users: Some(0),
                    editable: true,
                },
            ],
            parents: vec!["sales".to_string()],
            updated: false,
        };

        let html = render_page(&page);
        assert!(!html.contains("Template error"), "{html}");
        assert!(html.contains("/permissions/roles/create"));
        // The unused role can go; the one two people hold says why it cannot.
        assert!(html.contains(r#"value="temp""#));
        assert!(html.contains("still assigned"));
        // Every role links straight to the tab that edits what it may do.
        assert!(html.contains("/permissions/grants?role=sales"));
    }
}

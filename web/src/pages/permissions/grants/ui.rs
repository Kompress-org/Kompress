use askama::Template;

use crate::ui::{Nav, render};

use super::state::GrantsPage;

/// GET /permissions/grants
#[derive(Template)]
#[template(path = "pages/permissions/grants/grants.html")]
struct GrantsTemplate<'a> {
    nav: Nav,
    page: &'a GrantsPage,
}

pub(crate) fn render_page(page: &GrantsPage) -> String {
    render(&GrantsTemplate {
        nav: page.nav.clone(),
        page,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::permissions::{
        common::state::Tabs,
        grants::state::{ACTIONS, Cell, GrantsPage, ObjectGroup, ObjectRow, RoleOption},
    };

    fn cells(allowed: &[&str], direct: &[&str], inherited: &[&str]) -> Vec<Cell> {
        ACTIONS
            .iter()
            .map(|action| Cell {
                action: (*action).to_string(),
                allowed: allowed.contains(action),
                direct: direct.contains(action),
                inherited: inherited.contains(action),
            })
            .collect()
    }

    fn page() -> GrantsPage {
        GrantsPage {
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
                active: "grants",
                can_manage_roles: true,
                can_manage_users: true,
            },
            roles: vec![RoleOption {
                name: "sales".to_string(),
                parent: "guest".to_string(),
            }],
            selected_role: "sales".to_string(),
            selected_parent: "guest".to_string(),
            selected_is_structural: false,
            groups: vec![
                ObjectGroup {
                    title: "Everything".to_string(),
                    global: true,
                    rows: vec![ObjectRow {
                        object: "data:*".to_string(),
                        label: "All tables".to_string(),
                        note: "Every table in every profile.".to_string(),
                        wildcard: true,
                        cells: cells(&ACTIONS, &[], &[]),
                    }],
                },
                ObjectGroup {
                    title: "billing".to_string(),
                    global: false,
                    rows: vec![ObjectRow {
                        object: "data:billing/invoice".to_string(),
                        label: "invoice".to_string(),
                        note: String::new(),
                        wildcard: false,
                        cells: cells(&ACTIONS, &["insert"], &["read"]),
                    }],
                },
            ],
            updated: false,
        }
    }

    #[test]
    fn the_matrix_separates_a_held_grant_from_an_inherited_one() {
        let html = render_page(&page());
        assert!(!html.contains("Template error"), "{html}");
        // A held grant is a revoke button; an inherited one is not editable
        // here, because it belongs to the parent role.
        assert!(html.contains(r#"value="data:billing/invoice|insert""#));
        assert!(html.contains("inherited"));
        assert!(html.contains("/permissions/grants/apply"));
    }

    #[test]
    fn the_shortcuts_post_whole_lists_of_pairs() {
        let html = render_page(&page());
        // "Full access to everything" is the wildcard row's four actions.
        for action in ACTIONS {
            assert!(
                html.contains(&format!(r#"value="data:*|{action}""#)),
                "missing data:*|{action}"
            );
        }
    }

    #[test]
    fn a_site_without_roles_says_so_instead_of_rendering_an_empty_matrix() {
        let mut page = page();
        page.roles.clear();
        page.selected_role.clear();
        page.groups.clear();

        let html = render_page(&page);
        assert!(!html.contains("Template error"), "{html}");
        assert!(html.contains("/permissions/roles"));
    }
}

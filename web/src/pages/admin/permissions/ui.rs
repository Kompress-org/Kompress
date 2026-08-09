use askama::Template;

use crate::ui::{Alert, ErrorPage, Nav, render};

use super::state::PermissionPageState;

#[derive(Template)]
#[template(path = "pages/admin/permissions/permissions.html")]
struct PermissionPage<'a> {
    nav: Nav,
    page: &'a PermissionPageState,
}

pub(crate) fn render_page(page: &PermissionPageState) -> String {
    render(&PermissionPage {
        nav: page.nav.clone(),
        page,
    })
}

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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{
        auth::{GrantableObject, Permission, Role, UserSummary},
        pages::admin::permissions::state::PermissionPageState,
    };

    #[test]
    fn permission_page_distinguishes_direct_and_inherited_grants() {
        let page = PermissionPageState {
            nav: Nav {
                authenticated: true,
                role: "admin".to_string(),
                can_admin: true,
                can_import: false,
                can_export: false,
                active: "admin",
            },
            roles: vec![Role {
                name: "sales".to_string(),
                kind: "data".to_string(),
                built_in: false,
                parent: "guest".to_string(),
            }],
            users: vec![UserSummary {
                id: "1".to_string(),
                username: "alice".to_string(),
                email: String::new(),
                role: "sales".to_string(),
            }],
            selected_role: "sales".to_string(),
            direct_permissions: vec![Permission {
                object: "data:billing/invoice".to_string(),
                action: "insert".to_string(),
            }],
            effective_permissions: vec![
                Permission {
                    object: "data:billing/invoice".to_string(),
                    action: "insert".to_string(),
                },
                Permission {
                    object: "data:billing/invoice".to_string(),
                    action: "read".to_string(),
                },
            ],
            grantable_objects: vec![GrantableObject {
                object: "data:billing/invoice".to_string(),
                profile: "billing".to_string(),
                table: "invoice".to_string(),
                kind: "table".to_string(),
                allowed_actions: vec!["read".to_string(), "insert".to_string()],
            }],
            can_manage_roles: true,
            can_manage_users: true,
            updated: false,
        };

        let html = render_page(&page);
        assert!(!html.contains("Template error"), "{html}");
        assert!(html.contains("read · inherited"));
        assert!(html.contains("insert ✓"));
        assert!(html.contains("/admin/permissions/revoke"));
    }
}

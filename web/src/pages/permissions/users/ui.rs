use askama::Template;

use crate::ui::{Nav, render};

use super::state::UsersPage;

/// GET /permissions/users
#[derive(Template)]
#[template(path = "pages/permissions/users/users.html")]
struct UsersTemplate<'a> {
    nav: Nav,
    page: &'a UsersPage,
}

pub(crate) fn render_page(page: &UsersPage) -> String {
    render(&UsersTemplate {
        nav: page.nav.clone(),
        page,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::pages::permissions::{
        common::state::Tabs,
        users::state::{UserRow, UsersPage},
    };

    #[test]
    fn a_user_the_caller_does_not_outrank_gets_no_controls() {
        let page = UsersPage {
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
                active: "users",
                can_manage_roles: true,
                can_manage_users: true,
            },
            users: vec![
                UserRow {
                    username: "alice".to_string(),
                    email: "alice@example.com".to_string(),
                    role: "sales".to_string(),
                    editable: true,
                },
                UserRow {
                    username: "root".to_string(),
                    email: String::new(),
                    role: "superadmin".to_string(),
                    editable: false,
                },
            ],
            roles: vec!["sales".to_string(), "guest".to_string()],
            updated: false,
        };

        let html = render_page(&page);
        assert!(!html.contains("Template error"), "{html}");
        assert_eq!(html.matches("/permissions/users/role").count(), 1);
        assert_eq!(html.matches("/permissions/users/password").count(), 1);
        assert!(html.contains("outranks you"));
    }
}

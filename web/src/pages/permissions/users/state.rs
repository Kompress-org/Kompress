use crate::{pages::permissions::common::state::Tabs, ui::Nav};

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct Selection {
    #[serde(default)]
    pub updated: bool,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct AssignRoleForm {
    pub username: String,
    pub role: String,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct ResetPasswordForm {
    pub username: String,
    pub new_password: String,
    pub new_password_confirmation: String,
}

pub(crate) struct UsersPage {
    pub nav: Nav,
    pub tabs: Tabs,
    pub users: Vec<UserRow>,
    /// Roles the caller may hand out.
    pub roles: Vec<String>,
    pub updated: bool,
}

pub(crate) struct UserRow {
    pub username: String,
    pub email: String,
    pub role: String,
    /// Whether the caller outranks this user, which is what the server checks
    /// before either changing their role or resetting their password.
    pub editable: bool,
}

impl UsersPage {
    pub(crate) fn editable_users(&self) -> usize {
        self.users.iter().filter(|user| user.editable).count()
    }
}

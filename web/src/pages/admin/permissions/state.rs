use crate::auth::{GrantableObject, Permission, Role, UserSummary};

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct Selection {
    #[serde(default)]
    pub role: String,
    #[serde(default)]
    pub updated: bool,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct AddRoleForm {
    pub name: String,
    #[serde(default)]
    pub parent: String,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct RoleForm {
    pub role: String,
}

#[derive(Clone, Debug, Default, serde::Deserialize)]
pub(crate) struct PermissionForm {
    pub role: String,
    pub object: String,
    pub action: String,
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

pub(crate) struct PermissionPageState {
    pub nav: crate::ui::Nav,
    pub roles: Vec<Role>,
    pub users: Vec<UserSummary>,
    pub selected_role: String,
    pub direct_permissions: Vec<Permission>,
    pub effective_permissions: Vec<Permission>,
    pub grantable_objects: Vec<GrantableObject>,
    pub can_manage_roles: bool,
    pub can_manage_users: bool,
    pub updated: bool,
}

impl PermissionPageState {
    pub(crate) fn editable_roles(&self) -> Vec<&Role> {
        self.roles.iter().filter(|role| role.kind == "data").collect()
    }

    pub(crate) fn assignable_roles(&self) -> Vec<&Role> {
        self.roles
            .iter()
            .filter(|role| {
                role.kind == "data" || (self.nav.role == "superadmin" && role.name == "admin")
            })
            .collect()
    }

    pub(crate) fn selected(&self, role: &str) -> bool {
        self.selected_role == role
    }

    pub(crate) fn direct(&self, object: &str, action: &str) -> bool {
        crate::authz::is_direct_permission(&self.direct_permissions, object, action)
    }

    pub(crate) fn effective(&self, object: &str, action: &str) -> bool {
        crate::authz::permissions_permit(&self.effective_permissions, object, action)
    }

    pub(crate) fn selected_role_is_removable(&self) -> bool {
        self.roles
            .iter()
            .find(|role| role.name == self.selected_role)
            .is_some_and(|role| !role.built_in && role.kind == "data")
    }

    pub(crate) fn can_reset_password(&self, user: &UserSummary) -> bool {
        match self.nav.role.as_str() {
            "superadmin" => user.role != "superadmin",
            "admin" => !matches!(user.role.as_str(), "superadmin" | "admin"),
            _ => false,
        }
    }
}

pub(crate) enum LoadError {
    Unauthenticated,
    Forbidden,
    InvalidSelection(String),
    Backend(String),
}

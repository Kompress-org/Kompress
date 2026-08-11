//! The loads all three permission sections share: who the caller is, which
//! roles exist, and who holds them.

use axum::http::HeaderMap;
use tonic::transport::Channel;

use crate::{
    auth::{
        AuthorizationSnapshot, GetAuthorizationRequest, ListRolesRequest, ListUsersRequest, Role,
        UserSummary, auth_service_client::AuthServiceClient,
    },
    services::authenticated_request,
};

use super::state::LoadError;

/// What the signed-in role may do in this section of the site.
pub(crate) struct Access {
    pub authorization: AuthorizationSnapshot,
    pub can_manage_roles: bool,
    pub can_manage_users: bool,
}

/// Loads the caller's authorization and refuses anyone who manages neither
/// roles nor users, which is the gate on all three sections.
pub(crate) async fn access(
    auth: &mut AuthServiceClient<Channel>,
    headers: &HeaderMap,
) -> Result<Access, LoadError> {
    let authorization = auth
        .get_authorization(
            authenticated_request(headers, GetAuthorizationRequest {})
                .map_err(|_| LoadError::Unauthenticated)?,
        )
        .await
        .map_err(status_error)?
        .into_inner();

    let can_manage_roles = crate::authz::can_manage(&authorization, crate::authz::STRUCT_ROLE);
    let can_manage_users = crate::authz::can_manage(&authorization, crate::authz::STRUCT_USER);
    if !can_manage_roles && !can_manage_users {
        return Err(LoadError::Forbidden);
    }

    Ok(Access {
        authorization,
        can_manage_roles,
        can_manage_users,
    })
}

/// The navbar every permissions page carries. `"permissions"` is a nav entry of
/// its own, so the section is reachable without going through the admin panel.
pub(crate) fn nav(headers: &HeaderMap, access: &Access) -> crate::ui::Nav {
    crate::ui::Nav::new(headers, "permissions").with_authorization(&access.authorization)
}

pub(crate) async fn roles(
    auth: &mut AuthServiceClient<Channel>,
    headers: &HeaderMap,
) -> Result<Vec<Role>, LoadError> {
    Ok(auth
        .list_roles(
            authenticated_request(headers, ListRolesRequest {})
                .map_err(|_| LoadError::Unauthenticated)?,
        )
        .await
        .map_err(status_error)?
        .into_inner()
        .roles)
}

pub(crate) async fn users(
    auth: &mut AuthServiceClient<Channel>,
    headers: &HeaderMap,
) -> Result<Vec<UserSummary>, LoadError> {
    Ok(auth
        .list_users(
            authenticated_request(headers, ListUsersRequest {})
                .map_err(|_| LoadError::Unauthenticated)?,
        )
        .await
        .map_err(status_error)?
        .into_inner()
        .users)
}

/// The roles whose permissions and assignments the caller may edit: everything
/// they outrank. For an admin that is every data role; for a superadmin it also
/// includes `admin`, which is how read access reaches a structural role. The
/// server enforces the same ranking, so this only keeps roles the caller cannot
/// use out of the pickers.
pub(crate) fn manageable(roles: &[Role], actor_role: &str) -> Vec<Role> {
    roles
        .iter()
        .filter(|role| crate::authz::outranks(actor_role, &role.name))
        .cloned()
        .collect()
}

pub(crate) fn status_error(error: tonic::Status) -> LoadError {
    match error.code() {
        tonic::Code::Unauthenticated => LoadError::Unauthenticated,
        tonic::Code::PermissionDenied => LoadError::Forbidden,
        _ => LoadError::Backend(error.message().to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn role(name: &str, kind: &str) -> Role {
        Role {
            name: name.to_string(),
            kind: kind.to_string(),
            built_in: false,
            parent: String::new(),
        }
    }

    #[test]
    fn only_a_superadmin_sees_admin_among_the_editable_roles() {
        let roles = [
            role("superadmin", "structural"),
            role("admin", "structural"),
            role("sales", "data"),
        ];

        let names = |actor| {
            manageable(&roles, actor)
                .into_iter()
                .map(|role| role.name)
                .collect::<Vec<_>>()
        };
        assert_eq!(names("superadmin"), vec!["admin", "sales"]);
        assert_eq!(names("admin"), vec!["sales"]);
    }
}

use axum::http::HeaderMap;

use crate::{
    AppState,
    auth::{
        GetAuthorizationRequest, ListGrantableObjectsRequest, ListRolePermissionsRequest,
        ListRolesRequest, ListUsersRequest,
    },
    services::authenticated_request,
};

use super::state::{LoadError, PermissionPageState, Selection};

pub(crate) async fn load_page(
    state: AppState,
    headers: &HeaderMap,
    selection: Selection,
) -> Result<PermissionPageState, LoadError> {
    let updated = selection.updated;
    let mut auth = state.auth;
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

    let roles = if can_manage_roles || can_manage_users {
        auth.list_roles(
            authenticated_request(headers, ListRolesRequest {})
                .map_err(|_| LoadError::Unauthenticated)?,
        )
        .await
        .map_err(status_error)?
        .into_inner()
        .roles
    } else {
        Vec::new()
    };
    let users = if can_manage_users {
        auth.list_users(
            authenticated_request(headers, ListUsersRequest {})
                .map_err(|_| LoadError::Unauthenticated)?,
        )
        .await
        .map_err(status_error)?
        .into_inner()
        .users
    } else {
        Vec::new()
    };

    let editable_roles = roles
        .iter()
        .filter(|role| role.kind == "data")
        .map(|role| role.name.as_str())
        .collect::<Vec<_>>();
    let selected_role = if selection.role.is_empty() {
        editable_roles.first().copied().unwrap_or_default().to_string()
    } else if editable_roles.contains(&selection.role.as_str()) {
        selection.role
    } else {
        return Err(LoadError::InvalidSelection(format!(
            "Role '{}' is not an editable data role.",
            selection.role
        )));
    };

    let (direct_permissions, effective_permissions, grantable_objects) =
        if can_manage_roles && !selected_role.is_empty() {
            let permissions = auth
                .list_role_permissions(
                    authenticated_request(
                        headers,
                        ListRolePermissionsRequest {
                            role: selected_role.clone(),
                        },
                    )
                    .map_err(|_| LoadError::Unauthenticated)?,
                )
                .await
                .map_err(status_error)?
                .into_inner();
            let objects = auth
                .list_grantable_objects(
                    authenticated_request(
                        headers,
                        ListGrantableObjectsRequest {
                            target_role: selected_role.clone(),
                        },
                    )
                    .map_err(|_| LoadError::Unauthenticated)?,
                )
                .await
                .map_err(status_error)?
                .into_inner()
                .objects;
            (
                permissions.permissions,
                permissions.effective_permissions,
                objects,
            )
        } else {
            (Vec::new(), Vec::new(), Vec::new())
        };

    Ok(PermissionPageState {
        nav: crate::ui::Nav::new(headers, "admin").with_authorization(&authorization),
        roles,
        users,
        selected_role,
        direct_permissions,
        effective_permissions,
        grantable_objects,
        can_manage_roles,
        can_manage_users,
        updated,
    })
}

fn status_error(error: tonic::Status) -> LoadError {
    match error.code() {
        tonic::Code::Unauthenticated => LoadError::Unauthenticated,
        tonic::Code::PermissionDenied => LoadError::Forbidden,
        _ => LoadError::Backend(error.message().to_string()),
    }
}

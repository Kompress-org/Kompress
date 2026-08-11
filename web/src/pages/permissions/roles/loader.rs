use axum::http::HeaderMap;

use crate::{
    AppState,
    pages::permissions::common::{
        loader,
        state::{LoadError, Tabs},
    },
};

use super::state::{RoleRow, RolesPage, Selection};

pub(crate) async fn load_page(
    state: AppState,
    headers: &HeaderMap,
    selection: Selection,
) -> Result<RolesPage, LoadError> {
    let mut auth = state.auth;
    let access = loader::access(&mut auth, headers).await?;
    if !access.can_manage_roles {
        return Err(LoadError::Forbidden);
    }

    let roles = loader::roles(&mut auth, headers).await?;
    // The user list is only there to say how many people hold each role, so a
    // caller who does not manage users simply does not get that column.
    let users = if access.can_manage_users {
        Some(loader::users(&mut auth, headers).await?)
    } else {
        None
    };

    let editable = loader::manageable(&roles, &access.authorization.role);
    let rows = roles
        .iter()
        .map(|role| RoleRow {
            name: role.name.clone(),
            kind: role.kind.clone(),
            parent: role.parent.clone(),
            built_in: role.built_in,
            users: users.as_ref().map(|users| {
                users
                    .iter()
                    .filter(|user| user.role == role.name)
                    .count()
            }),
            editable: editable.iter().any(|candidate| candidate.name == role.name),
        })
        .collect();

    Ok(RolesPage {
        nav: loader::nav(headers, &access),
        tabs: Tabs::new("roles", &access),
        roles: rows,
        parents: editable
            .iter()
            .filter(|role| role.kind == "data")
            .map(|role| role.name.clone())
            .collect(),
        updated: selection.updated,
    })
}

use axum::http::HeaderMap;

use crate::{
    AppState,
    pages::permissions::common::{
        loader,
        state::{LoadError, Tabs},
    },
};

use super::state::{Selection, UserRow, UsersPage};

pub(crate) async fn load_page(
    state: AppState,
    headers: &HeaderMap,
    selection: Selection,
) -> Result<UsersPage, LoadError> {
    let mut auth = state.auth;
    let access = loader::access(&mut auth, headers).await?;
    if !access.can_manage_users {
        return Err(LoadError::Forbidden);
    }

    let actor = access.authorization.role.clone();
    let roles = loader::roles(&mut auth, headers).await?;
    let users = loader::users(&mut auth, headers).await?;

    Ok(UsersPage {
        nav: loader::nav(headers, &access),
        tabs: Tabs::new("users", &access),
        users: users
            .into_iter()
            .map(|user| UserRow {
                editable: crate::authz::outranks(&actor, &user.role),
                username: user.username,
                email: user.email,
                role: user.role,
            })
            .collect(),
        roles: loader::manageable(&roles, &actor)
            .into_iter()
            .map(|role| role.name)
            .collect(),
        updated: selection.updated,
    })
}

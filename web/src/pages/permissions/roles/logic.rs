use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::{Html, IntoResponse, Response},
};
use axum_extra::extract::Form;

use crate::{
    AppState,
    auth::{AddRoleRequest, GrantPermissionRequest, RemoveRoleRequest},
    {i18n::Locale, tr},
    pages::permissions::common::logic::{load_error, mutate},
    services::authenticated_request,
};

use super::{
    loader,
    state::{CreateRoleForm, RemoveRoleForm, Selection, starter_grants},
    ui,
};

pub(crate) async fn page(
    State(state): State<AppState>,
    headers: HeaderMap,
    Query(selection): Query<Selection>,
) -> Response {
    match loader::load_page(state, &headers, selection).await {
        Ok(page) => Html(ui::render_page(&page)).into_response(),
        Err(error) => load_error(&headers, error),
    }
}

/// Creates a role and, if a starter access level was chosen, hands it the
/// grants that go with it. The grants are separate calls, so a role whose
/// starter access fails halfway still exists — the failure names what is
/// missing and the access tab shows exactly what landed.
pub(crate) async fn create(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<CreateRoleForm>,
) -> Response {
    let role = form.name.trim().to_string();
    let destination = format!("/permissions/grants?role={role}&updated=true");
    let request_headers = headers.clone();
    let locale = Locale::from_headers(&headers);
    mutate(&headers, &destination, async move {
        let grants = starter_grants(locale, form.access.trim())?;
        let mut auth = state.auth;
        auth.add_role(
            authenticated_request(
                &request_headers,
                AddRoleRequest {
                    name: role.clone(),
                    parent: form.parent.trim().to_string(),
                },
            )
            .map_err(|_| tr!(locale, "perm-err-missing-session"))?,
        )
        .await
        .map_err(|error| error.message().to_string())?;

        for (object, action) in grants {
            auth.grant_permission(
                authenticated_request(
                    &request_headers,
                    GrantPermissionRequest {
                        role: role.clone(),
                        object: object.to_string(),
                        action: action.to_string(),
                    },
                )
                .map_err(|_| tr!(locale, "perm-err-missing-session"))?,
            )
            .await
            .map_err(|error| {
                tr!(
                    locale,
                    "perm-role-created-grant-failed",
                    "role" => role.clone(),
                    "action" => action.to_string(),
                    "object" => object.to_string(),
                    "error" => error.message().to_string(),
                )
            })?;
        }
        Ok(())
    })
    .await
}

pub(crate) async fn remove(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<RemoveRoleForm>,
) -> Response {
    let request_headers = headers.clone();
    let locale = Locale::from_headers(&headers);
    mutate(&headers, "/permissions/roles?updated=true", async move {
        let mut auth = state.auth;
        auth.remove_role(
            authenticated_request(&request_headers, RemoveRoleRequest { name: form.role })
                .map_err(|_| tr!(locale, "perm-err-missing-session"))?,
        )
        .await
        .map_err(|error| error.message().to_string())?;
        Ok(())
    })
    .await
}

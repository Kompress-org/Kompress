use axum::{
    extract::{Query, State},
    http::HeaderMap,
    response::{Html, IntoResponse, Response},
};
use axum_extra::extract::Form;

use crate::{
    AppState,
    auth::{GrantPermissionRequest, RevokePermissionRequest},
    pages::permissions::common::{
        logic::{load_error, mutate},
        state::{parse_pairs, return_path},
    },
    services::authenticated_request,
    {i18n::Locale, tr},
};

use super::{
    loader,
    state::{ApplyForm, Selection},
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

/// Applies one form's worth of grants or revokes.
///
/// The pairs arrive already resolved by the page — a shortcut is a longer list,
/// not a different rule — so each one is sent as its own call and the first
/// refusal stops the run and is reported. Revoking is the exception: a pair the
/// role does not hold directly is not a failure, because "remove all of this"
/// is posted from a list that includes what a shortcut would have granted.
pub(crate) async fn apply(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ApplyForm>,
) -> Response {
    let role = form.role.trim().to_string();
    let destination = return_path(
        &form.return_to,
        format!("/permissions/grants?role={role}&updated=true"),
    );
    let request_headers = headers.clone();
    let locale = Locale::from_headers(&headers);
    mutate(&headers, &destination, async move {
        let pairs = parse_pairs(locale, &form.pair)?;
        let granting = match form.mode.as_str() {
            "grant" => true,
            "revoke" => false,
            other => {
                return Err(tr!(
                    locale,
                    "perm-err-neither-grant-nor-revoke",
                    "value" => other.to_string(),
                ));
            }
        };

        let mut auth = state.auth;
        for (object, action) in pairs {
            if granting {
                auth.grant_permission(
                    authenticated_request(
                        &request_headers,
                        GrantPermissionRequest {
                            role: role.clone(),
                            object: object.clone(),
                            action: action.clone(),
                        },
                    )
                    .map_err(|_| tr!(locale, "perm-err-missing-session"))?,
                )
                .await
                .map_err(|error| {
                    tr!(
                        locale,
                        "perm-err-grant-failed",
                        "action" => action.clone(),
                        "object" => object.clone(),
                        "error" => error.message().to_string(),
                    )
                })?;
            } else if let Err(error) = auth
                .revoke_permission(
                    authenticated_request(
                        &request_headers,
                        RevokePermissionRequest {
                            role: role.clone(),
                            object: object.clone(),
                            action: action.clone(),
                        },
                    )
                    .map_err(|_| tr!(locale, "perm-err-missing-session"))?,
                )
                .await
                && error.code() != tonic::Code::NotFound
            {
                return Err(tr!(
                    locale,
                    "perm-err-revoke-failed",
                    "action" => action,
                    "object" => object,
                    "error" => error.message().to_string(),
                ));
            }
        }
        Ok(())
    })
    .await
}

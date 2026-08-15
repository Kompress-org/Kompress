use axum::http::HeaderMap;

use crate::{
    AppState,
    auth::GetAuthorizationRequest,
    definitions::common::Empty,
    services::authenticated_request,
};

use super::state::{AddLogicPageState, CreateLogicForm, TableOption};

pub(crate) async fn load_page(
    state: AppState,
    headers: &HeaderMap,
    form: CreateLogicForm,
    error: Option<String>,
) -> Result<AddLogicPageState, LoadError> {
    let request = authenticated_request(headers, GetAuthorizationRequest {})
        .map_err(|_| LoadError::Unauthenticated)?;
    let mut auth = state.auth;
    let authorization = auth
        .get_authorization(request)
        .await
        .map_err(|error| match error.code() {
            tonic::Code::Unauthenticated => LoadError::Unauthenticated,
            _ => LoadError::Backend(error.message().to_string()),
        })?
        .into_inner();
    if !crate::authz::can_manage(&authorization, crate::authz::STRUCT_SCRIPT) {
        return Err(LoadError::Forbidden);
    }

    let mut definitions = state.definitions;
    let tree = definitions
        .get_profile_tree(
            authenticated_request(headers, Empty {}).map_err(|_| LoadError::Unauthenticated)?,
        )
        .await
        .map_err(|error| LoadError::Backend(error.message().to_string()))?
        .into_inner();
    let tables = tree
        .profiles
        .into_iter()
        .flat_map(|profile| {
            profile.tables.into_iter().map(move |table| TableOption {
                id: table.id,
                profile_name: profile.name.clone(),
                table_name: table.name,
            })
        })
        .collect();
    Ok(AddLogicPageState {
        nav: crate::ui::Nav::from_authorization(headers, "admin", &authorization),
        tables,
        form,
        error,
    })
}

pub(crate) enum LoadError {
    Unauthenticated,
    Forbidden,
    Backend(String),
}

impl LoadError {
    /// Hands the page load's failure to the one place that decides statuses.
    /// `permission_key` names the message shown when the load was refused.
    pub(crate) fn into_form_error(
        self,
        locale: crate::i18n::Locale,
        permission_key: &str,
    ) -> crate::ui::FormError {
        match self {
            Self::Unauthenticated => crate::ui::FormError::Unauthenticated,
            Self::Forbidden => crate::ui::FormError::Forbidden(locale.lookup(permission_key)),
            Self::Backend(message) => crate::ui::FormError::Unavailable(message),
        }
    }
}

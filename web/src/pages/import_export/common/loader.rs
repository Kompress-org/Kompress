use axum::http::HeaderMap;

use crate::{
    AppState,
    auth::GetAuthorizationRequest,
    definitions::common::Empty,
    services::authenticated_request,
};

pub(crate) struct Catalog {
    pub profiles: Vec<Profile>,
    pub authorization: crate::auth::AuthorizationSnapshot,
}

pub(crate) struct Profile {
    pub name: String,
    pub tables: Vec<String>,
}

pub(crate) async fn load_catalog(
    state: AppState,
    headers: &HeaderMap,
    required_action: &str,
) -> Result<Catalog, LoadError> {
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
    let has_required_permission = authorization.permissions.iter().any(|permission| {
        permission.action == required_action && permission.object.starts_with("data:")
    });
    if !has_required_permission {
        return Err(LoadError::Forbidden);
    }
    let mut definitions = state.definitions;
    let tree = definitions
        .get_profile_tree(authenticated_request(headers, Empty {}).map_err(|_| LoadError::Unauthenticated)?)
        .await
        .map_err(|error| LoadError::Backend(error.message().to_string()))?
        .into_inner();
    let mut profiles = tree
            .profiles
            .into_iter()
            .filter_map(|profile| {
                let tables = profile
                    .tables
                    .into_iter()
                    .filter(|table| {
                        crate::authz::permits_table(
                            &authorization,
                            &profile.name,
                            &table.name,
                            required_action,
                        )
                    })
                    .map(|table| table.name)
                    .collect::<Vec<_>>();
                (!tables.is_empty()).then_some(Profile {
                    name: profile.name,
                    tables,
                })
            })
            .collect::<Vec<_>>();

    // An insert-only role is deliberately absent from GetProfileTree because
    // that listing is filtered by read permission. Exact table grants still
    // carry enough information to offer their target here. Wildcard-only
    // insert roles can type a target manually and the backend remains the
    // authoritative permission check.
    for permission in authorization
        .permissions
        .iter()
        .filter(|permission| permission.action == required_action)
    {
        let Some(target) = permission.object.strip_prefix("data:") else {
            continue;
        };
        let Some((profile_name, table_name)) = target.split_once('/') else {
            continue;
        };
        if profile_name == "*" || table_name == "*" {
            continue;
        }
        if let Some(profile) = profiles
            .iter_mut()
            .find(|profile| profile.name == profile_name)
        {
            if !profile.tables.iter().any(|table| table == table_name) {
                profile.tables.push(table_name.to_string());
            }
        } else {
            profiles.push(Profile {
                name: profile_name.to_string(),
                tables: vec![table_name.to_string()],
            });
        }
    }
    Ok(Catalog {
        profiles,
        authorization,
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

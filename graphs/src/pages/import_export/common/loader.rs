use axum::http::HeaderMap;

use crate::{
    AppState,
    auth::GetAuthorizationRequest,
    definitions::common::Empty,
    services::authenticated_request,
};

pub(crate) struct Catalog {
    pub profiles: Vec<Profile>,
}

pub(crate) struct Profile {
    pub name: String,
    pub tables: Vec<String>,
}

pub(crate) async fn load_catalog(
    state: AppState,
    headers: &HeaderMap,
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
    if authorization.role != "admin" {
        return Err(LoadError::Forbidden);
    }
    let mut definitions = state.definitions;
    let tree = definitions
        .get_profile_tree(authenticated_request(headers, Empty {}).map_err(|_| LoadError::Unauthenticated)?)
        .await
        .map_err(|error| LoadError::Backend(error.message().to_string()))?
        .into_inner();
    Ok(Catalog {
        profiles: tree
            .profiles
            .into_iter()
            .map(|profile| Profile {
                name: profile.name,
                tables: profile.tables.into_iter().map(|table| table.name).collect(),
            })
            .collect(),
    })
}

pub(crate) enum LoadError {
    Unauthenticated,
    Forbidden,
    Backend(String),
}

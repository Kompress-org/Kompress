use axum::http::HeaderMap;

use crate::{
    AppState,
    auth::GetAuthorizationRequest,
    definitions::{common::Empty, table_definition::GetTableCatalogRequest},
    i18n::Locale,
    pages::table_scope,
    services::authenticated_request,
};

pub(crate) struct Catalog {
    pub profiles: Vec<Profile>,
    pub authorization: crate::auth::AuthorizationSnapshot,
}

/// One entry of the scope selector: the global scope, or a profile.
pub(crate) struct Profile {
    /// What the form posts, and what the backend resolves the table in — the
    /// schema name, which for the shared tables is the profile the server
    /// reports as holding them.
    pub name: String,
    /// What the selector shows. The global scope is not a schema a user names,
    /// so it is labelled in their language instead.
    pub label: String,
    pub tables: Vec<String>,
}

/// The tables one transfer page may offer.
///
/// `transfer_action` is the page's own grant — `export` or `import`.
///
/// `row_action` is a second grant to require, for a page whose work the backend
/// authorizes as ordinary row calls: an export downloads by reading rows, so it
/// passes `read` and a table offered on the strength of `export` alone would be
/// refused halfway through the download. An import passes `None` — the bulk
/// endpoint authorizes `import` itself and never asks for `insert`, so
/// requiring one here would hide tables the server would happily accept.
pub(crate) async fn load_catalog(
    state: AppState,
    headers: &HeaderMap,
    transfer_action: &str,
    row_action: Option<&str>,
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
    // Hiding the link is not the check: the route is refused here too, so a
    // typed URL gets the same answer as a missing button.
    if !crate::authz::can_transfer_anything(&authorization, transfer_action) {
        return Err(LoadError::Forbidden);
    }
    let permits = |profile: &str, table: &str| {
        crate::authz::permits_table(&authorization, profile, table, transfer_action)
            && row_action.is_none_or(|action| {
                crate::authz::permits_table(&authorization, profile, table, action)
            })
    };
    let mut definitions = state.definitions;
    let tree = definitions
        .get_profile_tree(authenticated_request(headers, Empty {}).map_err(|_| LoadError::Unauthenticated)?)
        .await
        .map_err(|error| LoadError::Backend(error.message().to_string()))?
        .into_inner();

    // A global table is shared by every profile, so the tree repeats it under
    // each one. Listing it there would offer the same table once per profile
    // and make "the tables of this profile" mean two different things; it is
    // offered under the shared profile instead — named by the tree, since only
    // the server knows it — whose tables, like on every other page, are read
    // from the catalog rather than derived from the tree. See
    // `crate::pages::table_scope`.
    let shared_profile = tree.shared_profile_name.clone();
    let global = table_scope::global_tables(
        &definitions
            .get_table_catalog(
                authenticated_request(headers, GetTableCatalogRequest {
                    profile_name: shared_profile.clone(),
                })
                    .map_err(|_| LoadError::Unauthenticated)?,
            )
            .await
            .map_err(|error| LoadError::Backend(error.message().to_string()))?
            .into_inner()
            .tables,
    )
    .into_iter()
    .map(|table| table.name)
    .filter(|table| permits(&shared_profile, table))
    .collect::<Vec<_>>();

    let locale = Locale::from_headers(headers);
    let mut profiles = Vec::new();
    if !global.is_empty() {
        profiles.push(Profile {
            label: scope_label(locale, &shared_profile, &shared_profile),
            name: shared_profile.clone(),
            tables: global,
        });
    }
    profiles.extend(tree.profiles.into_iter().filter_map(|profile| {
        let tables = profile
            .tables
            .into_iter()
            .filter(|table| !table.global)
            .filter(|table| permits(&profile.name, &table.name))
            .map(|table| table.name)
            .collect::<Vec<_>>();
        (!tables.is_empty()).then_some(Profile {
            label: profile.name.clone(),
            name: profile.name,
            tables,
        })
    }));

    // A role that may import but not read is deliberately absent from
    // GetProfileTree, because that listing is filtered by read permission.
    // Exact table grants still carry enough information to offer their target
    // here. A wildcard-only grant has no table name to offer, so its scope
    // stays empty and the backend remains the authoritative permission check.
    for permission in authorization
        .permissions
        .iter()
        .filter(|permission| permission.action == transfer_action)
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
        if !permits(profile_name, table_name) {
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
                label: scope_label(locale, profile_name, &shared_profile),
                tables: vec![table_name.to_string()],
            });
        }
    }
    Ok(Catalog {
        profiles,
        authorization,
    })
}

/// A profile shows its schema name; the shared profile is not one a user
/// named, so it is labelled in their language.
fn scope_label(locale: Locale, name: &str, shared_profile: &str) -> String {
    if name == shared_profile {
        crate::tr!(locale, "admin-global-label")
    } else {
        name.to_string()
    }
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

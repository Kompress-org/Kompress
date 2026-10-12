use axum::http::HeaderMap;

use crate::{
    AppState,
    auth::GetAuthorizationRequest,
    definitions::{
        common::Empty, table_definition::GetTableCatalogRequest,
        table_structure::GetTableStructureRequest,
    },
    pages::table_scope,
    services::{AuthenticationError, authenticated_request},
};

use super::state::{AdminPageState, AdminSelection, ColumnView, LoadError, ProfileView, TableView};

pub(crate) async fn load_admin_page(
    state: AppState,
    headers: &HeaderMap,
    selection: AdminSelection,
) -> Result<AdminPageState, LoadError> {
    let authorization_request =
        authenticated_request(headers, GetAuthorizationRequest {}).map_err(authentication_error)?;
    let mut auth = state.auth;
    let authorization = auth
        .get_authorization(authorization_request)
        .await
        .map_err(|error| match error.code() {
            tonic::Code::Unauthenticated => LoadError::Unauthenticated,
            tonic::Code::PermissionDenied => LoadError::Forbidden,
            _ => LoadError::Backend(error.message().to_string()),
        })?
        .into_inner();

    if !crate::authz::can_manage(&authorization, crate::authz::STRUCT_TABLE) {
        return Err(LoadError::Forbidden);
    }

    let mut definitions = state.definitions;
    let profile_tree = definitions
        .get_profile_tree(authenticated_request(headers, Empty {}).map_err(authentication_error)?)
        .await
        .map_err(|error| LoadError::Backend(error.message().to_string()))?
        .into_inner();

    // Global tables belong to every profile, so the tree repeats them under
    // each one. They are browsed under the shared profile instead, whose name
    // only the server knows, and a profile shows only the tables it owns. The
    // catalog is where every page reads the global scope from — see
    // `crate::pages::table_scope`.
    let shared_profile = profile_tree.shared_profile_name.clone();
    let global_tables = table_scope::global_tables(
        &definitions
            .get_table_catalog(
                authenticated_request(headers, GetTableCatalogRequest { profile_name: None })
                    .map_err(authentication_error)?,
            )
            .await
            .map_err(|error| LoadError::Backend(error.message().to_string()))?
            .into_inner()
            .tables,
    );

    let mut profiles = vec![ProfileView {
        label: crate::tr!(
            crate::i18n::Locale::from_headers(headers),
            "admin-global-label"
        ),
        scope: shared_profile.clone(),
        table_count: global_tables.len(),
        global: true,
    }];
    profiles.extend(profile_tree.profiles.iter().map(|profile| ProfileView {
        label: profile.name.clone(),
        scope: profile.name.clone(),
        table_count: profile.tables.iter().filter(|table| !table.global).count(),
        global: false,
    }));

    let selected_profile = (!selection.profile.is_empty()).then_some(selection.profile);
    let selected_tables = match selected_profile.as_deref() {
        Some(name) if name == shared_profile => Some(global_tables),
        Some(name) => {
            if !profile_tree
                .profiles
                .iter()
                .any(|profile| profile.name == name)
            {
                return Err(LoadError::InvalidSelection(crate::tr!(
                    crate::i18n::Locale::from_headers(headers),
                    "admin-err-unknown-profile",
                    "name" => name.to_string(),
                )));
            }
            Some(table_scope::profile_owned_tables(
                &profile_tree.profiles,
                name,
            ))
        }
        None => None,
    };

    let scope_is_chosen = selected_tables.is_some();
    let tables = selected_tables
        .map(|tables| {
            tables
                .into_iter()
                .map(|table| {
                    Ok(TableView {
                        name: table.name,
                        // One entry per link, named by the column carrying it, so a
                        // table pointing at one target twice reads as two links.
                        depends_on: table
                            .depends_on
                            .into_iter()
                            .map(|dependency| {
                                format!("{} ({})", dependency.table_name, dependency.column_name)
                            })
                            .collect(),
                        row_display_columns: table.row_display_columns,
                        table_kind: table_scope::table_kind(table.table_kind)
                            .map_err(LoadError::Backend)?,
                    })
                })
                .collect::<Result<Vec<_>, LoadError>>()
        })
        .transpose()?
        .unwrap_or_default();

    let selected_table = (!selection.table.is_empty()).then_some(selection.table);
    if let Some(table_name) = selected_table.as_deref()
        && (!scope_is_chosen || !tables.iter().any(|table| table.name == table_name))
    {
        return Err(LoadError::InvalidSelection(crate::tr!(
            crate::i18n::Locale::from_headers(headers),
            "admin-err-table-not-in-profile",
            "name" => table_name.to_string(),
        )));
    }

    let columns = match (selected_profile.as_deref(), selected_table.as_deref()) {
        (Some(profile_name), Some(table_name)) => {
            let request = GetTableStructureRequest {
                profile_name: profile_name.to_string(),
                table_names: vec![table_name.to_string()],
            };
            let mut structures = state.structures;
            let response = structures
                .get_table_structure(
                    authenticated_request(headers, request).map_err(authentication_error)?,
                )
                .await
                .map_err(|error| LoadError::Backend(error.message().to_string()))?
                .into_inner();
            response
                .table_structures
                .get(table_name)
                .ok_or_else(|| {
                    LoadError::Backend(crate::tr!(
                        crate::i18n::Locale::from_headers(headers),
                        "admin-err-backend-no-structure",
                        "name" => table_name.to_string(),
                    ))
                })?
                .columns
                .iter()
                .map(|column| ColumnView {
                    name: column.name.clone(),
                    data_type: column.data_type.clone(),
                    nullable: column.is_nullable,
                    primary_key: column.is_primary_key,
                    quantity_ledger: column.quantity_ledger,
                    system: crate::system_column::is_system_column(&column.name),
                })
                .collect()
        }
        _ => Vec::new(),
    };

    Ok(AdminPageState {
        nav: crate::ui::Nav::from_authorization(headers, "admin", &authorization),
        profiles,
        shared_profile,
        selected_profile,
        tables,
        selected_table,
        columns,
        can_manage_tables: crate::authz::can_manage(&authorization, crate::authz::STRUCT_TABLE),
        can_manage_scripts: crate::authz::can_manage(&authorization, crate::authz::STRUCT_SCRIPT),
        can_manage_validations: crate::authz::can_manage(
            &authorization,
            crate::authz::STRUCT_VALIDATION,
        ),
        can_import: crate::authz::can_transfer_anything(&authorization, crate::authz::IMPORT),
        can_export: crate::authz::can_transfer_anything(&authorization, crate::authz::EXPORT),
        can_exchange_rates: crate::authz::can_read_exchange_rates(&authorization),
    })
}

fn authentication_error(error: AuthenticationError) -> LoadError {
    match error {
        AuthenticationError::Missing | AuthenticationError::Invalid => LoadError::Unauthenticated,
    }
}

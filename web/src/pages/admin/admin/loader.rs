use axum::http::HeaderMap;

use crate::{
    AppState,
    auth::GetAuthorizationRequest,
    definitions::{common::Empty, table_structure::GetTableStructureRequest},
    services::{AuthenticationError, authenticated_request},
};

use super::state::{
    AdminPageState, AdminSelection, ColumnView, LoadError, ProfileView, TableView,
};

pub(crate) async fn load_admin_page(
    state: AppState,
    headers: &HeaderMap,
    selection: AdminSelection,
) -> Result<AdminPageState, LoadError> {
    let authorization_request = authenticated_request(headers, GetAuthorizationRequest {})
        .map_err(authentication_error)?;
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

    let profiles = profile_tree
        .profiles
        .iter()
        .map(|profile| ProfileView {
            name: profile.name.clone(),
            table_count: profile.tables.len(),
        })
        .collect::<Vec<_>>();

    let selected_profile = (!selection.profile.is_empty()).then_some(selection.profile);
    let profile = match selected_profile.as_deref() {
        Some(name) => Some(
            profile_tree
                .profiles
                .iter()
                .find(|profile| profile.name == name)
                .ok_or_else(|| LoadError::InvalidSelection(format!("Unknown profile '{name}'")))?,
        ),
        None => None,
    };

    let tables = profile
        .map(|profile| {
            profile
                .tables
                .iter()
                .map(|table| TableView {
                    name: table.name.clone(),
                    // One entry per link, named by the column carrying it, so a
                    // table pointing at one target twice reads as two links.
                    depends_on: table
                        .depends_on
                        .iter()
                        .map(|dependency| {
                            format!("{} ({})", dependency.table_name, dependency.column_name)
                        })
                        .collect(),
                    row_display_columns: table.row_display_columns.clone(),
                })
                .collect::<Vec<_>>()
        })
        .unwrap_or_default();

    let selected_table = (!selection.table.is_empty()).then_some(selection.table);
    if let Some(table_name) = selected_table.as_deref() {
        if profile.is_none() || !tables.iter().any(|table| table.name == table_name) {
            return Err(LoadError::InvalidSelection(format!(
                "Table '{table_name}' is not part of the selected profile"
            )));
        }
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
                    LoadError::Backend(format!(
                        "The backend did not return the structure for '{table_name}'"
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
                })
                .collect()
        }
        _ => Vec::new(),
    };

    Ok(AdminPageState {
        nav: crate::ui::Nav::new(headers, "admin").with_authorization(&authorization),
        profiles,
        selected_profile,
        tables,
        selected_table,
        columns,
        can_manage_tables: crate::authz::can_manage(&authorization, crate::authz::STRUCT_TABLE),
        can_manage_scripts: crate::authz::can_manage(&authorization, crate::authz::STRUCT_SCRIPT),
        can_manage_validations: crate::authz::can_manage(&authorization, crate::authz::STRUCT_VALIDATION),
        can_manage_permissions: crate::authz::can_manage(&authorization, crate::authz::STRUCT_ROLE)
            || crate::authz::can_manage(&authorization, crate::authz::STRUCT_USER),
        can_export: authorization.permissions.iter().any(|permission| {
            permission.action == "read" && permission.object.starts_with("data:")
        }),
    })
}

fn authentication_error(error: AuthenticationError) -> LoadError {
    match error {
        AuthenticationError::Missing | AuthenticationError::Invalid => LoadError::Unauthenticated,
    }
}

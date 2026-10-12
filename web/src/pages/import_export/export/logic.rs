use axum::{
    extract::State,
    http::{HeaderMap, HeaderValue, header},
    response::{Html, IntoResponse, Redirect, Response},
};
// The table checkboxes post `table_names` once per checked box, and
// `axum::Form` (serde_urlencoded) cannot decode repeated keys into a `Vec`.
use axum_extra::extract::Form;

use crate::{
    AppState,
    definitions::{
        table_structure::GetTableStructureRequest,
        tables_data::{GetTableDataByPositionRequest, GetTableDataCountRequest, RowNavigationMode},
    },
    services::{authenticated_request, reject_cross_site},
    {i18n::Locale, tr},
};

use super::{
    super::common::{
        csv::write_record,
        loader::LoadError,
        schema::{all_columns, exportable_columns},
    },
    loader::load_page,
    state::ExportForm,
    ui,
};

struct ExportTable {
    name: String,
    columns: Vec<String>,
    count: u64,
}

pub(crate) async fn export_page(State(state): State<AppState>, headers: HeaderMap) -> Response {
    match load_page(state, &headers).await {
        Ok(page) => Html(ui::render_page(&page)).into_response(),
        Err(error) => load_error(&headers, error),
    }
}

pub(crate) async fn export_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ExportForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let catalog = match load_page(state.clone(), &headers).await {
        Ok(page) => page.catalog,
        Err(error) => return load_error(&headers, error),
    };
    let (profile_name, table_names) = match form.targets(Locale::from_headers(&headers)) {
        Ok(targets) => targets,
        Err(message) => return reject(&headers, message),
    };
    // Everything the structure exposes, or only what an import could write
    // back. The first is a record of the table, the second a file that round
    // trips.
    let columns_of = if form.include_system_columns() {
        all_columns
    } else {
        exportable_columns
    };
    let Some(profile) = catalog
        .profiles
        .iter()
        .find(|profile| profile.name == profile_name)
    else {
        return reject(
            &headers,
            tr!(Locale::from_headers(&headers), "export-err-unknown-profile"),
        );
    };
    if table_names
        .iter()
        .any(|name| !profile.tables.contains(name))
    {
        return reject(
            &headers,
            tr!(
                Locale::from_headers(&headers),
                "export-err-tables-not-in-profile"
            ),
        );
    }

    let mut tables = Vec::new();
    for table_name in &table_names {
        let structure_request = GetTableStructureRequest {
            profile_name: profile_name.clone(),
            table_names: vec![table_name.clone()],
        };
        let mut structures = state.structures.clone();
        let structure = match structures
            .get_table_structure(match authenticated_request(&headers, structure_request) {
                Ok(request) => request,
                Err(_) => return Redirect::to("/login").into_response(),
            })
            .await
        {
            Ok(response) => response.into_inner().table_structures.remove(table_name),
            Err(error) => return grpc_error(&headers, &error),
        };
        let Some(structure) = structure else {
            return backend_error(
                &headers,
                &tr!(
                    Locale::from_headers(&headers),
                    "export-err-missing-structure"
                ),
            );
        };
        let count_request = GetTableDataCountRequest {
            profile_name: profile_name.clone(),
            table_name: table_name.clone(),
        };
        let mut data = state.tables_data.clone();
        let count = match data
            .get_table_data_count(match authenticated_request(&headers, count_request) {
                Ok(request) => request,
                Err(_) => return Redirect::to("/login").into_response(),
            })
            .await
        {
            Ok(response) => response.into_inner().count,
            Err(error) => return grpc_error(&headers, &error),
        };
        let Ok(count) = u64::try_from(count) else {
            return backend_error(
                &headers,
                &tr!(Locale::from_headers(&headers), "export-err-negative-count"),
            );
        };
        tables.push(ExportTable {
            name: table_name.clone(),
            columns: columns_of(&structure),
            count,
        });
    }

    let mut csv = String::new();
    if tables.len() > 1 {
        let table_headers = tables
            .iter()
            .flat_map(|table| std::iter::repeat_n(table.name.clone(), table.columns.len()))
            .collect::<Vec<_>>();
        write_record(&mut csv, &table_headers);
    }
    let headers_row = tables
        .iter()
        .flat_map(|table| table.columns.clone())
        .collect::<Vec<_>>();
    write_record(&mut csv, &headers_row);
    let max_count = tables.iter().map(|table| table.count).max().unwrap_or(0);
    if max_count > i32::MAX as u64 {
        return backend_error(
            &headers,
            &tr!(Locale::from_headers(&headers), "export-err-range"),
        );
    }
    for position in 1..=max_count {
        let mut row = Vec::new();
        for table in &tables {
            if position > table.count {
                row.extend(std::iter::repeat_n(String::new(), table.columns.len()));
                continue;
            }
            let request = GetTableDataByPositionRequest {
                profile_name: profile_name.clone(),
                table_name: table.name.clone(),
                position: position as i32,
                record_id: 0,
                navigation_mode: RowNavigationMode::Position as i32,
            };
            let mut data = state.tables_data.clone();
            let response = match data
                .get_table_data_by_position(match authenticated_request(&headers, request) {
                    Ok(request) => request,
                    Err(_) => return Redirect::to("/login").into_response(),
                })
                .await
            {
                Ok(response) => response.into_inner(),
                Err(error) => return grpc_error(&headers, &error),
            };
            row.extend(
                table
                    .columns
                    .iter()
                    .map(|column| response.data.get(column).cloned().unwrap_or_default()),
            );
        }
        write_record(&mut csv, &row);
    }

    let filename = format!("{}_{}.csv", profile_name, table_names.join("_"));
    let mut response = csv.into_response();
    response.headers_mut().insert(
        header::CONTENT_TYPE,
        HeaderValue::from_static("text/csv; charset=utf-8"),
    );
    if let Ok(value) = HeaderValue::try_from(format!("attachment; filename=\"{filename}\"")) {
        response
            .headers_mut()
            .insert(header::CONTENT_DISPOSITION, value);
    }
    response
}

fn load_error(headers: &HeaderMap, error: LoadError) -> Response {
    let locale = Locale::from_headers(headers);
    error
        .into_form_error(locale, "export-err-permission")
        .into_response(locale, ui::render_error)
}

/// An export the user has to change: a profile that is not theirs to read, a
/// table that is not in it.
fn reject(headers: &HeaderMap, message: String) -> Response {
    crate::ui::FormError::Rejected(message)
        .into_response(Locale::from_headers(headers), ui::render_error)
}

/// A gRPC failure, classified by its code rather than assumed to be a dead
/// backend.
fn grpc_error(headers: &HeaderMap, error: &tonic::Status) -> Response {
    crate::ui::FormError::from_status(error)
        .into_response(Locale::from_headers(headers), ui::render_error)
}

/// The backend answered, with something the export cannot use — a structure
/// it does not know, a row count that is negative or past `i32`.
fn backend_error(headers: &HeaderMap, message: &str) -> Response {
    crate::ui::FormError::Unavailable(message.to_string())
        .into_response(Locale::from_headers(headers), ui::render_error)
}

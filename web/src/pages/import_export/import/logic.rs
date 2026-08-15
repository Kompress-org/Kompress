use std::collections::{HashMap, HashSet};

use axum::{
    extract::State,
    http::HeaderMap,
    response::{Html, IntoResponse, Redirect, Response},
};
// The table checkboxes post `table_names` once per checked box, and
// `axum::Form` (serde_urlencoded) cannot decode repeated keys into a `Vec`.
use axum_extra::extract::Form;

use crate::{
    AppState,
    definitions::{
        table_structure::GetTableStructureRequest,
        tables_data::{PostTableDataBulkRequest, PostTableDataBulkRow},
    },
    {i18n::Locale, tr},
    services::{authenticated_request, reject_cross_site},
};

use super::{
    super::common::{
        csv::parse_csv,
        loader::LoadError,
        schema::{column_types, csv_value, exportable_columns, is_system_column},
    },
    loader::load_page,
    state::ImportForm,
    ui,
};

struct ImportTable {
    name: String,
    columns: HashSet<String>,
    types: HashMap<String, String>,
}

pub(crate) async fn import_page(State(state): State<AppState>, headers: HeaderMap) -> Response {
    render_loaded(&headers, load_page(state, &headers, ImportForm::default(), None).await)
}

pub(crate) async fn import_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ImportForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let submitted = form.clone();
    let page = match load_page(state.clone(), &headers, submitted.clone(), None).await {
        Ok(page) => page,
        Err(error) => return load_error(&headers, error),
    };
    let (profile_name, table_names) = match form.targets(Locale::from_headers(&headers)) {
        Ok(targets) => targets,
        Err(message) => return reject(&headers, message),
    };
    let Some(profile) = page.catalog.profiles.iter().find(|profile| profile.name == profile_name) else {
        return reject(
            &headers,
            tr!(Locale::from_headers(&headers), "import-err-unknown-profile"),
        );
    };
    if table_names.iter().any(|name| !profile.tables.contains(name)) {
        return reject(
            &headers,
            tr!(
                Locale::from_headers(&headers),
                "import-err-tables-not-in-profile"
            ),
        );
    }
    let rows = match parse_csv(Locale::from_headers(&headers), &form.csv_data) {
        Ok(rows) => rows,
        Err(message) => return reject(&headers, message),
    };
    let (table_headers, columns, data_rows) =
        match split_headers(Locale::from_headers(&headers), rows, &table_names) {
        Ok(parts) => parts,
        Err(message) => return reject(&headers, message),
    };

    let mut tables = Vec::new();
    for table_name in &table_names {
        let request = GetTableStructureRequest {
            profile_name: profile_name.clone(),
            table_names: vec![table_name.clone()],
        };
        let mut structures = state.structures.clone();
        let structure = match structures.get_table_structure(match authenticated_request(&headers, request) {
            Ok(request) => request,
            Err(_) => return Redirect::to("/login").into_response(),
        }).await {
            Ok(response) => response.into_inner().table_structures.remove(table_name),
            Err(error) => return grpc_error(&headers, &error),
        };
        let Some(structure) = structure else {
            return unavailable(
                &headers,
                tr!(
                    Locale::from_headers(&headers),
                    "import-err-missing-structure"
                ),
            );
        };
        tables.push(ImportTable {
            name: table_name.clone(),
            columns: exportable_columns(&structure).into_iter().collect(),
            types: column_types(&structure),
        });
    }

    let mut inserted = 0usize;
    for table in &tables {
        let positions = columns
            .iter()
            .enumerate()
            .filter(|(index, column)| {
                table_headers.as_ref().map_or(table_names.len() == 1, |headers| {
                    headers.get(*index).is_some_and(|name| name == &table.name)
                }) && table.columns.contains(*column)
            })
            .map(|(index, column)| (index, column.clone()))
            .collect::<Vec<_>>();
        if positions.is_empty() {
            return reject(
                &headers,
                tr!(
                    Locale::from_headers(&headers),
                    "import-err-no-importable-columns",
                    "table" => table.name.clone(),
                ),
            );
        }
        for (index, column) in columns.iter().enumerate() {
            let belongs = table_headers.as_ref().map_or(table_names.len() == 1, |headers| headers.get(index).is_some_and(|name| name == &table.name));
            // A system column is the server's to write, so a file that carries
            // one -- an export taken with the system columns included -- loads
            // with that column left where it is, not refused.
            if belongs && is_system_column(column) {
                continue;
            }
            if belongs && !table.columns.contains(column) {
                return reject(
                    &headers,
                    tr!(
                        Locale::from_headers(&headers),
                        "import-err-column-not-importable",
                        "column" => column.clone(),
                        "table" => table.name.clone(),
                    ),
                );
            }
        }
        let converted = match data_rows
            .iter()
            .enumerate()
            .map(|(row_index, row)| {
                row_for_table(Locale::from_headers(&headers), table, &positions, row).map_err(
                    |error| {
                        tr!(
                            Locale::from_headers(&headers),
                            "import-err-csv-row",
                            "row" => (row_index + 2) as i64,
                            "error" => error,
                        )
                    },
                )
            })
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(rows) => rows,
            Err(message) => return reject(&headers, message),
        };
        for chunk in converted.chunks(1_000) {
            let request = PostTableDataBulkRequest {
                profile_name: profile_name.clone(),
                table_name: table.name.clone(),
                rows: chunk.to_vec(),
            };
            let mut data = state.tables_data.clone();
            let response = match data.post_table_data_bulk(match authenticated_request(&headers, request) {
                Ok(request) => request,
                Err(_) => return Redirect::to("/login").into_response(),
            }).await {
                Ok(response) => response.into_inner(),
                Err(error) => return grpc_error(&headers, &error),
            };
            inserted += response.responses.iter().filter(|row| row.inserted_id > 0).count();
        }
    }
    Html(ui::render_success(
        Locale::from_headers(&headers),
        inserted,
        data_rows.len(),
        tables.len(),
    ))
    .into_response()
}

fn split_headers(
    locale: Locale,
    rows: Vec<Vec<String>>,
    tables: &[String],
) -> Result<(Option<Vec<String>>, Vec<String>, Vec<Vec<String>>), String> {
    if tables.len() > 1 {
        if rows.len() < 2 {
            return Err(tr!(locale, "import-err-multi-headers"));
        }
        let table_headers = rows[0].clone();
        if table_headers.iter().any(|name| !tables.contains(name)) {
            return Err(tr!(locale, "import-err-first-row"));
        }
        let columns = rows[1].clone();
        if columns.len() != table_headers.len() {
            return Err(tr!(locale, "import-err-header-lengths"));
        }
        validate_width(locale, &rows[2..], columns.len())?;
        Ok((Some(table_headers), columns, rows[2..].to_vec()))
    } else {
        let columns = rows[0].clone();
        validate_width(locale, &rows[1..], columns.len())?;
        Ok((None, columns, rows[1..].to_vec()))
    }
}

fn validate_width(locale: Locale, rows: &[Vec<String>], width: usize) -> Result<(), String> {
    if rows.iter().any(|row| row.len() != width) {
        Err(tr!(locale, "import-err-row-width"))
    } else if rows.is_empty() {
        Err(tr!(locale, "import-err-no-data-rows"))
    } else {
        Ok(())
    }
}

fn row_for_table(
    locale: Locale,
    table: &ImportTable,
    positions: &[(usize, String)],
    row: &[String],
) -> Result<PostTableDataBulkRow, String> {
    let mut data = HashMap::new();
    for (index, column) in positions {
        let data_type = table.types.get(column).ok_or_else(|| {
            tr!(
                locale,
                "import-err-missing-type",
                "column" => column.clone(),
            )
        })?;
        let value = csv_value(
            locale,
            row.get(*index).map(String::as_str).unwrap_or_default(),
            data_type,
        )?;
        data.insert(column.clone(), value);
    }
    Ok(PostTableDataBulkRow {
        data,
    })
}

fn render_loaded(headers: &HeaderMap, result: Result<super::state::ImportPageState, LoadError>) -> Response {
    match result {
        Ok(page) => Html(ui::render_page(&page)).into_response(),
        Err(error) => load_error(headers, error),
    }
}

/// A CSV this crate rejected before any of it reached the backend: an unknown
/// profile, a column the table has no place for, an unparseable cell. The
/// form's `hx-target` is `#submission-status`, so the answer is the alert
/// fragment — re-rendering the page here sent a whole `<html>` document to be
/// swapped into a status block.
fn reject(headers: &HeaderMap, message: String) -> Response {
    crate::ui::FormError::Rejected(message)
        .into_response(Locale::from_headers(headers), ui::render_error)
}

/// A gRPC failure, classified by its code. An import that the server refused
/// because of what was *in* the CSV — a script-consistency mismatch, a
/// validation pattern the value does not satisfy — is the user's to fix and
/// answers 422; only an actually unreachable backend answers 502.
fn grpc_error(headers: &HeaderMap, error: &tonic::Status) -> Response {
    crate::ui::FormError::from_status(error)
        .into_response(Locale::from_headers(headers), ui::render_error)
}

fn load_error(headers: &HeaderMap, error: LoadError) -> Response {
    let locale = Locale::from_headers(headers);
    error
        .into_form_error(locale, "import-err-permission")
        .into_response(locale, ui::render_error)
}

/// The backend answered, but not with what the import needs — a table the
/// catalogue lists and the structure service does not know. Nothing the user
/// can fix from the form.
fn unavailable(headers: &HeaderMap, message: String) -> Response {
    crate::ui::FormError::Unavailable(message)
        .into_response(Locale::from_headers(headers), ui::render_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn splits_single_table_csv_headers() {
        let rows = vec![
            vec!["name".to_string(), "amount".to_string()],
            vec!["One".to_string(), "10".to_string()],
        ];
        let (tables, columns, data) =
            split_headers(Locale::default(), rows, &["invoice".to_string()]).unwrap();
        assert!(tables.is_none());
        assert_eq!(columns, vec!["name", "amount"]);
        assert_eq!(data.len(), 1);
    }

    #[test]
    fn splits_multi_table_csv_headers() {
        let rows = vec![
            vec!["invoice".to_string(), "customer".to_string()],
            vec!["number".to_string(), "name".to_string()],
            vec!["I-1".to_string(), "Acme".to_string()],
        ];
        let targets = vec!["invoice".to_string(), "customer".to_string()];
        let (tables, columns, data) = split_headers(Locale::default(), rows, &targets).unwrap();
        assert_eq!(tables.unwrap(), targets);
        assert_eq!(columns, vec!["number", "name"]);
        assert_eq!(data.len(), 1);
    }
}

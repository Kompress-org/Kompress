use std::collections::{HashMap, HashSet};

use axum::{
    Form,
    extract::State,
    http::{HeaderMap, StatusCode},
    response::{Html, IntoResponse, Redirect, Response},
};

use crate::{
    AppState,
    definitions::{
        table_structure::GetTableStructureRequest,
        tables_data::{PostTableDataBulkRequest, PostTableDataBulkRow},
    },
    services::authenticated_request,
};

use super::{
    super::common::{
        csv::parse_csv,
        loader::LoadError,
        schema::{column_types, csv_value, exportable_columns},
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
    render_loaded(load_page(state, &headers, ImportForm::default(), None).await)
}

pub(crate) async fn import_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ImportForm>,
) -> Response {
    let submitted = form.clone();
    let page = match load_page(state.clone(), &headers, submitted.clone(), None).await {
        Ok(page) => page,
        Err(error) => return load_error(error),
    };
    if cross_site(&headers) {
        return (StatusCode::FORBIDDEN, "Cross-site form submission rejected").into_response();
    }
    let (profile_name, table_names) = match form.targets() {
        Ok(targets) => targets,
        Err(message) => return render_loaded(load_page(state, &headers, submitted, Some(message)).await),
    };
    let Some(profile) = page.catalog.profiles.iter().find(|profile| profile.name == profile_name) else {
        return render_loaded(load_page(state, &headers, submitted, Some("Unknown profile.".to_string())).await);
    };
    if table_names.iter().any(|name| !profile.tables.contains(name)) {
        return render_loaded(load_page(state, &headers, submitted, Some("One or more target tables do not belong to the profile.".to_string())).await);
    }
    let rows = match parse_csv(&form.csv_data) {
        Ok(rows) => rows,
        Err(message) => return render_loaded(load_page(state, &headers, submitted, Some(message)).await),
    };
    let (table_headers, columns, data_rows) = match split_headers(rows, &table_names) {
        Ok(parts) => parts,
        Err(message) => return render_loaded(load_page(state, &headers, submitted, Some(message)).await),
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
            Err(error) => return backend_error(error.message()),
        };
        let Some(structure) = structure else {
            return backend_error("The backend omitted a requested table structure.");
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
            return render_loaded(load_page(state, &headers, submitted, Some(format!("CSV has no importable columns for table '{}'.", table.name))).await);
        }
        for (index, column) in columns.iter().enumerate() {
            let belongs = table_headers.as_ref().map_or(table_names.len() == 1, |headers| headers.get(index).is_some_and(|name| name == &table.name));
            if belongs && !table.columns.contains(column) {
                return render_loaded(load_page(state, &headers, submitted, Some(format!("Column '{}' is not importable for table '{}'.", column, table.name))).await);
            }
        }
        let converted = match data_rows
            .iter()
            .enumerate()
            .map(|(row_index, row)| row_for_table(table, &positions, row).map_err(|error| format!("CSV row {}: {error}", row_index + 2)))
            .collect::<Result<Vec<_>, _>>()
        {
            Ok(rows) => rows,
            Err(message) => return render_loaded(load_page(state, &headers, submitted, Some(message)).await),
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
                Err(error) => return backend_error(error.message()),
            };
            inserted += response.responses.iter().filter(|row| row.inserted_id > 0).count();
        }
    }
    Html(ui::render_success(inserted, data_rows.len(), tables.len())).into_response()
}

fn split_headers(rows: Vec<Vec<String>>, tables: &[String]) -> Result<(Option<Vec<String>>, Vec<String>, Vec<Vec<String>>), String> {
    if tables.len() > 1 {
        if rows.len() < 2 {
            return Err("Multi-table CSV needs a table-header row and a column-header row.".to_string());
        }
        let table_headers = rows[0].clone();
        if table_headers.iter().any(|name| !tables.contains(name)) {
            return Err("The first CSV row must contain only selected table names.".to_string());
        }
        let columns = rows[1].clone();
        if columns.len() != table_headers.len() {
            return Err("Table and column header rows have different lengths.".to_string());
        }
        validate_width(&rows[2..], columns.len())?;
        Ok((Some(table_headers), columns, rows[2..].to_vec()))
    } else {
        let columns = rows[0].clone();
        validate_width(&rows[1..], columns.len())?;
        Ok((None, columns, rows[1..].to_vec()))
    }
}

fn validate_width(rows: &[Vec<String>], width: usize) -> Result<(), String> {
    if rows.iter().any(|row| row.len() != width) {
        Err("A CSV data row has a different number of fields than the header.".to_string())
    } else if rows.is_empty() {
        Err("CSV contains headers but no data rows.".to_string())
    } else {
        Ok(())
    }
}

fn row_for_table(table: &ImportTable, positions: &[(usize, String)], row: &[String]) -> Result<PostTableDataBulkRow, String> {
    let mut data = HashMap::new();
    for (index, column) in positions {
        let data_type = table.types.get(column).ok_or_else(|| format!("Missing type for column '{column}'"))?;
        let value = csv_value(row.get(*index).map(String::as_str).unwrap_or_default(), data_type)?;
        data.insert(column.clone(), value);
    }
    Ok(PostTableDataBulkRow {
        data,
    })
}

fn render_loaded(result: Result<super::state::ImportPageState, LoadError>) -> Response {
    match result {
        Ok(page) => Html(ui::render_page(&page)).into_response(),
        Err(error) => load_error(error),
    }
}

fn load_error(error: LoadError) -> Response {
    match error {
        LoadError::Unauthenticated => Redirect::to("/login").into_response(),
        LoadError::Forbidden => (StatusCode::FORBIDDEN, Html(ui::render_error("Insert permission is required for at least one readable table."))).into_response(),
        LoadError::Backend(message) => backend_error(&message),
    }
}

fn backend_error(message: &str) -> Response {
    (StatusCode::BAD_GATEWAY, Html(ui::render_error(message))).into_response()
}

fn cross_site(headers: &HeaderMap) -> bool {
    headers.get("sec-fetch-site").is_some_and(|value| value == "cross-site")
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
        let (tables, columns, data) = split_headers(rows, &["invoice".to_string()]).unwrap();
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
        let (tables, columns, data) = split_headers(rows, &targets).unwrap();
        assert_eq!(tables.unwrap(), targets);
        assert_eq!(columns, vec!["number", "name"]);
        assert_eq!(data.len(), 1);
    }
}

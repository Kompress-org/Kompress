use axum::{
    Form,
    extract::State,
    http::{HeaderMap, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
};

use crate::{
    AppState,
    definitions::{
        table_structure::GetTableStructureRequest,
        tables_data::{GetTableDataByPositionRequest, GetTableDataCountRequest},
    },
    {i18n::Locale, tr},
    services::authenticated_request,
};

use super::{
    super::common::{
        csv::write_record,
        loader::LoadError,
        schema::exportable_columns,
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
    let catalog = match load_page(state.clone(), &headers).await {
        Ok(page) => page.catalog,
        Err(error) => return load_error(&headers, error),
    };
    if cross_site(&headers) {
        return (
            StatusCode::FORBIDDEN,
            tr!(
                Locale::from_headers(&headers),
                "services-cross-site-rejected"
            ),
        )
            .into_response();
    }
    let (profile_name, table_names) = match form.targets(Locale::from_headers(&headers)) {
        Ok(targets) => targets,
        Err(message) => {
            return (
                StatusCode::BAD_REQUEST,
                Html(ui::render_error(
                    Locale::from_headers(&headers),
                    &message,
                )),
            )
                .into_response()
        }
    };
    let Some(profile) = catalog.profiles.iter().find(|profile| profile.name == profile_name) else {
        return (
            StatusCode::BAD_REQUEST,
            Html(ui::render_error(
                Locale::from_headers(&headers),
                &tr!(Locale::from_headers(&headers), "export-err-unknown-profile"),
            )),
        )
            .into_response();
    };
    if table_names.iter().any(|name| !profile.tables.contains(name)) {
        return (
            StatusCode::BAD_REQUEST,
            Html(ui::render_error(
                Locale::from_headers(&headers),
                &tr!(
                    Locale::from_headers(&headers),
                    "export-err-tables-not-in-profile"
                ),
            )),
        )
            .into_response();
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
            Err(error) => return backend_error(&headers, error.message()),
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
            Err(error) => return backend_error(&headers, error.message()),
        };
        let Ok(count) = u64::try_from(count) else {
            return backend_error(
                &headers,
                &tr!(Locale::from_headers(&headers), "export-err-negative-count"),
            );
        };
        tables.push(ExportTable { name: table_name.clone(), columns: exportable_columns(&structure), count });
    }

    let mut csv = String::new();
    if tables.len() > 1 {
        let table_headers = tables.iter().flat_map(|table| std::iter::repeat_n(table.name.clone(), table.columns.len())).collect::<Vec<_>>();
        write_record(&mut csv, &table_headers);
    }
    let headers_row = tables.iter().flat_map(|table| table.columns.clone()).collect::<Vec<_>>();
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
            };
            let mut data = state.tables_data.clone();
            let response = match data.get_table_data_by_position(match authenticated_request(&headers, request) {
                Ok(request) => request,
                Err(_) => return Redirect::to("/login").into_response(),
            }).await {
                Ok(response) => response.into_inner(),
                Err(error) => return backend_error(&headers, error.message()),
            };
            row.extend(table.columns.iter().map(|column| response.data.get(column).cloned().unwrap_or_default()));
        }
        write_record(&mut csv, &row);
    }

    let filename = format!("{}_{}.csv", profile_name, table_names.join("_"));
    let mut response = csv.into_response();
    response.headers_mut().insert(header::CONTENT_TYPE, HeaderValue::from_static("text/csv; charset=utf-8"));
    if let Ok(value) = HeaderValue::try_from(format!("attachment; filename=\"{filename}\"")) {
        response.headers_mut().insert(header::CONTENT_DISPOSITION, value);
    }
    response
}

fn load_error(headers: &HeaderMap, error: LoadError) -> Response {
    match error {
        LoadError::Unauthenticated => Redirect::to("/login").into_response(),
        LoadError::Forbidden => (
            StatusCode::FORBIDDEN,
            Html(ui::render_error(
                Locale::from_headers(headers),
                &tr!(
                    Locale::from_headers(headers),
                    "export-err-permission"
                ),
            )),
        )
            .into_response(),
        LoadError::Backend(message) => backend_error(headers, &message),
    }
}

fn backend_error(headers: &HeaderMap, message: &str) -> Response {
    (
        StatusCode::BAD_GATEWAY,
        Html(ui::render_error(Locale::from_headers(headers), message)),
    )
        .into_response()
}

fn cross_site(headers: &HeaderMap) -> bool {
    headers.get("sec-fetch-site").is_some_and(|value| value == "cross-site")
}

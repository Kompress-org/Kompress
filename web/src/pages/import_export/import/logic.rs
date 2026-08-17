use std::collections::HashMap;

use axum::{
    extract::State,
    http::{HeaderMap, HeaderValue, header},
    response::{Html, IntoResponse, Redirect, Response},
};
// The review posts a destination and selected CSV position once per table row;
// only axum-extra's HTML form decoder preserves repeated keys as vectors.
use axum_extra::extract::Form;

use crate::{
    AppState,
    definitions::{
        table_structure::GetTableStructureRequest,
        tables_data::{PostTableDataBulkRequest, PostTableDataBulkRow},
    },
    services::{authenticated_request, reject_cross_site},
    {i18n::Locale, tr},
};

use super::{
    super::common::{
        loader::LoadError,
        schema::{column_types, csv_value},
    },
    destination::{DestinationColumn, destination_columns, resolve},
    loader::load_page,
    prepare::{
        Prepared, Source, canonical_csv, normalize_dates, prepare, read_mapping, read_source,
    },
    state::{ImportForm, MappingRow, MappingStep, PreviewStep, SourceOption, Step},
    ui,
};

/// How many prepared rows the preview shows.
const PREVIEW_ROWS: usize = 20;

/// The table an import writes into, as the server currently declares it.
///
/// Loaded again at every step rather than carried in the form. The destination
/// list is what makes a mapping mean anything, so it comes from the table each
/// time: a column dropped or made read-only while the form sat open turns into
/// a refusal on the next click instead of a value written somewhere else.
struct Destination {
    table_name: String,
    columns: Vec<DestinationColumn>,
    types: HashMap<String, String>,
}

impl Destination {
    /// The destination names, for the parts of the preparation that only need
    /// to know which columns exist.
    fn names(&self) -> Vec<String> {
        self.columns
            .iter()
            .map(|column| column.name.clone())
            .collect()
    }
}

/// GET /admin/import
pub(crate) async fn import_page(State(state): State<AppState>, headers: HeaderMap) -> Response {
    match load_page(state, &headers, ImportForm::default(), Step::Source).await {
        Ok(page) => Html(ui::render_page(&page)).into_response(),
        Err(error) => load_error(&headers, error),
    }
}

/// POST /admin/import/source — back to the first step, with the answers the
/// user already gave still in the fields.
pub(crate) async fn source_step(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ImportForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    render_step(state, &headers, form, Step::Source).await
}

/// POST /admin/import/prepare — parsed CSV columns mapped onto fixed table
/// columns.
pub(crate) async fn prepare_step(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ImportForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let locale = Locale::from_headers(&headers);
    let destination = match destination(state.clone(), &headers, &form).await {
        Ok(destination) => destination,
        Err(response) => return response,
    };
    let source = match read_source(locale, &form.csv_data) {
        Ok(source) => source,
        Err(message) => return reject(&headers, message),
    };

    // Answers are keyed by stable destination id, so a rename between review
    // and import does not retarget one.
    let answered = form
        .rows()
        .into_iter()
        .filter_map(|(key, position)| Some((key.to_string(), position?)))
        .collect::<HashMap<_, _>>();
    let has_answers = !form.destination.is_empty();

    let positions_by_name = source
        .header
        .iter()
        .enumerate()
        .fold(HashMap::<&str, Vec<usize>>::new(), |mut positions, (index, name)| {
            positions.entry(name.as_str()).or_default().push(index);
            positions
        });
    let rows = destination
        .columns
        .iter()
        .map(|column| {
            let key = column.key.encode();
            let chosen_index = if has_answers {
                answered.get(&key).copied()
            } else {
                positions_by_name
                    .get(column.name.as_str())
                    .filter(|positions| positions.len() == 1)
                    .and_then(|positions| positions.first().copied())
            };
            MappingRow {
                key,
                name: column.name.clone(),
                required: column.required,
                chosen: chosen_index
                    .map(|index| (index + 1).to_string())
                    .unwrap_or_default(),
                example: chosen_index
                    .map(|index| source.example(index).to_string())
                    .unwrap_or_default(),
            }
        })
        .collect::<Vec<_>>();
    let mapped = rows.iter().filter(|row| !row.chosen.is_empty()).count();
    let attention = rows.len().saturating_sub(mapped);

    let step = Step::Mapping(MappingStep {
        table_name: destination.table_name.clone(),
        rows,
        sources: source_options(locale, &source),
        source_rows: source.rows.len(),
        mapped,
        attention,
    });
    render_step(state, &headers, form, step).await
}

/// POST /admin/import/preview — the prepared import, before anything is sent.
pub(crate) async fn preview_step(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ImportForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let locale = Locale::from_headers(&headers);
    let (destination, source, prepared) = match prepared(state.clone(), &headers, &form).await {
        Ok(parts) => parts,
        Err(response) => return response,
    };

    let sources = source_options(locale, &source);
    let step = Step::Preview(PreviewStep {
        table_name: destination.table_name.clone(),
        columns: prepared.columns.clone(),
        rows: prepared.preview_rows(PREVIEW_ROWS).to_vec(),
        hidden_rows: prepared.hidden_rows(PREVIEW_ROWS),
        source_rows: prepared.row_count(),
        ignored: prepared
            .ignored
            .iter()
            .filter_map(|position| Some(sources.get(position - 1)?.label.clone()))
            .collect(),
        missing_required: destination
            .columns
            .iter()
            .filter(|column| column.required && prepared.empty.contains(&column.name))
            .map(|column| column.name.clone())
            .collect(),
        empty: prepared.empty.clone(),
        csv: canonical_csv(&prepared),
    });
    render_step(state, &headers, form, step).await
}

/// POST /admin/import — the prepared rows, converted and inserted.
///
/// From here on nothing about mapping exists any more: what is sent is the
/// canonical import, and the server decides types, validations, scripts, links
/// and permissions exactly as it does for any other insert.
pub(crate) async fn import_csv(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ImportForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let locale = Locale::from_headers(&headers);
    let (profile_name, _) = match form.target(locale) {
        Ok(target) => target,
        Err(message) => return reject(&headers, message),
    };
    let (destination, _, prepared) = match prepared(state.clone(), &headers, &form).await {
        Ok(parts) => parts,
        Err(response) => return response,
    };

    let converted = match prepared
        .rows
        .iter()
        .enumerate()
        .map(|(index, row)| {
            bulk_row(locale, &destination, &prepared.columns, row).map_err(|error| {
                tr!(
                    locale,
                    "import-err-csv-row",
                    // The header is row 1 of the file the user is looking at,
                    // so the first data row is row 2.
                    "row" => (index + 2) as i64,
                    "error" => error,
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()
    {
        Ok(rows) => rows,
        Err(message) => return reject(&headers, message),
    };

    let mut inserted = 0usize;
    for (chunk_index, chunk) in converted.chunks(1_000).enumerate() {
        let request = PostTableDataBulkRequest {
            profile_name: profile_name.clone(),
            table_name: destination.table_name.clone(),
            rows: chunk.to_vec(),
        };
        let mut data = state.tables_data.clone();
        let response = match data
            .post_table_data_bulk(match authenticated_request(&headers, request) {
                Ok(request) => request,
                Err(_) => return Redirect::to("/login").into_response(),
            })
            .await
        {
            Ok(response) => response.into_inner(),
            Err(error) => {
                return import_error(
                    &headers,
                    &error,
                    inserted,
                    chunk_index * 1_000,
                    prepared.row_count(),
                );
            }
        };
        inserted += response
            .responses
            .iter()
            .filter(|row| row.inserted_id > 0)
            .count();
    }

    Html(ui::render_success(
        locale,
        inserted,
        prepared.row_count(),
        &destination.table_name,
    ))
    .into_response()
}

/// POST /admin/import/prepared.csv — the same file the import would read, to
/// look at elsewhere and bring back later.
pub(crate) async fn download_prepared(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ImportForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let (destination, _, prepared) = match prepared(state, &headers, &form).await {
        Ok(parts) => parts,
        Err(response) => return response,
    };
    let csv = canonical_csv(&prepared);
    let filename = format!("{}_prepared.csv", destination.table_name);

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

/// The table this import writes into, once the form's scope and table have been
/// checked against what the caller may actually import into.
async fn destination(
    state: AppState,
    headers: &HeaderMap,
    form: &ImportForm,
) -> Result<Destination, Response> {
    let locale = Locale::from_headers(headers);
    let page = load_page(state.clone(), headers, form.clone(), Step::Source)
        .await
        .map_err(|error| load_error(headers, error))?;
    let (profile_name, table_name) = form
        .target(locale)
        .map_err(|message| reject(headers, message))?;
    let profile = page
        .catalog
        .profiles
        .iter()
        .find(|profile| profile.name == profile_name)
        .ok_or_else(|| reject(headers, tr!(locale, "import-err-unknown-profile")))?;
    if !profile.tables.contains(&table_name) {
        return Err(reject(
            headers,
            tr!(locale, "import-err-tables-not-in-profile"),
        ));
    }

    let request = GetTableStructureRequest {
        profile_name,
        table_names: vec![table_name.clone()],
    };
    let mut structures = state.structures.clone();
    let structure = structures
        .get_table_structure(
            authenticated_request(headers, request)
                .map_err(|_| Redirect::to("/login").into_response())?,
        )
        .await
        .map_err(|error| grpc_error(headers, &error))?
        .into_inner()
        .table_structures
        .remove(&table_name)
        .ok_or_else(|| unavailable(headers, tr!(locale, "import-err-missing-structure")))?;

    let columns = destination_columns(&structure);
    if columns.is_empty() {
        return Err(reject(
            headers,
            tr!(
                locale,
                "import-err-no-importable-columns",
                "table" => table_name.clone(),
            ),
        ));
    }
    Ok(Destination {
        table_name,
        types: column_types(&structure),
        columns,
    })
}

/// The prepared import: the file read, the mapping resolved against the table
/// as it stands, and the two applied.
///
/// Shared by preview, download and import so that all three are the same file —
/// looking at it and importing it cannot disagree about what it contains.
async fn prepared(
    state: AppState,
    headers: &HeaderMap,
    form: &ImportForm,
) -> Result<(Destination, Source, Prepared), Response> {
    let locale = Locale::from_headers(headers);
    let destination = destination(state, headers, form).await?;
    let source = read_source(locale, &form.csv_data)
        .map_err(|message| reject(headers, message))?;

    // Every posted destination has to still exist and still be writable. A key
    // that resolves to nothing is refused rather than skipped: skipping it
    // would quietly import a subset of what the preview promised.
    let mut chosen = Vec::new();
    for (key, position) in form.rows() {
        let column = resolve(&destination.columns, key).ok_or_else(|| {
            reject(
                headers,
                tr!(
                    locale,
                    "import-err-destination-missing",
                    "table" => destination.table_name.clone(),
                ),
            )
        })?;
        chosen.push((column.name.clone(), position));
    }

    let assignments =
        read_mapping(locale, &chosen, &source).map_err(|message| reject(headers, message))?;
    let mut prepared = prepare(&assignments, &source, &destination.names());
    normalize_dates(
        locale,
        &mut prepared,
        &destination.types,
        form.date_format,
    )
    .map_err(|message| reject(headers, message))?;
    Ok((destination, source, prepared))
}

/// The file's columns as every picker offers them: `hl — position 3`, and just
/// the position when the file left the name blank.
fn source_options(locale: Locale, source: &Source) -> Vec<SourceOption> {
    (0..source.width())
        .map(|index| {
            let position = (index + 1) as i64;
            let name = source.name(index).trim();
            SourceOption {
                position: index + 1,
                name: name.to_string(),
                label: if name.is_empty() {
                    tr!(locale, "import-source-unnamed", "position" => position)
                } else {
                    tr!(
                        locale,
                        "import-source-option",
                        "name" => name.to_string(),
                        "position" => position,
                    )
                },
                example: source.example(index).to_string(),
            }
        })
        .collect()
}

/// One prepared row as the bulk insert takes it: values under their destination
/// names, converted to the column's type.
fn bulk_row(
    locale: Locale,
    destination: &Destination,
    columns: &[String],
    row: &[String],
) -> Result<PostTableDataBulkRow, String> {
    let mut data = HashMap::new();
    for (index, column) in columns.iter().enumerate() {
        let data_type = destination.types.get(column).ok_or_else(|| {
            tr!(
                locale,
                "import-err-missing-type",
                "column" => column.clone(),
            )
        })?;
        let value = csv_value(
            locale,
            row.get(index).map(String::as_str).unwrap_or_default(),
            data_type,
        )?;
        data.insert(column.clone(), value);
    }
    Ok(PostTableDataBulkRow { data })
}

async fn render_step(
    state: AppState,
    headers: &HeaderMap,
    form: ImportForm,
    step: Step,
) -> Response {
    match load_page(state, headers, form, step).await {
        Ok(page) => Html(ui::render_step(&page)).into_response(),
        Err(error) => load_error(headers, error),
    }
}

/// Something this crate refused before any of it reached the backend: an
/// unknown scope, a position the file does not have, a cell no type accepts.
/// The buttons target `#submission-status`, so the answer is the alert fragment
/// rather than a whole page.
fn reject(headers: &HeaderMap, message: String) -> Response {
    crate::ui::FormError::Rejected(message)
        .into_response(Locale::from_headers(headers), ui::render_error)
}

/// A gRPC failure, classified by its code. An import the server refused because
/// of what was *in* the rows — a script-consistency mismatch, a validation
/// pattern a value does not satisfy — is the user's to fix and answers 422;
/// only an actually unreachable backend answers 502.
fn grpc_error(headers: &HeaderMap, error: &tonic::Status) -> Response {
    crate::ui::FormError::from_status(error)
        .into_response(Locale::from_headers(headers), ui::render_error)
}

fn import_error(
    headers: &HeaderMap,
    error: &tonic::Status,
    inserted_before_chunk: usize,
    chunk_start: usize,
    prepared_rows: usize,
) -> Response {
    let Some((failed_row_index, inserted_in_chunk)) = bulk_failure(error) else {
        return grpc_error(headers, error);
    };
    let locale = Locale::from_headers(headers);
    let failure = crate::ui::FormError::from_status(error);
    if matches!(failure, crate::ui::FormError::Unauthenticated) {
        return failure.into_response(locale, ui::render_error);
    }
    let status = failure.status_code();
    let message = ui::render_import_failure(
        locale,
        inserted_before_chunk + inserted_in_chunk,
        prepared_rows,
        // One header row precedes the data, and CSV rows are one-based.
        chunk_start + failed_row_index + 2,
        failure.message(),
    );
    (status, Html(message)).into_response()
}

fn bulk_failure(error: &tonic::Status) -> Option<(usize, usize)> {
    let failed_row_index = error
        .metadata()
        .get(crate::grpc_error::BULK_FAILED_ROW_INDEX_METADATA_KEY)?
        .to_str()
        .ok()?
        .parse()
        .ok()?;
    let inserted_rows = error
        .metadata()
        .get(crate::grpc_error::BULK_INSERTED_ROWS_METADATA_KEY)?
        .to_str()
        .ok()?
        .parse()
        .ok()?;
    Some((failed_row_index, inserted_rows))
}

fn load_error(headers: &HeaderMap, error: LoadError) -> Response {
    let locale = Locale::from_headers(headers);
    error
        .into_form_error(locale, "import-err-permission")
        .into_response(locale, ui::render_error)
}

/// The backend answered, but not with what the import needs — a table the
/// catalogue lists and the structure service does not know.
fn unavailable(headers: &HeaderMap, message: String) -> Response {
    crate::ui::FormError::Unavailable(message)
        .into_response(Locale::from_headers(headers), ui::render_error)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn source() -> Source {
        read_source(
            Locale::default(),
            "\"1\",\"1b\",\"hl\",\"\",\"s\"\n\"x1\",\"x2\",\"value-a\",\"value-b\",\"value-c\"\n",
        )
        .unwrap()
    }

    /// Every picker offers the file's columns by name *and* position, because
    /// the name is what a person recognises and the position is what is stored.
    #[test]
    fn a_source_column_is_offered_by_name_and_position() {
        let options = source_options(Locale::default(), &source());

        assert_eq!(options.len(), 5);
        assert!(options[2].label.contains("hl"), "{}", options[2].label);
        assert!(options[2].label.contains('3'), "{}", options[2].label);
    }

    /// A file that left a column unnamed still has that column, and it is still
    /// selectable — by the one thing it does have.
    #[test]
    fn an_unnamed_source_column_is_offered_by_position_alone() {
        let options = source_options(Locale::default(), &source());

        assert!(options[3].label.contains('4'), "{}", options[3].label);
    }
}

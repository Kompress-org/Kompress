use std::collections::HashMap;

use axum::{
    extract::{Path, State},
    http::{HeaderMap, HeaderName, HeaderValue, StatusCode, header},
    response::{Html, IntoResponse, Redirect, Response},
};
// The review posts a destination and selected CSV position once per table row;
// only axum-extra's HTML form decoder preserves repeated keys as vectors.
use axum_extra::extract::Form;

use crate::{
    AppState,
    definitions::{
        table_structure::{GetTableImportDescriptorRequest, GetTableStructureRequest},
        tables_data::{
            AbortTableDataImportRequest, BeginTableDataImportRequest, CommitTableDataImportRequest,
            StageTableDataImportRequest, TableDataImportRow,
        },
    },
    services::{authenticated_request, reject_cross_site},
    {i18n::Locale, tr},
};

use super::{
    super::common::{
        loader::LoadError,
        schema::{column_types, csv_value},
    },
    destination::{
        DestinationColumn, destination_columns, projection_verification_column_ids, resolve,
    },
    loader::load_page,
    prepare::{
        Assignment, Prepared, Source, canonical_csv, normalize_dates, prepare, read_mapping,
        read_source,
    },
    progress::Outcome,
    state::{ImportForm, MappingRow, MappingStep, PreviewStep, SourceOption, Step},
    ui,
};

/// How many prepared rows the preview shows.
const PREVIEW_ROWS: usize = 20;

/// How many rows one staged import chunk carries. Also the granularity of the progress
/// the page shows, since a chunk is what the running total counts.
const CHUNK_ROWS: usize = 1_000;

/// The table an import writes into, as the server currently declares it.
///
/// Loaded again at every step rather than carried in the form. The destination
/// list is what makes a mapping mean anything, so it comes from the table each
/// time: a column dropped or made read-only while the form sat open turns into
/// a refusal on the next click instead of a value written somewhere else.
struct Destination {
    table_name: String,
    table_revision: i64,
    columns: Vec<DestinationColumn>,
    types: HashMap<String, String>,
    cells: HashMap<String, (String, String, i32)>,
}

impl Destination {
    /// Writable columns are always prepared so an unmapped form field keeps
    /// its existing NULL/default behavior. Projection verifications only
    /// travel when the user mapped a CSV value to them.
    fn prepared_names(&self, assignments: &[Assignment]) -> Vec<String> {
        self.columns
            .iter()
            .filter(|column| {
                !column.verification
                    || assignments
                        .iter()
                        .any(|assignment| assignment.column == column.name)
            })
            .map(|column| column.name.clone())
            .collect()
    }

    fn is_verification(&self, name: &str) -> bool {
        self.columns
            .iter()
            .any(|column| column.name == name && column.verification)
    }

    fn writable_types(&self) -> HashMap<String, String> {
        self.types
            .iter()
            .filter(|(name, _)| !self.is_verification(name))
            .map(|(name, data_type)| (name.clone(), data_type.clone()))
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

    let rows = destination
        .columns
        .iter()
        .map(|column| {
            let key = column.key.encode();
            let chosen_index = if has_answers {
                answered.get(&key).copied()
            } else {
                None
            };
            MappingRow {
                key,
                name: column.name.clone(),
                required: column.required,
                verification: column.verification,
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
    let attention = rows
        .iter()
        .filter(|row| row.chosen.is_empty() && !row.verification)
        .count();

    let step = Step::Mapping(MappingStep {
        table_name: destination.table_name.clone(),
        sources: source_options(locale, &source),
        rows,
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
/// From here on the prepared column names carry the mapping. The server applies
/// ordinary insert rules and treats any mapped linked projection as an
/// assertion that must match the value reached through its link.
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
            import_row(locale, &destination, &prepared.columns, row).map_err(|error| {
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

    // Everything above is the request's work — refusing it is still an answer
    // to this POST. The insert itself is not: it is as long as the file, so it
    // becomes a job, and the answer is the card that watches it.
    let Some(session) = crate::cookie_value(&headers, crate::ui::SESSION_COOKIE) else {
        return Redirect::to("/login").into_response();
    };
    let session = session.to_string();
    if state.imports.is_running(&session) {
        return reject(&headers, tr!(locale, "import-err-already-running"));
    }

    let id = state
        .imports
        .start(&session, &destination.table_name, prepared.row_count());
    tokio::spawn(run_import(Running {
        state: state.clone(),
        headers,
        id: id.clone(),
        profile_name,
        table_name: destination.table_name.clone(),
        table_revision: destination.table_revision,
        rows: converted,
    }));

    match state.imports.snapshot(&id, &session) {
        Some(snapshot) => Html(ui::render_progress(locale, &id, &snapshot)).into_response(),
        // The job was registered a line ago, so this is unreachable in
        // practice; it is not worth a panic on the import path.
        None => (
            StatusCode::INTERNAL_SERVER_ERROR,
            Html(ui::render_error(
                locale,
                &tr!(locale, "import-progress-gone"),
            )),
        )
            .into_response(),
    }
}

/// GET /admin/import/progress/{id} — how far the import has got, or how it
/// ended.
///
/// The card polls this every second and swaps itself for the answer, so this
/// endpoint renders both: another card while the import runs, and the same
/// success or failure alert the POST used to answer with once it is over.
pub(crate) async fn import_progress(
    State(state): State<AppState>,
    headers: HeaderMap,
    Path(id): Path<String>,
) -> Response {
    let locale = Locale::from_headers(&headers);
    let Some(session) = crate::cookie_value(&headers, crate::ui::SESSION_COOKIE) else {
        return Redirect::to("/login").into_response();
    };
    // Someone else's job id, or one dropped after it finished. Either way there
    // is nothing to report, and the alert says so rather than the card polling
    // a job that will never answer.
    let Some(snapshot) = state.imports.snapshot(&id, session) else {
        return no_store(reject(&headers, tr!(locale, "import-progress-gone")));
    };

    let response = match &snapshot.outcome {
        None => Html(ui::render_progress(locale, &id, &snapshot)).into_response(),
        Some(Outcome::Succeeded) => Html(ui::render_success(
            locale,
            snapshot.inserted,
            snapshot.total_rows,
            &snapshot.table_name,
        ))
        .into_response(),
        Some(Outcome::RowFailed {
            status,
            csv_row,
            backend,
        }) => (
            *status,
            Html(ui::render_import_failure(
                locale,
                snapshot.inserted,
                snapshot.total_rows,
                *csv_row,
                backend,
            )),
        )
            .into_response(),
        Some(Outcome::Refused { status, message }) => {
            (*status, Html(ui::render_error(locale, message))).into_response()
        }
        // A poll is an XHR, so a 303 here would be followed by the XHR and the
        // login page swapped into the card. Ask htmx to navigate the browser,
        // which is what redirecting to /login means everywhere else.
        Some(Outcome::SessionLost) => (
            [(
                HeaderName::from_static("hx-redirect"),
                HeaderValue::from_static("/login"),
            )],
            Html(String::new()),
        )
            .into_response(),
    };
    no_store(response)
}

/// A browser or an intermediary caching this poll's answer is exactly how "the
/// backend finished" and "what the page shows" come apart: the dialog's whole
/// point is that every second's answer is the server's current answer, never
/// a replay of an earlier one.
fn no_store(mut response: Response) -> Response {
    response
        .headers_mut()
        .insert(header::CACHE_CONTROL, HeaderValue::from_static("no-store"));
    response
}

/// One spawned import: what the walk through the prepared rows needs, and
/// nothing that belonged to the request that started it.
struct Running {
    state: AppState,
    /// The session cookie the chunks are sent with. The import outlives the
    /// request, but not the session: a signed-out user's remaining chunks are
    /// refused by the backend, exactly as they would have been inline.
    headers: HeaderMap,
    id: String,
    profile_name: String,
    table_name: String,
    table_revision: i64,
    rows: Vec<TableDataImportRow>,
}

/// The insert, chunk by chunk, reporting after each one.
async fn run_import(job: Running) {
    let jobs = job.state.imports.clone();
    let begin = BeginTableDataImportRequest {
        profile_name: job.profile_name.clone(),
    };
    let Ok(begin) = authenticated_request(&job.headers, begin) else {
        return jobs.finish(&job.id, 0, Outcome::SessionLost);
    };
    let mut data = job.state.tables_data.clone();
    let import_id = match data.begin_table_data_import(begin).await {
        Ok(response) => response.into_inner().import_id,
        Err(error) => {
            let (_, outcome) = import_failure(&error, 0, 0);
            return jobs.finish(&job.id, 0, outcome);
        }
    };
    let mut staged = 0usize;

    for chunk in job.rows.chunks(CHUNK_ROWS) {
        let request = StageTableDataImportRequest {
            import_id: import_id.clone(),
            table_name: job.table_name.clone(),
            rows: chunk.to_vec(),
            expected_table_revision: job.table_revision,
        };
        let Ok(request) = authenticated_request(&job.headers, request) else {
            abort_import(&job, &import_id).await;
            return jobs.finish(&job.id, 0, Outcome::SessionLost);
        };
        match data.stage_table_data_import(request).await {
            Ok(response) => {
                staged = usize::try_from(response.into_inner().total_staged_rows)
                    .unwrap_or(job.rows.len());
                jobs.advance(&job.id, staged);
            }
            Err(error) => {
                abort_import(&job, &import_id).await;
                let (_, outcome) = import_failure(&error, 0, 0);
                return jobs.finish(&job.id, 0, outcome);
            }
        }
    }

    let mut commit_attempt = 0;
    let committed = loop {
        let Ok(commit) = authenticated_request(
            &job.headers,
            CommitTableDataImportRequest {
                import_id: import_id.clone(),
            },
        ) else {
            abort_import(&job, &import_id).await;
            return jobs.finish(&job.id, 0, Outcome::SessionLost);
        };
        match data.commit_table_data_import(commit).await {
            Err(error)
                if commit_attempt == 0
                    && matches!(
                        error.code(),
                        tonic::Code::Cancelled
                            | tonic::Code::Unknown
                            | tonic::Code::DeadlineExceeded
                            | tonic::Code::Internal
                            | tonic::Code::Unavailable
                    ) =>
            {
                // The first commit may have reached PostgreSQL even if its response was lost.
                // Completed sessions are durable, so repeating this call cannot duplicate rows.
                commit_attempt += 1;
            }
            result => break result,
        }
    };
    match committed {
        Ok(response) => {
            let response = response.into_inner();
            if !response.success {
                abort_import(&job, &import_id).await;
                return jobs.finish(&job.id, 0, Outcome::Refused {
                    status: StatusCode::CONFLICT,
                    message: "This import changes inventory and requires review in the desktop application. No rows were saved.".into(),
                });
            }
            let inserted = usize::try_from(response.inserted_rows).unwrap_or(staged);
            jobs.finish(&job.id, inserted, Outcome::Succeeded);
        }
        Err(error) => {
            abort_import(&job, &import_id).await;
            let (_, outcome) = import_failure(&error, 0, 0);
            jobs.finish(&job.id, 0, outcome);
        }
    }
}

async fn abort_import(job: &Running, import_id: &str) {
    let Ok(request) = authenticated_request(
        &job.headers,
        AbortTableDataImportRequest {
            import_id: import_id.to_string(),
        },
    ) else {
        return;
    };
    let mut data = job.state.tables_data.clone();
    let _ = data.abort_table_data_import(request).await;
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

    let descriptor_request = GetTableImportDescriptorRequest {
        profile_name: profile_name.clone(),
        table_name: table_name.clone(),
    };
    let mut structures = state.structures.clone();
    let descriptor = structures
        .get_table_import_descriptor(
            authenticated_request(headers, descriptor_request)
                .map_err(|_| Redirect::to("/login").into_response())?,
        )
        .await
        .map_err(|error| grpc_error(headers, &error))?
        .into_inner();

    let request = GetTableStructureRequest {
        profile_name,
        table_names: vec![table_name.clone()],
    };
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

    let projection_column_ids = projection_verification_column_ids(&descriptor.fields);
    let columns = destination_columns(&structure, &projection_column_ids);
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
    for field in descriptor.fields.iter().filter(|field| field.writable) {
        let column = structure.columns.iter().find(|column| column.name == field.name)
            .ok_or_else(|| unavailable(headers, format!("Missing column structure: {}", field.name)))?;
        let kind = common::proto::komp_ac::common::CellKind::try_from(column.cell_kind)
            .map_err(|error| unavailable(headers, error.to_string()))?;
        if kind == common::proto::komp_ac::common::CellKind::Unspecified
            || !field.accepted_kinds.contains(&column.cell_kind) {
            return Err(unavailable(headers, format!("Invalid import cell kind: {}", field.name)));
        }
    }
    Ok(Destination {
        table_name,
        table_revision: descriptor.table_revision,
        cells: structure.columns.iter().map(|column| (column.name.clone(), (column.field_type.clone(), column.currency.clone(), column.cell_kind))).collect(),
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
    let source = read_source(locale, &form.csv_data).map_err(|message| reject(headers, message))?;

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
    let prepared_names = destination.prepared_names(&assignments);
    let mut prepared = prepare(&assignments, &source, &prepared_names);
    let writable_types = destination.writable_types();
    normalize_dates(locale, &mut prepared, &writable_types, form.date_format)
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

/// One prepared row as the staged import takes it: values under their destination
/// names. Values, including projection assertions, use the column's cell kind.
fn import_row(
    locale: Locale,
    destination: &Destination,
    columns: &[String],
    row: &[String],
) -> Result<TableDataImportRow, String> {
    let mut data = HashMap::new();
    for (index, column) in columns.iter().enumerate() {
        let raw = row.get(index).map(String::as_str).unwrap_or_default();
        let (field_type, currency, cell_kind) = destination.cells.get(column).ok_or_else(|| format!("Missing column type: {column}"))?;
        let value = csv_value(locale, raw, *cell_kind, field_type, currency)?;
        data.insert(column.clone(), value);
    }
    Ok(TableDataImportRow {
        data,
        reference_match: common::proto::komp_ac::tables_data::ImportReferenceMatch::Key as i32,
        link_display_columns: Vec::new(),
    })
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
    crate::ui::FormError::from_status_with_message(error, format!("{error:?}"))
        .into_response(Locale::from_headers(headers), ui::render_error)
}

/// How a failed atomic commit ends the import. Staging progress is discarded:
/// a failed import commits no profile rows.
fn import_failure(
    error: &tonic::Status,
    _inserted_before_chunk: usize,
    chunk_start: usize,
) -> (usize, Outcome) {
    let failure = crate::ui::FormError::from_status_with_message(error, format!("{error:?}"));
    if matches!(failure, crate::ui::FormError::Unauthenticated) {
        return (0, Outcome::SessionLost);
    }
    let status = failure.status_code();
    match import_row_failure(error) {
        Some(failed_row_index) => (
            0,
            Outcome::RowFailed {
                status,
                // One header row precedes the data, and CSV rows are one-based.
                csv_row: chunk_start + failed_row_index + 2,
                backend: format!("{error:?}"),
            },
        ),
        // The backend refused the import without identifying one row.
        None => (
            0,
            Outcome::Refused {
                status,
                message: failure.message().to_string(),
            },
        ),
    }
}

fn import_row_failure(error: &tonic::Status) -> Option<usize> {
    error
        .metadata()
        .get(crate::grpc_error::IMPORT_FAILED_ROW_INDEX_METADATA_KEY)?
        .to_str()
        .ok()?
        .parse()
        .ok()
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
    use crate::definitions::common::{CellKind, cell_value::Kind};

    use crate::pages::import_export::import::destination::DestinationKey;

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

    #[test]
    fn import_rows_keep_decimal_scale_and_integer_precision() {
        let destination = Destination {
            table_name: "orders".to_string(),
            table_revision: 1,
            columns: vec![
                DestinationColumn {
                    key: DestinationKey::Column(1),
                    name: "projected_amount".to_string(),
                    required: false,
                    verification: true,
                },
                DestinationColumn {
                    key: DestinationKey::Column(2),
                    name: "ordinary_number".to_string(),
                    required: false,
                    verification: false,
                },
            ],
            cells: HashMap::from([
                ("projected_amount".to_string(), ("numeric".to_string(), String::new(), CellKind::Decimal as i32)),
                ("ordinary_number".to_string(), ("bigint".to_string(), String::new(), CellKind::Integer as i32)),
            ]),
            types: HashMap::from([
                ("projected_amount".to_string(), "NUMERIC".to_string()),
                ("ordinary_number".to_string(), "BIGINT".to_string()),
            ]),
        };

        let row = import_row(
            Locale::default(),
            &destination,
            &[
                "projected_amount".to_string(),
                "ordinary_number".to_string(),
            ],
            &["10.00".to_string(), "001".to_string()],
        )
        .unwrap();

        assert_eq!(
            row.data["projected_amount"].kind,
            Some(Kind::Decimal("10.00".to_string()))
        );
        assert_eq!(
            row.data["ordinary_number"].kind,
            Some(Kind::Integer(1))
        );
        assert!(
            !destination
                .writable_types()
                .contains_key("projected_amount")
        );
    }
}

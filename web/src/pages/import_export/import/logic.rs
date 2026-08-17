use std::collections::HashMap;

use axum::{
    extract::State,
    http::{HeaderMap, HeaderValue, header},
    response::{Html, IntoResponse, Redirect, Response},
};
// A mapping posts `mapping` once per source position, and `axum::Form`
// (serde_urlencoded) cannot decode repeated keys into a `Vec`.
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
        schema::{column_types, csv_value, importable_columns, required_columns},
    },
    loader::load_page,
    prepare::{
        Prepared, SourceMode, canonical_csv, prepare, read_mapping, read_source, suggest_mapping,
        template_csv,
    },
    state::{
        ImportForm, MappingRow, MappingStep, PreviewStep, Step, TemplateRow, TemplateStep,
    },
    ui,
};

/// How many prepared rows the preview shows.
const PREVIEW_ROWS: usize = 20;

/// The table an import writes into, as the server currently declares it.
///
/// Loaded again at every step rather than carried in the form. The destination
/// list is what makes a mapping mean anything, so it comes from the table each
/// time: a column dropped or renamed while the form sat open turns into a
/// refusal on the next click instead of a value written somewhere else.
struct Destination {
    table_name: String,
    /// The columns a mapping may point at.
    columns: Vec<String>,
    /// Of those, the ones declared `NOT NULL`.
    required: Vec<String>,
    types: HashMap<String, String>,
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

/// POST /admin/import/prepare — the second step: the mapping table for a file,
/// or the column chooser for a template.
///
/// Also where the template's move buttons land, because reordering is a change
/// to the same step rather than a step of its own.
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
    let mode = match form.mode(locale) {
        Ok(mode) => mode,
        Err(message) => return reject(&headers, message),
    };

    let step = match mode {
        SourceMode::Template => template_step(&form, &destination),
        SourceMode::Header | SourceMode::Data => {
            let source = match read_source(locale, &form.csv_data, mode) {
                Ok(source) => source,
                Err(message) => return reject(&headers, message),
            };
            // A mapping that does not cover this file was built against a
            // different one — the user edited the CSV and came back. Start it
            // over rather than lining up positions that no longer correspond.
            let chosen = if form.mapping.len() == source.width {
                form.mapping.clone()
            } else {
                suggest_mapping(&source, &destination.columns)
            };
            let examples = source.examples();
            Step::Mapping(MappingStep {
                table_name: destination.table_name.clone(),
                columns: destination.columns.clone(),
                rows: (0..source.width)
                    .map(|position| MappingRow {
                        position: position + 1,
                        source_name: source.source_name(position),
                        example: examples.get(position).cloned().unwrap_or_default(),
                        target: chosen.get(position).cloned().unwrap_or_default(),
                    })
                    .collect(),
                source_rows: source.rows.len(),
                has_source_names: source.header.is_some(),
            })
        }
    };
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
    let (destination, prepared) = match prepared(state.clone(), &headers, &form).await {
        Ok(parts) => parts,
        Err(response) => return response,
    };

    let source_names = source_names(locale, &form);
    let step = Step::Preview(PreviewStep {
        table_name: destination.table_name.clone(),
        columns: prepared.columns.clone(),
        rows: prepared.preview_rows(PREVIEW_ROWS).to_vec(),
        hidden_rows: prepared.hidden_rows(PREVIEW_ROWS),
        source_rows: prepared.row_count(),
        ignored: prepared
            .ignored
            .iter()
            .map(|position| match source_names.get(position - 1) {
                Some(name) if !name.is_empty() => format!("{position} ({name})"),
                _ => position.to_string(),
            })
            .collect(),
        missing_required: destination
            .required
            .iter()
            .filter(|column| !prepared.columns.contains(column))
            .cloned()
            .collect(),
        omitted: prepared.omitted.clone(),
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
    let (destination, prepared) = match prepared(state.clone(), &headers, &form).await {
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
                    "row" => (index + 1) as i64,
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
    for chunk in converted.chunks(1_000) {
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
            Err(error) => return grpc_error(&headers, &error),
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
    let (destination, prepared) = match prepared(state, &headers, &form).await {
        Ok(parts) => parts,
        Err(response) => return response,
    };
    attachment(
        canonical_csv(&prepared),
        &format!("{}_prepared.csv", destination.table_name),
    )
}

/// POST /admin/import/template.csv — the chosen columns as a header row, and
/// nothing else.
pub(crate) async fn download_template(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ImportForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let locale = Locale::from_headers(&headers);
    let destination = match destination(state, &headers, &form).await {
        Ok(destination) => destination,
        Err(response) => return response,
    };
    let columns = match template_selection(locale, &form, &destination) {
        Ok(columns) => columns,
        Err(message) => return reject(&headers, message),
    };
    attachment(
        template_csv(&columns),
        &format!("{}_template.csv", destination.table_name),
    )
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

    let columns = importable_columns(&structure);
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
        required: required_columns(&structure),
        types: column_types(&structure),
        columns,
    })
}

/// The prepared import: the source read as the user said it is laid out, the
/// mapping checked against the table as it stands, and the two applied.
///
/// Shared by preview, download and import so that all three are the same file
/// — looking at it and importing it cannot disagree about what it contains.
async fn prepared(
    state: AppState,
    headers: &HeaderMap,
    form: &ImportForm,
) -> Result<(Destination, Prepared), Response> {
    let locale = Locale::from_headers(headers);
    let destination = destination(state, headers, form).await?;
    let mode = form.mode(locale).map_err(|message| reject(headers, message))?;
    if !mode.reads_a_file() {
        return Err(reject(
            headers,
            tr!(locale, "import-err-template-has-no-source"),
        ));
    }
    let source = read_source(locale, &form.csv_data, mode)
        .map_err(|message| reject(headers, message))?;
    let mapping = read_mapping(locale, &form.mapping, source.width, &destination.columns)
        .map_err(|message| reject(headers, message))?;
    let prepared = prepare(&mapping, &source, &destination.columns);
    Ok((destination, prepared))
}

/// The column chooser, with the arrangement the form carries and whatever move
/// button was pressed applied to it.
fn template_step(form: &ImportForm, destination: &Destination) -> Step {
    let mut order = arranged_columns(form, destination);
    if let (Some(action), Some(index)) = (form.action.as_deref(), form.index) {
        let swap_with = match action {
            "up" if index > 0 => Some(index - 1),
            "down" if index + 1 < order.len() => Some(index + 1),
            _ => None,
        };
        if let Some(other) = swap_with {
            order.swap(index, other);
        }
    }

    let chosen = order
        .iter()
        .filter(|column| form.template_columns.contains(column))
        .cloned()
        .collect::<Vec<_>>();
    let last = order.len().saturating_sub(1);
    Step::Template(TemplateStep {
        table_name: destination.table_name.clone(),
        rows: order
            .iter()
            .enumerate()
            .map(|(index, name)| TemplateRow {
                index,
                chosen: form.template_columns.contains(name),
                required: destination.required.contains(name),
                name: name.clone(),
                first: index == 0,
                last: index == last,
            })
            .collect(),
        header: if chosen.is_empty() {
            String::new()
        } else {
            template_csv(&chosen)
        },
        chosen: chosen.len(),
    })
}

/// The destination columns in the order the template step has them arranged.
///
/// The table's own order until the user moves something, and thereafter what
/// the form carries — minus anything the table no longer has, plus anything it
/// has gained, so a table changed mid-arrangement neither drops a column from
/// the chooser nor offers one that is gone.
fn arranged_columns(form: &ImportForm, destination: &Destination) -> Vec<String> {
    let mut order = form
        .template_order
        .iter()
        .filter(|column| destination.columns.contains(column))
        .cloned()
        .collect::<Vec<_>>();
    order.dedup();
    for column in &destination.columns {
        if !order.contains(column) {
            order.push(column.clone());
        }
    }
    order
}

/// The template's columns, in the arranged order, checked for being answered.
fn template_selection(
    locale: Locale,
    form: &ImportForm,
    destination: &Destination,
) -> Result<Vec<String>, String> {
    let chosen = arranged_columns(form, destination)
        .into_iter()
        .filter(|column| form.template_columns.contains(column))
        .collect::<Vec<_>>();
    if chosen.is_empty() {
        return Err(tr!(locale, "import-err-template-empty"));
    }
    Ok(chosen)
}

/// The source's own names for its positions, for labelling the ignored ones in
/// the summary. Best effort: a source that cannot be read at all has already
/// been refused elsewhere.
fn source_names(locale: Locale, form: &ImportForm) -> Vec<String> {
    form.mode(locale)
        .ok()
        .filter(|mode| *mode == SourceMode::Header)
        .and_then(|mode| read_source(locale, &form.csv_data, mode).ok())
        .and_then(|source| source.header)
        .unwrap_or_default()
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

fn attachment(csv: String, filename: &str) -> Response {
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

/// Something this crate refused before any of it reached the backend: an
/// unknown scope, a mapping that does not fit the file, a cell no type accepts.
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

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn destination() -> Destination {
        Destination {
            table_name: "customers".to_string(),
            columns: strings(&["name", "company_number", "active"]),
            required: strings(&["name"]),
            types: HashMap::new(),
        }
    }

    fn template_rows(step: &Step) -> Vec<(String, bool)> {
        match step {
            Step::Template(step) => step
                .rows
                .iter()
                .map(|row| (row.name.clone(), row.chosen))
                .collect(),
            _ => panic!("not the template step"),
        }
    }

    /// The chooser starts in the table's own order, with nothing ticked.
    #[test]
    fn the_template_starts_in_table_order() {
        let step = template_step(&ImportForm::default(), &destination());
        assert_eq!(
            template_rows(&step),
            vec![
                ("name".to_string(), false),
                ("company_number".to_string(), false),
                ("active".to_string(), false),
            ]
        );
    }

    /// Moving a row rearranges the chooser, and the generated header follows
    /// the arrangement rather than the table.
    #[test]
    fn moving_a_row_rearranges_the_generated_header() {
        let form = ImportForm {
            template_order: strings(&["name", "company_number", "active"]),
            template_columns: strings(&["name", "active"]),
            action: Some("down".to_string()),
            index: Some(0),
            ..ImportForm::default()
        };
        let step = template_step(&form, &destination());
        assert_eq!(
            template_rows(&step)
                .into_iter()
                .map(|(name, _)| name)
                .collect::<Vec<_>>(),
            strings(&["company_number", "name", "active"])
        );
        match step {
            Step::Template(step) => {
                assert_eq!(step.header, "\"name\",\"active\"\n");
                assert_eq!(step.chosen, 2);
            }
            _ => panic!("not the template step"),
        }
    }

    /// A move off either end does nothing rather than wrapping around.
    #[test]
    fn a_move_past_the_end_is_ignored() {
        for (action, index) in [("up", 0), ("down", 2)] {
            let form = ImportForm {
                template_order: strings(&["name", "company_number", "active"]),
                action: Some(action.to_string()),
                index: Some(index),
                ..ImportForm::default()
            };
            assert_eq!(
                template_rows(&template_step(&form, &destination()))
                    .into_iter()
                    .map(|(name, _)| name)
                    .collect::<Vec<_>>(),
                strings(&["name", "company_number", "active"])
            );
        }
    }

    /// A table changed while the chooser was open: the column it lost leaves
    /// the arrangement, and the one it gained joins the end of it.
    #[test]
    fn the_arrangement_follows_the_table_it_is_for() {
        let form = ImportForm {
            template_order: strings(&["active", "gone", "name"]),
            ..ImportForm::default()
        };
        assert_eq!(
            arranged_columns(&form, &destination()),
            strings(&["active", "name", "company_number"])
        );
    }

    /// Generating a template with nothing ticked is refused rather than
    /// producing an empty header.
    #[test]
    fn a_template_needs_at_least_one_column() {
        assert!(
            template_selection(Locale::default(), &ImportForm::default(), &destination()).is_err()
        );
    }

    /// The ignored positions are labelled with the source's own names when the
    /// file gave any, which is what makes the summary readable.
    #[test]
    fn a_header_files_names_are_read_back_for_the_summary() {
        let form = ImportForm {
            source_mode: "header".to_string(),
            csv_data: "\"Company\",\"Internal note\"\n\"Acme\",\"old\"\n".to_string(),
            ..ImportForm::default()
        };
        assert_eq!(
            source_names(Locale::default(), &form),
            strings(&["Company", "Internal note"])
        );

        // A data-only file has none, and the summary falls back to positions.
        let form = ImportForm {
            source_mode: "data".to_string(),
            ..form
        };
        assert!(source_names(Locale::default(), &form).is_empty());
    }
}

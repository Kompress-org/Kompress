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
        csv::{parse_csv, write_record},
        loader::LoadError,
        schema::{
            all_columns, column_types, csv_value, exportable_columns, folded_column_lookup,
            is_importable_system_column, is_system_column,
        },
    },
    loader::load_page,
    state::ImportForm,
    ui,
};

struct ImportTable {
    name: String,
    types: HashMap<String, String>,
    /// The columns an import may write, matched exactly. A header is an
    /// identifier the file states, not something to be interpreted: it either
    /// is the column's name or it is not.
    columns: HashSet<String>,
    /// The same columns keyed by their lowercased name. Never used to accept a
    /// header — only to tell the user that the header they wrote is one
    /// "Normalize headers" would turn into a real column.
    by_folded_name: HashMap<String, String>,
}

impl ImportTable {
    /// `columns` are the ones a header may name; `known` is every column a row
    /// can arrive with, the system ones included, which is what the hint in a
    /// refusal is drawn from — a file written `ID` should be told about `id`
    /// rather than told that no such column exists.
    fn new(
        name: String,
        columns: Vec<String>,
        known: Vec<String>,
        types: HashMap<String, String>,
    ) -> Self {
        Self {
            name,
            types,
            by_folded_name: folded_column_lookup(&known),
            columns: columns.into_iter().collect(),
        }
    }

    fn has_column(&self, header: &str) -> bool {
        self.columns.contains(header)
    }

    /// The column a header would name once its spacing and capitalisation were
    /// normalized, for the error message that offers to do exactly that.
    fn near_match(&self, header: &str) -> Option<&str> {
        self.by_folded_name
            .get(&header.trim().to_lowercase())
            .map(String::as_str)
    }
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
        tables.push(ImportTable::new(
            table_name.clone(),
            exportable_columns(&structure),
            all_columns(&structure),
            column_types(&structure),
        ));
    }

    let file_has_system_columns = form.import_system_columns();
    let system_columns_in_file = system_columns_of(&columns);
    if let Err(message) = check_system_columns(
        Locale::from_headers(&headers),
        file_has_system_columns,
        &system_columns_in_file,
    ) {
        return reject(&headers, message);
    }
    let server_assigned = server_assigned_of(&system_columns_in_file);
    let mut inserted = 0usize;
    for table in &tables {
        let belongs_to_table = |index: usize| {
            table_headers.as_ref().map_or(table_names.len() == 1, |headers| {
                headers.get(index).is_some_and(|name| name == &table.name)
            })
        };
        let positions = columns
            .iter()
            .enumerate()
            .filter(|(index, column)| {
                belongs_to_table(*index)
                    && (table.has_column(column)
                        || (file_has_system_columns && is_importable_system_column(column)))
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
            let belongs = belongs_to_table(index);
            if belongs && is_system_column(column) {
                continue;
            }
            if belongs && !table.has_column(column) {
                // A header that is only a normalization away from a real column
                // says so, instead of accusing a name the user can see in the
                // table of not existing.
                let message = match table.near_match(column) {
                    Some(near) => tr!(
                        Locale::from_headers(&headers),
                        "import-err-column-near-match",
                        "header" => column.clone(),
                        "column" => near.to_string(),
                        "table" => table.name.clone(),
                    ),
                    None => tr!(
                        Locale::from_headers(&headers),
                        "import-err-column-not-importable",
                        "column" => column.clone(),
                        "table" => table.name.clone(),
                    ),
                };
                return reject(&headers, message);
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
        &server_assigned,
    ))
    .into_response()
}

/// The system columns a header row carries, in one order regardless of the
/// order they appear in.
fn system_columns_of(columns: &[String]) -> Vec<String> {
    let mut found = columns
        .iter()
        .filter(|column| is_system_column(column))
        .cloned()
        .collect::<Vec<_>>();
    found.sort();
    found.dedup();
    found
}

/// The ones the server assigns and will not take from a client. `deleted` is
/// not among them: it is written from the file, which is what makes a ticked
/// import a copy of what was exported rather than a fresh set of live rows.
fn server_assigned_of(system_columns: &[String]) -> Vec<String> {
    system_columns
        .iter()
        .filter(|column| !is_importable_system_column(column))
        .cloned()
        .collect()
}

/// The checkbox says what kind of file this is, and the file has to agree.
///
/// Unticked means plain data, so a server-managed column in it is a mismatch
/// said out loud rather than dropped on the user's behalf. Ticked means an
/// export taken with the system columns in it, which loads as it stands.
fn check_system_columns(
    locale: Locale,
    file_has_system_columns: bool,
    system_columns: &[String],
) -> Result<(), String> {
    if !file_has_system_columns && !system_columns.is_empty() {
        return Err(tr!(
            locale,
            "import-err-system-columns-present",
            "columns" => system_columns.join(", "),
        ));
    }
    Ok(())
}

/// A header cell is an identifier the file states, so it is checked rather
/// than tidied: a name with spaces around it is a different name, and the file
/// is refused with the cell quoted so the difference is visible. "Normalize
/// headers" is how a user asks for the tidying, and it rewrites the CSV in
/// front of them instead of happening in here.
fn reject_padded_headers(locale: Locale, row: &[String]) -> Result<(), String> {
    match row.iter().find(|cell| cell.trim() != cell.as_str()) {
        Some(cell) => Err(tr!(
            locale,
            "import-err-header-padded",
            "header" => cell.clone(),
            "trimmed" => cell.trim().to_string(),
        )),
        None => Ok(()),
    }
}

/// Two headers naming the same column of the same table make the file
/// ambiguous: whichever one is read second decides the value, silently. In a
/// multi-table file the pair is (table, column), since two tables may each have
/// a `name` column.
fn reject_duplicate_headers(
    locale: Locale,
    table_headers: Option<&[String]>,
    columns: &[String],
) -> Result<(), String> {
    let mut seen = HashSet::new();
    for (index, column) in columns.iter().enumerate() {
        let table = table_headers.and_then(|headers| headers.get(index)).cloned();
        if !seen.insert((table.clone(), column.clone())) {
            return Err(tr!(
                locale,
                "import-err-duplicate-header",
                "header" => column.clone(),
                "table" => table.unwrap_or_default(),
            ));
        }
    }
    Ok(())
}

/// POST /admin/import/normalize — rewrites the header rows and hands the CSV
/// back for the user to look at. Nothing is imported.
///
/// This is the one place allowed to change what the user pasted, and it is
/// explicit: the button says what it does, the result goes back into the
/// textarea, and the import that follows reads that text as strictly as it
/// reads any other. A header keeps its own spelling unless it matches a column
/// exactly once the spacing and capitalisation are taken out, so nothing is
/// renamed on a guess.
pub(crate) async fn normalize_headers(
    State(state): State<AppState>,
    headers: HeaderMap,
    Form(form): Form<ImportForm>,
) -> Response {
    if let Some(rejection) = reject_cross_site(&headers) {
        return rejection;
    }
    let locale = Locale::from_headers(&headers);
    let (profile_name, table_names) = match form.targets(locale) {
        Ok(targets) => targets,
        Err(message) => return reject(&headers, message),
    };
    let mut rows = match parse_csv(locale, &form.csv_data) {
        Ok(rows) => rows,
        Err(message) => return reject(&headers, message),
    };

    // The columns of every selected table, so a header can be rewritten into
    // the spelling the table actually declares.
    let mut lookups = Vec::new();
    for table_name in &table_names {
        let request = GetTableStructureRequest {
            profile_name: profile_name.clone(),
            table_names: vec![table_name.clone()],
        };
        let mut structures = state.structures.clone();
        let structure = match structures
            .get_table_structure(match authenticated_request(&headers, request) {
                Ok(request) => request,
                Err(_) => return Redirect::to("/login").into_response(),
            })
            .await
        {
            Ok(response) => response.into_inner().table_structures.remove(table_name),
            Err(error) => return grpc_error(&headers, &error),
        };
        let Some(structure) = structure else {
            return unavailable(&headers, tr!(locale, "import-err-missing-structure"));
        };
        // Every column a row can arrive with, the system ones included: a file
        // exported with them has `ID` and `Row_Revision` headers to normalize
        // too, and leaving those to fall through would send the user back to a
        // strict refusal the button was supposed to settle.
        lookups.push((
            table_name.clone(),
            folded_column_lookup(&all_columns(&structure)),
        ));
    }

    let multi_table = table_names.len() > 1;
    let table_row = multi_table.then(|| rows.first().cloned()).flatten();
    if multi_table && rows.len() < 2 {
        return reject(&headers, tr!(locale, "import-err-multi-headers"));
    }
    let column_row_index = usize::from(multi_table);

    // The table-name row first: a column header is looked up in the table its
    // own cell names, so that row has to be settled before the other one.
    let table_row = table_row.map(|row| {
        row.iter()
            .map(|cell| normalized_name(cell, table_names.iter().map(String::as_str)))
            .collect::<Vec<_>>()
    });
    if let Some(row) = table_row.clone() {
        rows[0] = row;
    }
    if let Some(columns) = rows.get(column_row_index).cloned() {
        rows[column_row_index] = columns
            .iter()
            .enumerate()
            .map(|(index, cell)| {
                let table = table_row
                    .as_ref()
                    .and_then(|row| row.get(index))
                    .cloned()
                    .unwrap_or_else(|| table_names.first().cloned().unwrap_or_default());
                lookups
                    .iter()
                    .find(|(name, _)| name == &table)
                    .and_then(|(_, lookup)| lookup.get(&cell.trim().to_lowercase()))
                    .cloned()
                    .unwrap_or_else(|| cell.trim().to_string())
            })
            .collect();
    }

    let mut csv = String::new();
    for row in &rows {
        write_record(&mut csv, row);
    }
    let changed = csv != form.csv_data;
    let page = match load_page(
        state,
        &headers,
        ImportForm {
            csv_data: csv,
            ..form
        },
        None,
    )
    .await
    {
        Ok(page) => page,
        Err(error) => return load_error(&headers, error),
    };
    Html(ui::render_normalized(&page, changed)).into_response()
}

/// A cell rewritten to the one candidate it matches once spacing and
/// capitalisation are set aside, or trimmed and left alone when it matches none.
fn normalized_name<'a>(cell: &str, candidates: impl Iterator<Item = &'a str>) -> String {
    let folded = cell.trim().to_lowercase();
    candidates
        .filter(|candidate| candidate.to_lowercase() == folded)
        .map(str::to_string)
        .next()
        .unwrap_or_else(|| cell.trim().to_string())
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
        reject_padded_headers(locale, &table_headers)?;
        if table_headers.iter().any(|name| !tables.contains(name)) {
            return Err(tr!(locale, "import-err-first-row"));
        }
        let columns = rows[1].clone();
        reject_padded_headers(locale, &columns)?;
        if columns.len() != table_headers.len() {
            return Err(tr!(locale, "import-err-header-lengths"));
        }
        reject_duplicate_headers(locale, Some(&table_headers), &columns)?;
        validate_width(locale, &rows[2..], columns.len())?;
        Ok((Some(table_headers), columns, rows[2..].to_vec()))
    } else {
        let columns = rows[0].clone();
        reject_padded_headers(locale, &columns)?;
        reject_duplicate_headers(locale, None, &columns)?;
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

    fn table(columns: &[&str]) -> ImportTable {
        let columns: Vec<String> = columns.iter().map(|column| column.to_string()).collect();
        ImportTable::new(
            "invoice".to_string(),
            columns.clone(),
            columns,
            HashMap::new(),
        )
    }

    /// The byte-order mark is encoding metadata, so decoding consumes it and
    /// the first header is the name the user typed. Everything else about the
    /// header is left exactly as it arrived.
    #[test]
    fn the_byte_order_mark_is_decoded_away_and_nothing_else_is() {
        let rows = parse_csv(
            Locale::default(),
            "\u{feff}\"label\",\"amount\"\n\"Acme\",\"10\"\n",
        )
        .unwrap();
        assert_eq!(rows[0], vec!["label", "amount"]);

        let rows = parse_csv(
            Locale::default(),
            "\"LABEL\",\" amount \"\n\"Acme\",\"10\"\n",
        )
        .unwrap();
        assert_eq!(rows[0], vec!["LABEL", " amount "]);
    }

    /// A padded header is a different name, and the file says so. It is
    /// refused with the cell quoted, because the difference between `amount`
    /// and ` amount` is invisible everywhere else.
    #[test]
    fn a_padded_header_is_refused_and_the_message_shows_the_cell() {
        let rows = vec![
            vec!["label".to_string(), " amount".to_string()],
            vec!["Acme".to_string(), "10".to_string()],
        ];
        let error = split_headers(Locale::default(), rows, &["invoice".to_string()])
            .expect_err("a padded header is not the column's name");
        assert!(error.contains(" amount"), "{error}");
    }

    /// Two headers naming one column let the second silently win. The file is
    /// refused instead.
    #[test]
    fn a_repeated_header_is_refused() {
        let rows = vec![
            vec!["label".to_string(), "label".to_string()],
            vec!["Acme".to_string(), "Other".to_string()],
        ];
        let error = split_headers(Locale::default(), rows, &["invoice".to_string()])
            .expect_err("one column cannot be given twice");
        assert!(error.contains("label"), "{error}");

        // Two tables may each have their own `name`, so the pair is what has
        // to be unique.
        let rows = vec![
            vec!["invoice".to_string(), "customer".to_string()],
            vec!["name".to_string(), "name".to_string()],
            vec!["I-1".to_string(), "Acme".to_string()],
        ];
        let targets = vec!["invoice".to_string(), "customer".to_string()];
        assert!(split_headers(Locale::default(), rows, &targets).is_ok());
    }

    /// Matching stays exact. The folded lookup exists only so the refusal can
    /// name the column the header nearly is, and point at the button that
    /// would rewrite it.
    #[test]
    fn a_near_miss_is_refused_but_recognised() {
        let table = table(&["label", "amount"]);

        assert!(table.has_column("label"));
        assert!(!table.has_column("LABEL"));
        assert!(!table.has_column(" label"));

        assert_eq!(table.near_match("LABEL"), Some("label"));
        assert_eq!(table.near_match(" amount "), Some("amount"));
        assert_eq!(table.near_match("total"), None);
    }

    /// A table-header row names tables exactly too, padding included.
    #[test]
    fn the_table_header_row_is_checked_as_strictly_as_the_columns() {
        let targets = vec!["invoice".to_string(), "customer".to_string()];

        let rows = vec![
            vec![" invoice".to_string(), "customer".to_string()],
            vec!["number".to_string(), "name".to_string()],
            vec!["I-1".to_string(), "Acme".to_string()],
        ];
        assert!(split_headers(Locale::default(), rows, &targets).is_err());

        let rows = vec![
            vec!["Invoice".to_string(), "customer".to_string()],
            vec!["number".to_string(), "name".to_string()],
            vec!["I-1".to_string(), "Acme".to_string()],
        ];
        assert!(split_headers(Locale::default(), rows, &targets).is_err());
    }

    /// Which system columns the checkbox can actually deliver. `deleted` is
    /// the one an insert takes; the rest are the database's, so ticking the box
    /// on a file carrying them is an error rather than a silent drop. Mirrors
    /// `server/src/tables_data/operations/post_table_data.rs`.
    #[test]
    fn only_deleted_can_be_imported_of_the_system_columns() {
        assert!(is_importable_system_column("deleted"));
        for column in ["id", "row_revision", "created_at"] {
            assert!(is_system_column(column), "{column}");
            assert!(!is_importable_system_column(column), "{column}");
        }
        // And it is a system column, so the unticked box still leaves it to
        // the server rather than treating it as a user column.
        assert!(is_system_column("deleted"));
    }

    /// The checkbox and the file have to agree, and the refusal names what is
    /// in the file so it can be removed or the box ticked.
    #[test]
    fn a_plain_import_refuses_a_file_that_carries_system_columns() {
        let columns = vec![
            "id".to_string(),
            "label".to_string(),
            "deleted".to_string(),
            "id".to_string(),
        ];
        let found = system_columns_of(&columns);
        assert_eq!(found, vec!["deleted".to_string(), "id".to_string()]);

        let error = check_system_columns(Locale::default(), false, &found)
            .expect_err("a plain file may not carry system columns");
        assert!(error.contains("deleted") && error.contains("id"), "{error}");

        // Ticked, the same file is exactly what was asked for.
        assert!(check_system_columns(Locale::default(), true, &found).is_ok());
        // And a file without them is fine either way.
        assert!(system_columns_of(&["label".to_string()]).is_empty());
        assert!(check_system_columns(Locale::default(), false, &[]).is_ok());
    }

    /// `deleted` is written from the file, so it is not among the columns the
    /// result reports as the server's.
    #[test]
    fn only_the_columns_the_server_assigns_are_reported() {
        let found = system_columns_of(&[
            "deleted".to_string(),
            "id".to_string(),
            "row_revision".to_string(),
            "created_at".to_string(),
        ]);
        assert_eq!(
            server_assigned_of(&found),
            vec![
                "created_at".to_string(),
                "id".to_string(),
                "row_revision".to_string()
            ]
        );
    }

    /// The normalizer rewrites a cell only when exactly one candidate matches
    /// it once spacing and capitalisation are set aside.
    #[test]
    fn normalizing_rewrites_a_recognised_name_and_leaves_the_rest_alone() {
        let tables = ["invoice", "customer"];
        assert_eq!(normalized_name(" Invoice ", tables.into_iter()), "invoice");
        assert_eq!(normalized_name("orders", tables.into_iter()), "orders");
        // An unknown name still loses its padding, so the strict import that
        // follows complains about the name rather than the spaces.
        assert_eq!(normalized_name("  orders ", tables.into_iter()), "orders");
    }
}

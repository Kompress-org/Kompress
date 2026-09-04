//! Turning the uploaded file plus the user's mapping into the one CSV the
//! import understands.
//!
//! The first row names the CSV columns and every later row is data. The names
//! are displayed as draggable sources; what decides where values land is the
//! mapping: destination column `a` takes source position 3.
//!
//! Positions, not names, all the way through. A file may perfectly well have
//! two columns called `name`; the page shows them as `name — position 1` and
//! `name — position 2`, and what it stores is 1 and 2.
//!
//! The output is the canonical form: fully quoted CSV whose header names real
//! destination columns. From there the import is the strict one it always was —
//! types, validations, scripts, links and permissions are all the server's.

use std::collections::{HashMap, HashSet};

use crate::{i18n::Locale, tr};

use super::{
    super::common::{
        csv::{parse_csv, write_record},
        schema::is_system_column,
    },
    state::DateFormat,
};

/// The uploaded file: its header, and its data.
#[derive(Debug)]
pub(crate) struct Source {
    /// The names the file gives its own columns. Shown to the user so they can
    /// recognise the file; never matched against anything.
    pub header: Vec<String>,
    pub rows: Vec<Vec<String>>,
}

impl Source {
    /// How many positions the file has. Every row has exactly these, which is
    /// what makes "position 3" mean one thing.
    pub(crate) fn width(&self) -> usize {
        self.header.len()
    }

    /// The name the file gives position `index`, empty when it gave none.
    pub(crate) fn name(&self, index: usize) -> &str {
        self.header.get(index).map(String::as_str).unwrap_or_default()
    }

    /// What the first data row holds at `index`. An example is the fastest way
    /// to tell which column of a file you are looking at.
    pub(crate) fn example(&self, index: usize) -> &str {
        self.rows
            .first()
            .and_then(|row| row.get(index))
            .map(String::as_str)
            .unwrap_or_default()
    }
}

/// Reads the uploaded text: header row, then at least one data row, every row
/// the same width.
pub(crate) fn read_source(locale: Locale, csv: &str) -> Result<Source, String> {
    let mut rows = parse_csv(locale, csv)?;
    if rows.len() < 2 {
        return Err(tr!(locale, "import-err-no-data-rows"));
    }
    let header = rows.remove(0);
    if header.is_empty() {
        return Err(tr!(locale, "import-err-empty"));
    }
    // Positions only mean anything if every row has the same ones. A short row
    // would otherwise shift every value after the gap into the wrong column.
    if let Some(row) = rows.iter().find(|row| row.len() != header.len()) {
        return Err(tr!(
            locale,
            "import-err-row-width",
            "expected" => header.len() as i64,
            "found" => row.len() as i64,
        ));
    }
    Ok(Source { header, rows })
}

/// One destination column, and the source position its values come from.
#[derive(Debug, Eq, PartialEq)]
pub(crate) struct Assignment {
    /// The destination's current name, which is what the prepared header says.
    pub column: String,
    /// Index into a source row, from 0. The page numbers positions from 1.
    pub source: usize,
}

/// Checks the mapping the user built and reduces it to the assignments that
/// actually write something.
///
/// `chosen` is one entry per writable destination column, in the order the
/// mapping step rendered them, `None` meaning "do not import". A destination
/// cannot appear twice because it only ever has one row, so what is left to
/// check is the source side.
pub(crate) fn read_mapping(
    locale: Locale,
    chosen: &[(String, Option<usize>)],
    source: &Source,
) -> Result<Vec<Assignment>, String> {
    let mut used_sources = HashSet::new();
    let mut used_destinations = HashSet::new();
    let mut assignments = Vec::new();
    for (column, position) in chosen {
        if !used_destinations.insert(column.as_str()) {
            return Err(tr!(
                locale,
                "import-err-destination-used-twice",
                "column" => column.clone(),
            ));
        }
        let Some(index) = position else { continue };
        // A position the file does not have — the CSV was edited after the
        // mapping was built, or the form was tampered with.
        if *index >= source.width() {
            return Err(tr!(
                locale,
                "import-err-source-position-missing",
                "position" => (*index + 1) as i64,
                "column" => column.clone(),
                "positions" => source.width() as i64,
            ));
        }
        // One source column feeding two destinations is more often a misclick
        // than an intention, and the page stops offering a position once it is
        // taken. Saying so beats copying a value into two columns quietly.
        if !used_sources.insert(*index) {
            return Err(tr!(
                locale,
                "import-err-source-used-twice",
                "position" => (*index + 1) as i64,
                "name" => source.name(*index).to_string(),
            ));
        }
        assignments.push(Assignment {
            column: column.clone(),
            source: *index,
        });
    }
    if assignments.is_empty() {
        return Err(tr!(locale, "import-err-mapping-empty"));
    }
    Ok(assignments)
}

/// The canonical import, and what it leaves behind.
pub(crate) struct Prepared {
    /// The destination header, in the order the mapping step lists the columns.
    pub columns: Vec<String>,
    /// Data rows aligned to `columns`: mapped values plus empty normal form
    /// fields for destinations with no mapping.
    pub rows: Vec<Vec<String>>,
    /// The source positions no destination takes, from 1.
    pub ignored: Vec<usize>,
    /// Destination columns with no source mapping. They are included with an
    /// empty value, which the importer converts to NULL just like an empty
    /// field in the normal client form.
    pub empty: Vec<String>,
}

impl Prepared {
    pub(crate) fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// The first `limit` rows. A preview is for recognising your own data, and
    /// nobody recognises it on row 40 000.
    pub(crate) fn preview_rows(&self, limit: usize) -> &[Vec<String>] {
        &self.rows[..self.rows.len().min(limit)]
    }

    pub(crate) fn hidden_rows(&self, limit: usize) -> usize {
        self.rows.len().saturating_sub(limit)
    }
}

/// Applies the mapping: the values that were asked for, under the names they
/// were asked for.
///
/// `writable` contains every writable destination plus any mapped projection
/// verification. Normal form fields are always included: an unmapped one
/// becomes NULL, exactly as when the user leaves that field empty in the
/// client form. An unmapped system column is omitted so its server-owned
/// default still applies (`deleted = false`).
pub(crate) fn prepare(
    assignments: &[Assignment],
    source: &Source,
    writable: &[String],
) -> Prepared {
    let sources_by_column = assignments
        .iter()
        .map(|assignment| (assignment.column.as_str(), assignment.source))
        .collect::<HashMap<_, _>>();
    let columns = writable
        .iter()
        .filter(|column| {
            !is_system_column(column) || sources_by_column.contains_key(column.as_str())
        })
        .cloned()
        .collect::<Vec<_>>();
    let rows = source
        .rows
        .iter()
        .map(|row| {
            columns
                .iter()
                .map(|column| {
                    sources_by_column
                        .get(column.as_str())
                        .and_then(|position| row.get(*position))
                        .cloned()
                        .unwrap_or_default()
                })
                .collect()
        })
        .collect();
    let taken = assignments
        .iter()
        .map(|assignment| assignment.source)
        .collect::<HashSet<_>>();

    Prepared {
        ignored: (0..source.width())
            .filter(|index| !taken.contains(index))
            .map(|index| index + 1)
            .collect(),
        empty: columns
            .iter()
            .filter(|column| !sources_by_column.contains_key(column.as_str()))
            .cloned()
            .collect(),
        columns,
        rows,
    }
}

/// Parses source DATE cells using the order selected for this import and
/// rewrites them to Jiff's canonical `YYYY-MM-DD` representation.
///
/// Doing this on the prepared data keeps the preview, downloaded CSV and bulk
/// request identical. A downloaded prepared file can consequently be imported
/// later using the default order without carrying hidden page state with it.
pub(crate) fn normalize_dates(
    locale: Locale,
    prepared: &mut Prepared,
    column_types: &HashMap<String, String>,
    date_format: DateFormat,
) -> Result<(), String> {
    let date_columns = prepared
        .columns
        .iter()
        .enumerate()
        .filter(|(_, column)| {
            column_types
                .get(*column)
                .is_some_and(|data_type| data_type.eq_ignore_ascii_case("DATE"))
        })
        .map(|(index, column)| (index, column.clone()))
        .collect::<Vec<_>>();

    for (row_index, row) in prepared.rows.iter_mut().enumerate() {
        for (column_index, column) in &date_columns {
            let Some(value) = row.get_mut(*column_index) else {
                continue;
            };
            let raw = value.trim();
            if raw.is_empty() {
                continue;
            }
            let date = jiff::civil::Date::strptime(date_format.pattern(), raw).map_err(|_| {
                tr!(
                    locale,
                    "import-err-bad-date",
                    "value" => raw.to_string(),
                    "column" => column.clone(),
                    "row" => (row_index + 2) as i64,
                    "format" => date_format.value().to_string(),
                )
            })?;
            *value = date.to_string();
        }
    }
    Ok(())
}

/// The prepared import as text: exactly what the importer reads, and exactly
/// what "Download prepared CSV" hands over, so inspecting the file and
/// importing it cannot disagree.
pub(crate) fn canonical_csv(prepared: &Prepared) -> String {
    let mut csv = String::new();
    write_record(&mut csv, &prepared.columns);
    for row in &prepared.rows {
        write_record(&mut csv, row);
    }
    csv
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    /// The worked example: six source columns, three of them wanted.
    fn example() -> Source {
        read_source(
            Locale::default(),
            "\"1\",\"1b\",\"hl\",\"he\",\"s\",\"aa\"\n\
             \"x1\",\"x2\",\"value-a\",\"value-b\",\"value-c\",\"unused\"\n\
             \"y1\",\"y2\",\"other-a\",\"other-b\",\"other-c\",\"unused\"\n",
        )
        .unwrap()
    }

    #[test]
    fn the_first_row_is_the_header_and_the_rest_is_data() {
        let source = example();
        assert_eq!(source.width(), 6);
        assert_eq!(source.rows.len(), 2);
        assert_eq!(source.name(2), "hl");
        assert_eq!(source.example(2), "value-a");
    }

    /// A header with nothing under it is not an import, and says so rather than
    /// preparing an empty one.
    #[test]
    fn a_header_with_nothing_under_it_is_refused() {
        assert!(read_source(Locale::default(), "\"a\",\"b\"\n").is_err());
    }

    /// Positions only mean something if every row has the same ones.
    #[test]
    fn rows_of_a_different_width_than_the_header_are_refused() {
        let error = read_source(Locale::default(), "\"a\",\"b\"\n\"only-one\"\n")
            .expect_err("a short row shifts every value after it");
        assert!(error.contains('2') && error.contains('1'), "{error}");
    }

    /// The whole point, end to end: three destinations take three positions,
    /// the other three source columns go nowhere.
    #[test]
    fn mapped_values_land_and_unmapped_form_fields_are_empty() {
        let source = example();
        let writable = strings(&["a", "b", "c", "note"]);
        let assignments = read_mapping(
            Locale::default(),
            &[
                ("a".to_string(), Some(2)),
                ("b".to_string(), Some(3)),
                ("c".to_string(), Some(4)),
                ("note".to_string(), None),
            ],
            &source,
        )
        .unwrap();
        let prepared = prepare(&assignments, &source, &writable);

        assert_eq!(prepared.columns, strings(&["a", "b", "c", "note"]));
        assert_eq!(prepared.ignored, vec![1, 2, 6]);
        assert_eq!(prepared.empty, strings(&["note"]));
        assert_eq!(
            canonical_csv(&prepared),
            "\"a\",\"b\",\"c\",\"note\"\n\
             \"value-a\",\"value-b\",\"value-c\",\"\"\n\
             \"other-a\",\"other-b\",\"other-c\",\"\"\n"
        );
    }

    /// Destinations may take their values in any order, and out of order is the
    /// normal case — the prepared header follows the destination rows, and each
    /// row's values follow it.
    #[test]
    fn a_destination_may_take_any_position() {
        let source = example();
        let assignments = read_mapping(
            Locale::default(),
            &[
                ("a".to_string(), Some(5)),
                ("b".to_string(), None),
                ("c".to_string(), Some(0)),
            ],
            &source,
        )
        .unwrap();
        let prepared = prepare(&assignments, &source, &strings(&["a", "b", "c"]));

        assert_eq!(
            canonical_csv(&prepared),
            "\"a\",\"b\",\"c\"\n\"unused\",\"\",\"x1\"\n\"unused\",\"\",\"y1\"\n"
        );
        assert_eq!(prepared.empty, strings(&["b"]));
    }

    #[test]
    fn selected_four_digit_date_format_is_normalized_in_the_prepared_csv() {
        let mut prepared = Prepared {
            columns: strings(&["issued_on", "note"]),
            rows: vec![strings(&["18-08-2026", "keep me"])],
            ignored: Vec::new(),
            empty: Vec::new(),
        };
        let types = HashMap::from([
            ("issued_on".to_string(), "DATE".to_string()),
            ("note".to_string(), "TEXT".to_string()),
        ]);

        normalize_dates(
            Locale::English,
            &mut prepared,
            &types,
            DateFormat::DayMonthYearFourDigit,
        )
        .unwrap();

        assert_eq!(prepared.rows[0], strings(&["2026-08-18", "keep me"]));
        assert_eq!(
            canonical_csv(&prepared),
            "\"issued_on\",\"note\"\n\"2026-08-18\",\"keep me\"\n"
        );
    }

    #[test]
    fn both_two_digit_year_formats_are_normalized_by_jiff() {
        let types = HashMap::from([("issued_on".to_string(), "DATE".to_string())]);
        let mut year_first = Prepared {
            columns: strings(&["issued_on"]),
            rows: vec![strings(&["26-08-18"])],
            ignored: Vec::new(),
            empty: Vec::new(),
        };
        let mut day_first = Prepared {
            columns: strings(&["issued_on"]),
            rows: vec![strings(&["18-08-26"]), strings(&["01-01-69"])],
            ignored: Vec::new(),
            empty: Vec::new(),
        };

        normalize_dates(
            Locale::English,
            &mut year_first,
            &types,
            DateFormat::YearMonthDayTwoDigit,
        )
        .unwrap();
        normalize_dates(
            Locale::English,
            &mut day_first,
            &types,
            DateFormat::DayMonthYearTwoDigit,
        )
        .unwrap();

        assert_eq!(year_first.rows[0], strings(&["2026-08-18"]));
        assert_eq!(day_first.rows[0], strings(&["2026-08-18"]));
        assert_eq!(day_first.rows[1], strings(&["1969-01-01"]));
    }

    #[test]
    fn a_date_that_does_not_match_the_selected_format_is_refused() {
        let mut prepared = Prepared {
            columns: strings(&["issued_on"]),
            rows: vec![strings(&["2026-08-18"])],
            ignored: Vec::new(),
            empty: Vec::new(),
        };
        let types = HashMap::from([("issued_on".to_string(), "DATE".to_string())]);

        let error = normalize_dates(
            Locale::English,
            &mut prepared,
            &types,
            DateFormat::DayMonthYearFourDigit,
        )
        .unwrap_err();

        assert!(error.contains("2026-08-18"), "{error}");
        assert!(error.contains("issued_on"), "{error}");
        assert!(error.contains('2'), "{error}");
    }

    /// `deleted` is not a normal form field. When it is not mapped, leaving it
    /// out lets the server use the same FALSE default as an ordinary form post.
    #[test]
    fn an_unmapped_system_column_keeps_its_server_default() {
        let source = example();
        let assignments = read_mapping(
            Locale::default(),
            &[("a".to_string(), Some(2))],
            &source,
        )
        .unwrap();
        let prepared = prepare(
            &assignments,
            &source,
            &strings(&["deleted", "a", "note"]),
        );

        assert_eq!(prepared.columns, strings(&["a", "note"]));
        assert_eq!(prepared.empty, strings(&["note"]));
        assert_eq!(
            canonical_csv(&prepared),
            "\"a\",\"note\"\n\"value-a\",\"\"\n\"other-a\",\"\"\n"
        );
    }

    /// What is downloaded and what is imported are the same file. The import
    /// reads `Prepared` directly rather than its own text, so this is the check
    /// that the two cannot drift apart.
    #[test]
    fn the_downloaded_csv_parses_back_to_the_rows_that_get_imported() {
        let source = read_source(
            Locale::default(),
            "\"name\",\"note\"\n\"Acme, s.r.o.\",\"said \"\"yes\"\"\"\n",
        )
        .unwrap();
        let assignments = read_mapping(
            Locale::default(),
            &[("name".to_string(), Some(0)), ("note".to_string(), Some(1))],
            &source,
        )
        .unwrap();
        let prepared = prepare(&assignments, &source, &strings(&["name", "note"]));

        let reparsed = parse_csv(Locale::default(), &canonical_csv(&prepared)).unwrap();
        assert_eq!(reparsed[0], prepared.columns);
        assert_eq!(reparsed[1..], prepared.rows[..]);
    }

    /// A file may name two columns the same. Nothing here cares: the mapping is
    /// positions, and the two are 1 and 2.
    #[test]
    fn duplicate_source_names_are_not_ambiguous() {
        let source = read_source(
            Locale::default(),
            "\"name\",\"name\",\"status\"\n\"first\",\"second\",\"live\"\n",
        )
        .unwrap();
        let assignments = read_mapping(
            Locale::default(),
            &[("a".to_string(), Some(1)), ("b".to_string(), Some(0))],
            &source,
        )
        .unwrap();
        let prepared = prepare(&assignments, &source, &strings(&["a", "b"]));

        assert_eq!(prepared.rows, vec![strings(&["second", "first"])]);
    }

    /// One source column feeding two destinations is refused: the page stops
    /// offering a position once it is taken, so arriving here means something
    /// went wrong rather than that the user meant it.
    #[test]
    fn a_source_position_cannot_be_used_twice() {
        let source = example();
        let error = read_mapping(
            Locale::default(),
            &[("a".to_string(), Some(2)), ("b".to_string(), Some(2))],
            &source,
        )
        .expect_err("position 3 cannot fill both");
        assert!(error.contains("hl") && error.contains('3'), "{error}");
    }

    /// A modified form cannot name one destination twice. Without this check,
    /// the final HashMap would silently keep only the second value.
    #[test]
    fn a_destination_cannot_be_used_twice() {
        let source = example();
        let error = read_mapping(
            Locale::default(),
            &[("a".to_string(), Some(2)), ("a".to_string(), Some(3))],
            &source,
        )
        .expect_err("destination a cannot take both source positions");
        assert!(error.contains('a'), "{error}");
    }

    /// A position the file does not have is refused rather than read as blank.
    #[test]
    fn a_position_past_the_end_of_the_file_is_refused() {
        let source = example();
        let error = read_mapping(Locale::default(), &[("a".to_string(), Some(9))], &source)
            .expect_err("the file has six positions");
        assert!(error.contains("10") && error.contains('6'), "{error}");
    }

    /// Mapping nothing is not an import.
    #[test]
    fn a_mapping_that_writes_nothing_is_refused() {
        let source = example();
        assert!(
            read_mapping(
                Locale::default(),
                &[("a".to_string(), None), ("b".to_string(), None)],
                &source
            )
            .is_err()
        );
    }
}

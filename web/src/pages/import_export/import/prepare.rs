//! Turning what the user uploaded into the one CSV the import understands.
//!
//! Everything here is about *position*. A value lands in a column because the
//! user pointed position 3 at `active`, and for no other reason — not because
//! a source header spells something similar, not because the words look alike.
//! The source's own header, when it has one, is read out for orientation and
//! then thrown away.
//!
//! The output is the canonical form: fully quoted CSV whose header names real
//! destination columns, in the order the source presents them. From there the
//! import is the strict one it always was — types, validations, scripts, links
//! and permissions are all the server's, unchanged.

use std::collections::HashSet;

use crate::{i18n::Locale, tr};

use super::super::common::csv::{parse_csv, write_record};

/// How the uploaded text is laid out.
///
/// Always the user's answer, never inferred. A data row can hold words that
/// read exactly like column names — `"name","num"` is a perfectly good pair of
/// customer records — so deciding for them is how a real row gets silently
/// eaten as a header.
#[derive(Clone, Copy, Debug, Default, Eq, PartialEq)]
pub(crate) enum SourceMode {
    /// The first row is the source's own header. It labels the mapping rows
    /// and is not imported.
    #[default]
    Header,
    /// Every row is data.
    Data,
    /// No source at all: pick and order destination columns, and take away a
    /// header to fill in elsewhere.
    Template,
}

impl SourceMode {
    pub(crate) fn parse(locale: Locale, raw: &str) -> Result<Self, String> {
        match raw {
            "header" => Ok(Self::Header),
            "data" => Ok(Self::Data),
            "template" => Ok(Self::Template),
            _ => Err(tr!(locale, "import-err-source-mode")),
        }
    }

    pub(crate) fn as_str(self) -> &'static str {
        match self {
            Self::Header => "header",
            Self::Data => "data",
            Self::Template => "template",
        }
    }

    /// Whether a source file is needed at all. A template is generated from the
    /// table, so there is nothing to upload.
    pub(crate) fn reads_a_file(self) -> bool {
        !matches!(self, Self::Template)
    }
}

/// The source file, split into the header it states and the rows that carry
/// values.
#[derive(Debug)]
pub(crate) struct Source {
    /// The source's own header row, kept only to label the mapping rows. It is
    /// `None` for a data-only file, and it never decides anything.
    pub header: Option<Vec<String>>,
    pub rows: Vec<Vec<String>>,
    /// How many positions every row has. The mapping has exactly this many
    /// entries, which is what makes "position 3" mean one thing.
    pub width: usize,
}

impl Source {
    /// What the first data row holds at each position, for the mapping step to
    /// show beside the destination picker. An example is the one thing that
    /// reliably tells a user which column they are looking at.
    pub(crate) fn examples(&self) -> Vec<String> {
        (0..self.width)
            .map(|position| {
                self.rows
                    .first()
                    .and_then(|row| row.get(position))
                    .cloned()
                    .unwrap_or_default()
            })
            .collect()
    }

    /// The source's name for a position, when it has one.
    pub(crate) fn source_name(&self, position: usize) -> Option<String> {
        self.header
            .as_ref()
            .and_then(|header| header.get(position))
            .cloned()
    }
}

/// Reads the uploaded text as `mode` says it is laid out.
pub(crate) fn read_source(locale: Locale, csv: &str, mode: SourceMode) -> Result<Source, String> {
    let mut rows = parse_csv(locale, csv)?;
    let header = match mode {
        SourceMode::Header => {
            if rows.len() < 2 {
                return Err(tr!(locale, "import-err-no-data-rows"));
            }
            Some(rows.remove(0))
        }
        SourceMode::Data => None,
        // Nothing to read: the caller decides the columns from the table.
        SourceMode::Template => return Err(tr!(locale, "import-err-template-has-no-source")),
    };
    if rows.is_empty() {
        return Err(tr!(locale, "import-err-no-data-rows"));
    }

    let width = header
        .as_ref()
        .map_or_else(|| rows[0].len(), |header| header.len());
    if width == 0 {
        return Err(tr!(locale, "import-err-empty"));
    }
    // Positions only mean anything if every row has the same ones. A short row
    // would otherwise shift every value after the gap into the wrong column.
    if let Some(row) = rows.iter().find(|row| row.len() != width) {
        return Err(tr!(
            locale,
            "import-err-row-width",
            "expected" => width as i64,
            "found" => row.len() as i64,
        ));
    }

    Ok(Source { header, rows, width })
}

/// Where each source position is to be written, `None` being "ignore".
#[derive(Debug)]
pub(crate) struct Mapping(Vec<Option<String>>);

impl Mapping {
    /// The destination chosen for a position, for the form to re-render with
    /// the user's own answers still selected.
    pub(crate) fn target(&self, position: usize) -> Option<&str> {
        self.0.get(position).and_then(Option::as_deref)
    }

    pub(crate) fn len(&self) -> usize {
        self.0.len()
    }
}

/// Reads the posted mapping and checks the rules that make "proper data in the
/// proper place" true rather than hoped for.
///
/// `writable` is the destination list the table itself declares, loaded again
/// on every step: a column dropped or renamed while the form was open is caught
/// here instead of writing values into a column that no longer means what the
/// user chose.
pub(crate) fn read_mapping(
    locale: Locale,
    posted: &[String],
    width: usize,
    writable: &[String],
) -> Result<Mapping, String> {
    // One select per position, always posted, so the form's shape and the
    // file's have to agree. They will not if the CSV was edited after the
    // mapping was built.
    if posted.len() != width {
        return Err(tr!(
            locale,
            "import-err-mapping-stale",
            "positions" => width as i64,
            "mapped" => posted.len() as i64,
        ));
    }

    let known = writable.iter().map(String::as_str).collect::<HashSet<_>>();
    let mut used = HashSet::new();
    let mut targets = Vec::with_capacity(width);
    for (position, target) in posted.iter().enumerate() {
        let target = target.trim();
        if target.is_empty() {
            targets.push(None);
            continue;
        }
        if !known.contains(target) {
            return Err(tr!(
                locale,
                "import-err-mapping-unknown-column",
                "column" => target.to_string(),
                "position" => (position + 1) as i64,
            ));
        }
        // Two positions pointed at one column let whichever is read second
        // decide the value, silently. Refused instead.
        if !used.insert(target.to_string()) {
            return Err(tr!(
                locale,
                "import-err-mapping-duplicate",
                "column" => target.to_string(),
            ));
        }
        targets.push(Some(target.to_string()));
    }
    if used.is_empty() {
        return Err(tr!(locale, "import-err-mapping-empty"));
    }
    Ok(Mapping(targets))
}

/// The canonical import, and what it leaves behind.
pub(crate) struct Prepared {
    /// The destination header, in source-position order — which is the only
    /// order the data can be written in, since the values arrive in it.
    pub columns: Vec<String>,
    /// Data rows holding only the mapped positions, aligned to `columns`.
    pub rows: Vec<Vec<String>>,
    /// The source positions sent nowhere, numbered from 1 as the mapping step
    /// numbers them.
    pub ignored: Vec<usize>,
    /// Destination columns this import does not write. The server fills them
    /// with their defaults, or refuses the row if it cannot.
    pub omitted: Vec<String>,
}

impl Prepared {
    pub(crate) fn row_count(&self) -> usize {
        self.rows.len()
    }

    /// The first `limit` rows, for the preview. A preview is for recognising
    /// your own data, and nobody recognises it on row 40 000.
    pub(crate) fn preview_rows(&self, limit: usize) -> &[Vec<String>] {
        &self.rows[..self.rows.len().min(limit)]
    }

    pub(crate) fn hidden_rows(&self, limit: usize) -> usize {
        self.rows.len().saturating_sub(limit)
    }
}

/// Applies the mapping: the values that were pointed somewhere, under the names
/// they were pointed at.
pub(crate) fn prepare(mapping: &Mapping, source: &Source, writable: &[String]) -> Prepared {
    let taken = (0..mapping.len())
        .filter_map(|position| Some((position, mapping.target(position)?.to_string())))
        .collect::<Vec<_>>();

    let columns = taken
        .iter()
        .map(|(_, column)| column.clone())
        .collect::<Vec<_>>();
    let rows = source
        .rows
        .iter()
        .map(|row| {
            taken
                .iter()
                .map(|(position, _)| row.get(*position).cloned().unwrap_or_default())
                .collect()
        })
        .collect();
    let ignored = (0..source.width)
        .filter(|position| mapping.target(*position).is_none())
        .map(|position| position + 1)
        .collect();
    let omitted = writable
        .iter()
        .filter(|column| !columns.contains(column))
        .cloned()
        .collect();

    Prepared {
        columns,
        rows,
        ignored,
        omitted,
    }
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

/// A header and nothing else: the columns the user picked, in the order they
/// arranged them, ready to be filled in elsewhere and brought back as a file
/// with a header.
pub(crate) fn template_csv(columns: &[String]) -> String {
    let mut csv = String::new();
    write_record(&mut csv, columns);
    csv
}

/// The destination a position starts out pointed at when the mapping step first
/// opens.
///
/// Only an exact match counts, and only against a real destination column. That
/// is not name interpretation: a header cell that *is* the column's name is the
/// column's name, which is the case whenever the file came from this system's
/// own template or export. Anything else starts at "Ignore", and every row is
/// in front of the user to confirm or change before a single value moves.
pub(crate) fn suggest_mapping(source: &Source, writable: &[String]) -> Vec<String> {
    let mut used = HashSet::new();
    (0..source.width)
        .map(|position| {
            let Some(name) = source.source_name(position) else {
                return String::new();
            };
            if writable.contains(&name) && used.insert(name.clone()) {
                name
            } else {
                String::new()
            }
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(values: &[&str]) -> Vec<String> {
        values.iter().map(|value| value.to_string()).collect()
    }

    fn writable() -> Vec<String> {
        strings(&["name", "company_number", "active", "note"])
    }

    /// A data-only file is all rows, and nothing in it is read as a header —
    /// even when the first row happens to hold the column names.
    #[test]
    fn a_data_only_file_keeps_its_first_row() {
        let csv = "\"name\",\"num\"\n\"Acme\",\"12345678\"\n";
        let source = read_source(Locale::default(), csv, SourceMode::Data).unwrap();
        assert!(source.header.is_none());
        assert_eq!(source.rows.len(), 2);
        assert_eq!(source.examples(), strings(&["name", "num"]));
    }

    /// A file declared to have a header loses its first row, and that row is
    /// only ever shown back to the user.
    #[test]
    fn a_header_file_loses_its_first_row_to_labels() {
        let csv = "\"Company\",\"Registration number\"\n\"Acme\",\"12345678\"\n";
        let source = read_source(Locale::default(), csv, SourceMode::Header).unwrap();
        assert_eq!(source.rows.len(), 1);
        assert_eq!(source.source_name(0).as_deref(), Some("Company"));
        assert_eq!(source.examples(), strings(&["Acme", "12345678"]));
    }

    /// A header with no rows under it is not an import, and says so rather than
    /// preparing an empty one.
    #[test]
    fn a_header_with_nothing_under_it_is_refused() {
        let csv = "\"Company\",\"Registration number\"\n";
        assert!(read_source(Locale::default(), csv, SourceMode::Header).is_err());
    }

    /// Positions only mean something if every row has the same ones.
    #[test]
    fn rows_of_different_widths_are_refused() {
        let csv = "\"Acme\",\"12345678\"\n\"Example\"\n";
        let error = read_source(Locale::default(), csv, SourceMode::Data)
            .expect_err("a short row shifts every value after it");
        assert!(error.contains('2') && error.contains('1'), "{error}");
    }

    /// The heart of it: the user's choices decide where values go, source names
    /// are irrelevant, and an ignored position takes its value nowhere.
    #[test]
    fn values_land_where_the_user_pointed_them() {
        let csv = "\"whatever\",\"old field 7\",\"enabled value\",\"legacy\"\n\
                   \"Acme\",\"12345678\",\"true\",\"drop me\"\n\
                   \"Example\",\"87654321\",\"false\",\"drop me too\"\n";
        let source = read_source(Locale::default(), csv, SourceMode::Header).unwrap();
        let mapping = read_mapping(
            Locale::default(),
            &strings(&["name", "company_number", "active", ""]),
            source.width,
            &writable(),
        )
        .unwrap();
        let prepared = prepare(&mapping, &source, &writable());

        assert_eq!(
            prepared.columns,
            strings(&["name", "company_number", "active"])
        );
        assert_eq!(prepared.rows[0], strings(&["Acme", "12345678", "true"]));
        assert_eq!(prepared.ignored, vec![4]);
        assert_eq!(prepared.omitted, strings(&["note"]));
        assert_eq!(
            canonical_csv(&prepared),
            "\"name\",\"company_number\",\"active\"\n\
             \"Acme\",\"12345678\",\"true\"\n\
             \"Example\",\"87654321\",\"false\"\n"
        );
    }

    /// Out-of-order and sparse mappings are the normal case, not an edge one:
    /// the header follows the source's positions, because the values do.
    #[test]
    fn the_prepared_header_follows_the_source_order() {
        let csv = "\"Acme\",\"unused legacy value\",\"true\",\"12345678\"\n";
        let source = read_source(Locale::default(), csv, SourceMode::Data).unwrap();
        let mapping = read_mapping(
            Locale::default(),
            &strings(&["name", "", "active", "company_number"]),
            source.width,
            &writable(),
        )
        .unwrap();
        let prepared = prepare(&mapping, &source, &writable());

        assert_eq!(
            canonical_csv(&prepared),
            "\"name\",\"active\",\"company_number\"\n\"Acme\",\"true\",\"12345678\"\n"
        );
        assert_eq!(prepared.ignored, vec![2]);
    }

    /// What is downloaded and what is imported are the same file. The import
    /// reads `Prepared` directly rather than its own text, so this is the check
    /// that the two cannot drift apart.
    #[test]
    fn the_downloaded_csv_parses_back_to_the_rows_that_get_imported() {
        let csv = "\"Acme, s.r.o.\",\"said \"\"yes\"\"\"\n";
        let source = read_source(Locale::default(), csv, SourceMode::Data).unwrap();
        let mapping = read_mapping(
            Locale::default(),
            &strings(&["name", "note"]),
            source.width,
            &writable(),
        )
        .unwrap();
        let prepared = prepare(&mapping, &source, &writable());

        let reparsed = parse_csv(Locale::default(), &canonical_csv(&prepared)).unwrap();
        assert_eq!(reparsed[0], prepared.columns);
        assert_eq!(reparsed[1..], prepared.rows[..]);
    }

    /// One destination cannot be filled from two positions: the second would
    /// silently win.
    #[test]
    fn a_destination_cannot_be_chosen_twice() {
        let error = read_mapping(
            Locale::default(),
            &strings(&["name", "name"]),
            2,
            &writable(),
        )
        .expect_err("two positions cannot both be `name`");
        assert!(error.contains("name"), "{error}");
    }

    /// A destination that is not a writable column of this table is refused,
    /// whatever the form posted — the table is asked again on every step.
    #[test]
    fn a_destination_the_table_does_not_offer_is_refused() {
        let error = read_mapping(
            Locale::default(),
            &strings(&["name", "id"]),
            2,
            &writable(),
        )
        .expect_err("`id` is the server's");
        assert!(error.contains("id"), "{error}");
    }

    /// A mapping built against a different file is refused rather than applied
    /// to whatever positions happen to line up.
    #[test]
    fn a_mapping_that_does_not_cover_the_file_is_refused() {
        assert!(read_mapping(Locale::default(), &strings(&["name"]), 3, &writable()).is_err());
    }

    /// Ignoring everything is not an import.
    #[test]
    fn a_mapping_that_writes_nothing_is_refused() {
        assert!(read_mapping(Locale::default(), &strings(&["", ""]), 2, &writable()).is_err());
    }

    /// A file this system generated the template for comes back with its own
    /// column names, so every row starts out pointed at the right place — still
    /// shown, still confirmed, never applied on its own.
    #[test]
    fn an_exact_header_starts_the_mapping_off() {
        let csv = "\"name\",\"active\"\n\"Acme\",\"true\"\n";
        let source = read_source(Locale::default(), csv, SourceMode::Header).unwrap();
        assert_eq!(suggest_mapping(&source, &writable()), strings(&["name", "active"]));
    }

    /// Anything that is not exactly a column name starts at "Ignore". There is
    /// no folding, no trimming and no similarity: ` name` and `Name` are not
    /// the column `name`, and "Company" is not a guess anyone should make.
    #[test]
    fn nothing_but_an_exact_name_is_suggested() {
        let csv = "\"Company\",\" name\",\"NAME\",\"note\"\n\"Acme\",\"x\",\"y\",\"z\"\n";
        let source = read_source(Locale::default(), csv, SourceMode::Header).unwrap();
        assert_eq!(
            suggest_mapping(&source, &writable()),
            strings(&["", "", "", "note"])
        );
    }

    /// A header naming one column twice suggests it once: the second would be
    /// a duplicate the mapping step refuses anyway.
    #[test]
    fn a_repeated_header_is_only_suggested_once() {
        let csv = "\"name\",\"name\"\n\"Acme\",\"Other\"\n";
        let source = read_source(Locale::default(), csv, SourceMode::Header).unwrap();
        assert_eq!(suggest_mapping(&source, &writable()), strings(&["name", ""]));
    }

    /// The generated template is a header and nothing else, in the order it was
    /// arranged in.
    #[test]
    fn a_template_is_the_chosen_columns_in_the_chosen_order() {
        assert_eq!(
            template_csv(&strings(&["active", "name", "company_number"])),
            "\"active\",\"name\",\"company_number\"\n"
        );
    }

    /// And it is a file this page can read straight back: the header mode plus
    /// the exact-name suggestion close the loop.
    #[test]
    fn a_generated_template_comes_back_ready_to_import() {
        let mut csv = template_csv(&strings(&["name", "active"]));
        csv.push_str("\"Acme\",\"true\"\n");
        let source = read_source(Locale::default(), &csv, SourceMode::Header).unwrap();
        let mapping = read_mapping(
            Locale::default(),
            &suggest_mapping(&source, &writable()),
            source.width,
            &writable(),
        )
        .unwrap();
        let prepared = prepare(&mapping, &source, &writable());
        assert_eq!(prepared.columns, strings(&["name", "active"]));
        assert_eq!(prepared.rows, vec![strings(&["Acme", "true"])]);
    }

    #[test]
    fn a_source_mode_round_trips_and_an_unknown_one_is_refused() {
        for mode in [SourceMode::Header, SourceMode::Data, SourceMode::Template] {
            assert_eq!(SourceMode::parse(Locale::default(), mode.as_str()), Ok(mode));
        }
        assert!(SourceMode::parse(Locale::default(), "guess").is_err());
    }
}

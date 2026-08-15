use std::collections::HashMap;

use prost_types::{NullValue, Value, value::Kind};

use crate::{i18n::Locale, tr};

use crate::definitions::table_structure::TableStructureResponse;

/// The columns an import can write, and the export's default header.
///
/// Both ends use this list, so a file the default export writes is a file the
/// import accepts. That only holds if every system column is left out: a row is
/// inserted with `post_table_data`, which takes user columns and nothing else,
/// so exporting `row_revision` or `created_at` produced a file whose own
/// re-import the server answered with `Invalid column`. The names come from
/// the server's declarations rather than a list spelled out here, so a system
/// column added there is excluded here too.
pub(crate) fn exportable_columns(schema: &TableStructureResponse) -> Vec<String> {
    schema
        .columns
        .iter()
        .filter(|column| !column.is_primary_key && !is_system_column(&column.name))
        .map(|column| column.name.clone())
        .collect()
}

/// Every column of a row the server will actually hand over: the user's
/// columns, plus `id`, `deleted` and `row_revision`. This is what the export
/// writes when asked for the whole row.
///
/// "Everything" is bounded twice, and both bounds are the server's. Internal
/// columns -- the link version columns, `version`, `closed_by_user_id` -- are
/// dropped inside `get_table_structure` and never reach this crate. And
/// `created_at` is in the structure but not in the row: a read selects the
/// leading system columns and the user's, so asking for it would write a header
/// over a column of blanks. Filtering by what a read returns keeps the file
/// honest about that.
///
/// Such a file is a record of the table, not a file to load back: the system
/// columns in it are the server's to write, and an import ignores them.
pub(crate) fn all_columns(schema: &TableStructureResponse) -> Vec<String> {
    schema
        .columns
        .iter()
        .filter(|column| !is_read_omitted_column(&column.name))
        .map(|column| column.name.clone())
        .collect()
}

/// The system columns an insert will actually take, mirroring the list in
/// `server/src/tables_data/operations/post_table_data.rs`.
///
/// The others are the database's own: `id` comes from a sequence,
/// `row_revision` starts at 1 and counts the row's updates, `created_at` is the
/// moment the server wrote it. A request naming one of those is refused there
/// with `Invalid column`, so offering to import it would be offering something
/// that cannot work.
pub(crate) const IMPORTABLE_SYSTEM_COLUMNS: [&str; 1] = ["deleted"];

pub(crate) fn is_importable_system_column(name: &str) -> bool {
    IMPORTABLE_SYSTEM_COLUMNS.contains(&name)
}

/// Whether `name` is one of the columns the server puts on every managed
/// table. The virtual `account` name is deliberately not checked: it is an
/// alias a user may write to, not a column the server fills in.
pub(crate) fn is_system_column(name: &str) -> bool {
    crate::system_column::LEADING_SYSTEM_COLUMNS
        .iter()
        .chain(crate::system_column::TRAILING_SYSTEM_COLUMNS.iter())
        .any(|column| column.name == name)
}

/// Whether the structure lists `name` but a row read leaves it out. The
/// trailing system columns are declared after the user's and are not part of
/// what `get_table_data` selects.
fn is_read_omitted_column(name: &str) -> bool {
    crate::system_column::TRAILING_SYSTEM_COLUMNS
        .iter()
        .any(|column| column.name == name)
}

/// Column names keyed by their lowercased form, for the one caller allowed to
/// match loosely: the normalizer, which rewrites a header into the column's own
/// spelling and shows the user the result before anything is imported.
///
/// Two columns that fold to the same key leave that key out entirely. There is
/// no answer to "which one did the header mean", and inventing one would be the
/// normalizer quietly choosing for the user.
pub(crate) fn folded_column_lookup(columns: &[String]) -> HashMap<String, String> {
    let mut lookup: HashMap<String, Option<String>> = HashMap::new();
    for column in columns {
        lookup
            .entry(column.to_lowercase())
            .and_modify(|entry| *entry = None)
            .or_insert_with(|| Some(column.clone()));
    }
    lookup
        .into_iter()
        .filter_map(|(folded, column)| Some((folded, column?)))
        .collect()
}

pub(crate) fn column_types(schema: &TableStructureResponse) -> HashMap<String, String> {
    schema
        .columns
        .iter()
        .map(|column| (column.name.clone(), column.data_type.clone()))
        .collect()
}

pub(crate) fn csv_value(locale: Locale, raw: &str, data_type: &str) -> Result<Value, String> {
    let raw = raw.trim();
    if raw.is_empty() {
        return Ok(Value {
            kind: Some(Kind::NullValue(NullValue::NullValue as i32)),
        });
    }
    let normalized = data_type.to_ascii_uppercase();
    let kind = if normalized == "BOOLEAN" || normalized == "BOOL" {
        match raw.to_ascii_lowercase().as_str() {
            "true" | "t" | "1" | "yes" | "y" => Kind::BoolValue(true),
            "false" | "f" | "0" | "no" | "n" => Kind::BoolValue(false),
            _ => {
                return Err(tr!(
                    locale,
                    "import-err-bad-boolean",
                    "value" => raw.to_string(),
                ))
            }
        }
    } else if matches!(
        normalized.as_str(),
        "INTEGER" | "INT" | "INT4" | "INT2" | "BIGINT" | "INT8"
    ) {
        let integer = raw
            .parse::<i64>()
            .map_err(|_| {
                tr!(
                    locale,
                    "import-err-bad-integer",
                    "value" => raw.to_string(),
                )
            })?;
        Kind::NumberValue(integer as f64)
    } else {
        Kind::StringValue(raw.to_string())
    };
    Ok(Value { kind: Some(kind) })
}

#[cfg(test)]
mod tests {
    use super::*;

    use crate::definitions::table_structure::TableColumn;

    fn column(name: &str, is_primary_key: bool) -> TableColumn {
        TableColumn {
            name: name.to_string(),
            data_type: "TEXT".to_string(),
            is_primary_key,
            ..Default::default()
        }
    }

    /// A row is inserted by name, and the insert takes user columns only, so a
    /// system column in the header is a file the import has to refuse. The
    /// export wrote one until `row_revision` was excluded here.
    #[test]
    fn no_system_column_reaches_the_csv() {
        let schema = TableStructureResponse {
            columns: vec![
                column("id", true),
                column("deleted", false),
                column("row_revision", false),
                column("number", false),
                column("created_at", false),
            ],
        };

        assert_eq!(exportable_columns(&schema), vec!["number".to_string()]);
    }

    /// The whole-row export keeps the system columns the server hands over,
    /// and drops `created_at`, which the structure lists but a read does not
    /// return.
    #[test]
    fn the_whole_row_is_what_a_read_returns() {
        let schema = TableStructureResponse {
            columns: vec![
                column("id", true),
                column("deleted", false),
                column("row_revision", false),
                column("number", false),
                column("created_at", false),
            ],
        };

        assert_eq!(
            all_columns(&schema),
            vec![
                "id".to_string(),
                "deleted".to_string(),
                "row_revision".to_string(),
                "number".to_string(),
            ]
        );
    }
}

//! Search constants and dependency-free helpers shared by the Tantivy and
//! light builds. `search` re-exports everything here, so both builds expose
//! one contract.

pub const F_PG_ID: &str = "pg_id";
pub const F_ROW_REVISION: &str = "row_revision";
pub const F_IS_ARCHIVED: &str = "is_archived";
pub const F_TABLE_DEFINITION_ID: &str = "table_definition_id";
pub const F_VERSION_NUMBER: &str = "version_number";
pub const F_TABLE_NAME: &str = "table_name";
pub const F_ROW_KEY: &str = "row_key";
pub const F_ALL_TEXT: &str = "all_text";
pub const F_DATA_WORD: &str = "data_word";
pub const F_DATA_NGRAM: &str = "data_ngram";
pub const F_DATA_EXACT: &str = "data_exact";
pub const JOURNAL_TABLE_NAME: &str = "general_ledger";
pub const ARCHIVED_ROW_KEY_PREFIX: &str = "__archive__:";
pub const SEARCH_INDEX_FORMAT_DIRECTORY: &str = "v5";

/// Returns the unique index key for one table row inside a profile index.
pub fn search_row_key(table_name: &str, row_id: i64) -> String {
    format!("{}:{}", table_name, row_id)
}

/// Returns the unique index key for an immutable archived row version.
pub fn archived_search_row_key(
    table_definition_id: i64,
    row_id: i64,
    version_number: i64,
) -> String {
    format!("{ARCHIVED_ROW_KEY_PREFIX}{table_definition_id}:{row_id}:{version_number}")
}

/// Decodes an archived index key into (table definition, row, version).
pub fn parse_archived_search_row_key(row_key: &str) -> Option<(i64, i64, i64)> {
    let encoded = row_key.strip_prefix(ARCHIVED_ROW_KEY_PREFIX)?;
    let mut parts = encoded.split(':');
    let table_definition_id = parts.next()?.parse().ok()?;
    let row_id = parts.next()?.parse().ok()?;
    let version_number = parts.next()?.parse().ok()?;
    if parts.next().is_some() {
        return None;
    }
    Some((table_definition_id, row_id, version_number))
}

/// Canonicalizes an exact constraint with the same scalar spelling used by
/// the indexer. Catalog field types are public type names, not PostgreSQL type
/// names, so this deliberately matches the catalog vocabulary.
pub fn canonical_exact_search_value(input: &str, field_type: &str) -> Result<String, String> {
    let normalized_type = field_type.trim().to_ascii_lowercase();
    if matches!(normalized_type.as_str(), "numeric" | "money") {
        return crate::decimal::parse_decimal_exact(input)
            .map(|value| crate::decimal::format_decimal(&value))
            .map_err(|error| format!("Exact numeric search value is invalid: {error}"));
    }
    if matches!(normalized_type.as_str(), "int" | "bigint") || normalized_type.starts_with("link(")
    {
        return input
            .parse::<i64>()
            .map(|value| value.to_string())
            .map_err(|error| format!("Exact integer search value is invalid: {error}"));
    }
    Ok(input.to_string())
}

/// Canonical spelling for a JSON number stored in a Tantivy text term. A
/// spelling the exact parser rejects is kept as written, never rounded.
pub fn canonical_search_number(input: &str) -> String {
    crate::decimal::parse_decimal_exact(input)
        .map(|value| crate::decimal::format_decimal(&value))
        .unwrap_or_else(|_| input.to_string())
}

/// Normalizes a column name to the JSON-key form used at index time.
pub fn normalize_column_name(column: &str) -> String {
    crate::alias::canonical_alias(column)
}

#[cfg(test)]
mod tests {
    use super::{
        archived_search_row_key, canonical_exact_search_value, canonical_search_number,
        parse_archived_search_row_key,
    };

    #[test]
    fn archived_row_key_round_trips_stable_identity() {
        let key = archived_search_row_key(42, 7, 3);
        assert_eq!(parse_archived_search_row_key(&key), Some((42, 7, 3)));
        assert_eq!(parse_archived_search_row_key("customers:7"), None);
        assert_eq!(parse_archived_search_row_key("__archive__:42:7"), None);
    }

    #[test]
    fn exact_scalar_values_follow_catalog_field_types() {
        assert_eq!(canonical_exact_search_value("001", "int").unwrap(), "1");
        assert_eq!(canonical_exact_search_value("001", "bigint").unwrap(), "1");
        assert_eq!(
            canonical_exact_search_value("001", "link(adresar)").unwrap(),
            "1"
        );
        assert_eq!(
            canonical_exact_search_value("10.50", "numeric").unwrap(),
            "10.5"
        );
        assert_eq!(
            canonical_exact_search_value("10.50", "money").unwrap(),
            "10.5"
        );
    }

    #[test]
    fn numeric_terms_are_never_rounded() {
        let too_precise = "1.00000000000000000000000000001";
        assert!(canonical_exact_search_value(too_precise, "numeric").is_err());
        assert!(canonical_exact_search_value("+1", "money").is_err());
        assert_eq!(canonical_search_number(too_precise), too_precise);
        assert_eq!(canonical_search_number("10.50"), "10.5");
    }
}

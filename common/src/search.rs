//! Search spellings shared by the server and the index: how values and
//! column names are written so a typed search finds what was indexed. The
//! index itself lives in the `search` crate.

use crate::field_type::FieldType;

pub const JOURNAL_TABLE_NAME: &str = "journal_books";

/// Canonicalizes an exact constraint with the same scalar spelling used by
/// the indexer. Catalog field types are public type names, not PostgreSQL type
/// names, so this deliberately matches the catalog vocabulary.
pub fn canonical_exact_search_value(input: &str, field_type: &FieldType) -> Result<String, String> {
    // Decimals are indexed as NUMERIC and spelled with [`canonical_search_decimal`].
    if field_type.is_decimal() {
        return crate::decimal::parse_decimal_exact(input)
            .map(|value| canonical_search_decimal(&value))
            .map_err(|error| format!("Exact numeric search value is invalid: {error}"));
    }
    if is_integer_field_type(field_type) {
        return input
            .parse::<i64>()
            .map(|value| value.to_string())
            .map_err(|error| format!("Exact integer search value is invalid: {error}"));
    }
    Ok(input.to_string())
}

/// Canonicalizes a fuzzy constraint on a numeric column, so a typed `10.50`
/// finds the indexed `10.5`. Other columns are searched as typed.
pub fn canonical_fuzzy_search_value(input: &str, field_type: &FieldType) -> String {
    if field_type.is_decimal() || is_integer_field_type(field_type) {
        canonical_search_text(input)
    } else {
        input.to_string()
    }
}

/// Rewrites each whitespace-separated number in free text to its canonical
/// search spelling; every other word stays as typed.
pub fn canonical_search_text(input: &str) -> String {
    input
        .split_whitespace()
        .map(|word| {
            crate::decimal::parse_decimal_exact(word)
                .map(|value| canonical_search_decimal(&value))
                .unwrap_or_else(|_| word.to_string())
        })
        .collect::<Vec<_>>()
        .join(" ")
}

/// Columns indexed as a whole number: integers and the row id a link holds.
fn is_integer_field_type(field_type: &FieldType) -> bool {
    field_type.is_integer() || field_type.link_target().is_some()
}

/// Canonical spelling of a decimal in exact search terms, shared by indexed
/// values and exact constraints.
pub fn canonical_search_decimal(value: &rust_decimal::Decimal) -> String {
    crate::decimal::format_decimal(&value.normalize())
}

/// Normalizes a column name to the JSON-key form used at index time.
pub fn normalize_column_name(column: &str) -> String {
    crate::alias::canonical_alias(column)
}

#[cfg(test)]
mod tests {
    use super::{
        FieldType, canonical_exact_search_value, canonical_fuzzy_search_value,
        canonical_search_decimal, canonical_search_text,
    };

    #[test]
    fn exact_scalar_values_follow_catalog_field_types() {
        assert_eq!(canonical_exact_search_value("001", &FieldType::Int).unwrap(), "1");
        assert_eq!(canonical_exact_search_value("001", &FieldType::BigInt).unwrap(), "1");
        assert_eq!(
            canonical_exact_search_value("001", &FieldType::Link("adresar".into())).unwrap(),
            "1"
        );
        assert_eq!(
            canonical_exact_search_value("10.50", &FieldType::Numeric).unwrap(),
            "10.5"
        );
        assert_eq!(
            canonical_exact_search_value("10.50", &FieldType::Money).unwrap(),
            "10.5"
        );
    }

    #[test]
    fn numeric_terms_are_never_rounded() {
        let too_precise = "1.00000000000000000000000000001";
        assert!(canonical_exact_search_value(too_precise, &FieldType::Numeric).is_err());
        assert!(canonical_exact_search_value("+1", &FieldType::Money).is_err());
        assert_eq!(
            canonical_search_decimal(&rust_decimal::Decimal::new(1050, 2)),
            "10.5"
        );
    }

    #[test]
    fn fuzzy_and_free_text_numbers_use_the_indexed_spelling() {
        assert_eq!(
            canonical_search_text("invoice 10.50  100.00 -0.0 007"),
            "invoice 10.5 100 0 7"
        );
        for typed in ["ABC-10.50", "10,50", "1e2"] {
            assert_eq!(canonical_search_text(typed), typed);
        }
        assert_eq!(canonical_fuzzy_search_value("10.50", &FieldType::Money), "10.5");
        assert_eq!(canonical_fuzzy_search_value("007", &FieldType::Link("adresar".into())), "7");
        assert_eq!(canonical_fuzzy_search_value("1.10", &FieldType::Text), "1.10");
    }
}

use std::collections::HashMap;

use prost_types::{NullValue, Value, value::Kind};

use crate::{i18n::Locale, tr};

use crate::definitions::table_structure::TableStructureResponse;

pub(crate) fn exportable_columns(schema: &TableStructureResponse) -> Vec<String> {
    schema
        .columns
        .iter()
        .filter(|column| {
            !column.is_primary_key
                && column.name != "id"
                && column.name != "deleted"
                && column.name != "created_at"
        })
        .map(|column| column.name.clone())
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

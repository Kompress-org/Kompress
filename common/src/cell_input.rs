//! Turns user input into the column's typed row-write value.
use crate::field_type::FieldType;
use crate::proto::kompress::common::{CellKind, CellValue, CellWrite, Empty, LinkValue, cell_value::Kind, cell_write::Operation};
use crate::proto::kompress::tables_data::{OverrideSource, ValueOverride};

pub const BOOLEAN_INPUT_VOCABULARY: &str =
    "must be one of true/t/yes/y/1 or false/f/no/n/0, in any case";

pub fn parse_boolean_input(raw: &str) -> Option<bool> {
    match raw.to_ascii_lowercase().as_str() {
        "true" | "t" | "yes" | "y" | "1" => Some(true),
        "false" | "f" | "no" | "n" | "0" => Some(false),
        _ => None,
    }
}

pub fn convert_input_value(
    raw: &str,
    cell_kind: CellKind,
    field_type: &FieldType,
    currency: &str,
) -> Result<CellValue, String> {
    if cell_kind == CellKind::Unspecified {
        return Err("Column cell kind is unspecified".into());
    }
    let kind = if raw.is_empty() {
        Kind::Empty(Empty {})
    } else {
        match cell_kind {
            CellKind::Unspecified => return Err("Column cell kind is unspecified".into()),
            CellKind::Text => Kind::Text(raw.to_owned()),
            CellKind::Boolean => Kind::Boolean(parse_boolean_input(raw)
                .ok_or_else(|| format!("Invalid boolean: {BOOLEAN_INPUT_VOCABULARY}"))?),
            CellKind::Integer => Kind::Integer(if matches!(field_type, FieldType::Int) {
                i64::from(raw.parse::<i32>().map_err(|e| e.to_string())?)
            } else {
                raw.parse::<i64>().map_err(|e| e.to_string())?
            }),
            CellKind::Decimal => Kind::Decimal(crate::decimal::format_decimal(
                &crate::decimal::parse_decimal_exact(raw)?,
            )),
            CellKind::Money => Kind::Money(crate::iso_money::money_to_proto(
                &crate::iso_money::money_from_strings(currency, raw)?,
            )),
            CellKind::Temporal => Kind::Temporal(match field_type {
                FieldType::Date => raw.parse::<jiff::civil::Date>().map_err(|e| e.to_string())?.to_string(),
                FieldType::Time(_) => raw.parse::<jiff::civil::Time>().map_err(|e| e.to_string())?.to_string(),
                FieldType::RawDateTime(_) | FieldType::Instant(_) => {
                    let pieces = jiff::fmt::temporal::DateTimeParser::new().parse_pieces(raw).map_err(|e| e.to_string())?;
                    if pieces.offset().is_some() || pieces.time_zone_annotation().is_some() {
                        return Err("Enter a local date-time without an offset or time zone".into());
                    }
                    raw.parse::<jiff::civil::DateTime>().map_err(|e| e.to_string())?.to_string()
                }
                FieldType::Duration(_) => raw.parse::<jiff::SignedDuration>().map_err(|e| e.to_string())?.to_string(),
                FieldType::Period => raw.parse::<jiff::Span>().map_err(|e| e.to_string())?.to_string(),
                _ => return Err("Temporal cell kind requires a temporal field type".into()),
            }),
            CellKind::Link => {
                if !matches!(field_type, FieldType::Link(_)) {
                    return Err("Link cell kind requires a link field type".into());
                }
                let id = raw.parse::<i64>().map_err(|e| e.to_string())?;
                if id <= 0 {
                    return Err("Link id must be positive".into());
                }
                Kind::Link(LinkValue { id, version: None })
            }
        }
    };
    Ok(CellValue { kind: Some(kind) })
}

/// The kind a value is of; `None` for no value.
pub fn cell_kind_of(value: &CellValue) -> Option<CellKind> {
    Some(match value.kind.as_ref()? {
        Kind::Empty(_) => return None,
        Kind::Text(_) => CellKind::Text,
        Kind::Boolean(_) => CellKind::Boolean,
        Kind::Integer(_) => CellKind::Integer,
        Kind::Decimal(_) => CellKind::Decimal,
        Kind::Money(_) => CellKind::Money,
        Kind::Temporal(_) => CellKind::Temporal,
        Kind::Link(_) => CellKind::Link,
    })
}

/// How an import file names the rows a link column points to.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum ImportedLinks {
    /// Every value is a row id.
    Ids,
    /// Every value is a label the server looks up, digits included.
    Labels,
    /// A whole number is a row id; other text is a label.
    IdsOrLabels,
}

/// Turns a value read from an import file into its row-write value. The
/// server resolves what the file names in words: a module reference arrives
/// in a column that takes text and stays text, and a link label is kept as
/// text for the server to look up.
pub fn convert_import_value(
    raw: &str,
    cell_kind: CellKind,
    field_type: &FieldType,
    currency: &str,
    links: ImportedLinks,
) -> Result<CellValue, String> {
    let label = match links {
        ImportedLinks::Ids => false,
        ImportedLinks::Labels => true,
        ImportedLinks::IdsOrLabels => raw.parse::<i64>().is_err(),
    };
    if cell_kind == CellKind::Link && !raw.is_empty() && label {
        return Ok(CellValue { kind: Some(Kind::Text(raw.to_owned())) });
    }
    convert_input_value(raw, cell_kind, field_type, currency)
}

impl From<CellValue> for CellWrite {
    fn from(value: CellValue) -> Self {
        Self { ledger_reference: None, operation: Some(Operation::Value(value)) }
    }
}

impl CellWrite {
    pub fn manual(value: CellValue) -> Self {
        Self { ledger_reference: None, operation: Some(Operation::Manual(value)) }
    }

    pub fn automatic() -> Self {
        Self { ledger_reference: None, operation: Some(Operation::Automatic(Empty {})) }
    }

    /// The plain value for an ordinary column or a strict result assertion.
    pub fn plain_value(&self) -> Option<&CellValue> {
        match self.operation.as_ref()? {
            Operation::Value(value) => Some(value),
            Operation::Manual(_) | Operation::Automatic(_) => None,
        }
    }
}

pub fn value_writes(
    values: impl IntoIterator<Item = (String, CellValue)>,
) -> std::collections::HashMap<String, CellWrite> {
    values.into_iter().map(|(name, value)| (name, value.into())).collect()
}

/// CSV has no mode column. A mapped blank requests the automatic source,
/// while a supplied value is manual even if it equals that source.
pub fn import_value_write(value: CellValue, overridable: bool) -> CellWrite {
    if !overridable {
        value.into()
    } else if matches!(value.kind, Some(Kind::Empty(_))) {
        CellWrite::automatic()
    } else {
        CellWrite::manual(value)
    }
}

/// Decode the raw enum without silently defaulting an unknown source.
pub fn override_source(value: &ValueOverride) -> Result<OverrideSource, String> {
    match OverrideSource::try_from(value.source) {
        Ok(
            source @ (OverrideSource::Script
            | OverrideSource::CopiedLinkedValue
            | OverrideSource::ExchangeRate
            | OverrideSource::QuantityLedger),
        ) => Ok(source),
        _ => Err(format!("Invalid override source for '{}'", value.column)),
    }
}

pub fn accepted_link_value(id: i64, version: i64) -> Result<CellValue, String> {
    if id <= 0 || version <= 0 {
        return Err("Selected link id and version must be positive".into());
    }
    Ok(CellValue {
        kind: Some(Kind::Link(LinkValue {
            id,
            version: Some(version),
        })),
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn override_source_is_required_and_must_be_known() {
        for source in [0, -1, 5] {
            assert!(override_source(&ValueOverride { source, ..Default::default() }).is_err());
        }
        for source in [OverrideSource::Script, OverrideSource::CopiedLinkedValue, OverrideSource::ExchangeRate, OverrideSource::QuantityLedger] {
            let value = ValueOverride { source: source as i32, ..Default::default() };
            assert_eq!(override_source(&value), Ok(source));
        }
    }

    #[test]
    fn ledger_reference_distinguishes_unseen_empty_and_reviewed_streams() {
        use crate::proto::kompress::common::LedgerReference;
        use prost::Message;
        for reference in [None, Some(LedgerReference { entry_id: None }), Some(LedgerReference { entry_id: Some(i64::MAX) })] {
            let write = CellWrite { ledger_reference: reference, ..CellWrite::automatic() };
            assert_eq!(CellWrite::decode(write.encode_to_vec().as_slice()).unwrap(), write);
        }
    }

    #[test]
    fn writes_round_trip_without_turning_empty_values_into_automatic_instructions() {
        use prost::Message;
        let empty = CellValue { kind: Some(Kind::Empty(Empty {})) };
        let plain = CellWrite::from(empty.clone());
        let manual = CellWrite::manual(empty.clone());
        let automatic = CellWrite::automatic();
        assert_ne!(plain, manual);
        assert_ne!(manual, automatic);
        assert_eq!(plain.plain_value(), Some(&empty));
        assert_eq!(manual.plain_value(), None);
        for write in [plain, manual, automatic] {
            let bytes = write.encode_to_vec();
            assert_eq!(CellWrite::decode(bytes.as_slice()).unwrap(), write);
            assert!(CellValue::decode(bytes.as_slice()).unwrap().kind.is_none());
        }
        assert!(CellWrite::decode(empty.encode_to_vec().as_slice()).unwrap().operation.is_none());
    }

    #[test]
    fn column_kind_controls_module_values() {
        let ty = FieldType::parse("account").unwrap();
        assert_eq!(convert_input_value("42", CellKind::Integer, &ty, "").unwrap().kind, Some(Kind::Integer(42)));
        assert_eq!(convert_input_value("42", CellKind::Text, &ty, "").unwrap().kind, Some(Kind::Text("42".into())));
        assert!(convert_input_value("", CellKind::Unspecified, &ty, "").is_err());
        assert!(convert_input_value("42", CellKind::Unspecified, &ty, "").is_err());
    }

    #[test]
    fn typed_scalars_and_ranges() {
        assert_eq!(
            convert_input_value("", CellKind::Integer, &FieldType::Int, "").unwrap().kind,
            Some(Kind::Empty(Empty {}))
        );
        for raw in ["true", "T", "yes", "Y", "1"] {
            assert_eq!(parse_boolean_input(raw), Some(true));
        }
        for raw in ["false", "F", "no", "N", "0"] {
            assert_eq!(parse_boolean_input(raw), Some(false));
        }
        assert!(convert_input_value("maybe", CellKind::Boolean, &FieldType::Boolean, "").is_err());
        assert!(convert_input_value("2147483648", CellKind::Integer, &FieldType::Int, "").is_err());
        assert!(convert_input_value("9223372036854775808", CellKind::Integer, &FieldType::BigInt, "").is_err());
        assert_eq!(
            convert_input_value("9223372036854775807", CellKind::Integer, &FieldType::BigInt, "")
                .unwrap()
                .kind,
            Some(Kind::Integer(i64::MAX))
        );
        assert_eq!(
            convert_input_value("12.500", CellKind::Decimal, &FieldType::Numeric, "")
                .unwrap()
                .kind,
            Some(Kind::Decimal("12.500".into()))
        );
        assert!(convert_input_value("1e2", CellKind::Decimal, &FieldType::Numeric, "").is_err());
    }
    #[test]
    fn money_requires_currency_and_never_rounds() {
        assert!(convert_input_value("10", CellKind::Money, &FieldType::Money, "").is_err());
        for (raw, amount) in [("10.5", "10.50"), ("10.555", "10.555")] {
            let Some(Kind::Money(value)) = convert_input_value(raw, CellKind::Money, &FieldType::Money, "EUR")
                .unwrap()
                .kind
            else {
                panic!("money expected")
            };
            assert_eq!(value.amount, amount);
            assert_eq!(value.currency, "EUR");
        }
    }
    #[test]
    fn temporal_and_links() {
        for (ty, raw) in [
            ("date", "2026-10-22"),
            ("time", "12:30:00"),
            ("raw_datetime", "2026-10-22T12:30:00"),
            ("instant", "2026-10-22T12:30:00"),
            ("duration", "PT1H"),
            ("period", "P1M"),
        ] {
            let ty = FieldType::parse(ty).unwrap();
            assert!(matches!(
                convert_input_value(raw, CellKind::Temporal, &ty, "").unwrap().kind,
                Some(Kind::Temporal(_))
            ));
            assert!(convert_input_value("invalid", CellKind::Temporal, &ty, "").is_err());
        }
        assert_eq!(
            accepted_link_value(i64::MAX, 3).unwrap().kind,
            Some(Kind::Link(LinkValue {
                id: i64::MAX,
                version: Some(3)
            }))
        );
        assert!(accepted_link_value(0, 1).is_err());
        assert!(convert_input_value("-1", CellKind::Link, &FieldType::Link("rows".into()), "").is_err());
    }
    #[test]
    fn text_and_link_inputs_keep_their_meaning() {
        assert_eq!(
            convert_input_value("  note  ", CellKind::Text, &FieldType::Text, "")
                .unwrap()
                .kind,
            Some(Kind::Text("  note  ".into()))
        );
        assert_eq!(
            convert_input_value("9007199254740993", CellKind::Link, &FieldType::Link("rows".into()), "")
                .unwrap()
                .kind,
            Some(Kind::Link(LinkValue {
                id: 9007199254740993,
                version: None
            }))
        );
        assert!(accepted_link_value(1, 0).is_err());
        assert!(convert_input_value("1.5", CellKind::Link, &FieldType::Link("rows".into()), "").is_err());
        assert!(convert_input_value("10", CellKind::Money, &FieldType::Money, "INVALID").is_err());
    }

    #[test]
    fn imported_links_keep_labels_for_the_server() {
        let link = FieldType::Link("customers".into());
        let import = |raw, links| convert_import_value(raw, CellKind::Link, &link, "", links);
        let id = Some(Kind::Link(LinkValue { id: 42, version: None }));
        assert_eq!(import("42", ImportedLinks::IdsOrLabels).unwrap().kind, id);
        assert_eq!(import("42", ImportedLinks::Ids).unwrap().kind, id);
        assert_eq!(import("42", ImportedLinks::Labels).unwrap().kind, Some(Kind::Text("42".into())));
        for links in [ImportedLinks::IdsOrLabels, ImportedLinks::Labels] {
            assert_eq!(import("KUPE SRO", links).unwrap().kind, Some(Kind::Text("KUPE SRO".into())));
        }
        assert!(import("KUPE SRO", ImportedLinks::Ids).is_err());
        assert!(import("0", ImportedLinks::IdsOrLabels).is_err());
        assert_eq!(import("", ImportedLinks::Labels).unwrap().kind, Some(Kind::Empty(Empty {})));
        let account = FieldType::parse("account").unwrap();
        assert_eq!(
            convert_import_value("221/20/1", CellKind::Text, &account, "", ImportedLinks::Ids).unwrap().kind,
            Some(Kind::Text("221/20/1".into()))
        );
    }

    #[test]
    fn temporal_values_use_jiff_standard_text() {
        let instant = FieldType::parse("instant").unwrap();
        for raw in ["2026-10-22T12:30:00Z", "2026-10-22T14:30:00+02:00"] {
            assert!(convert_input_value(raw, CellKind::Temporal, &instant, "").is_err());
        }
        for (ty, raw, expected) in [
            ("date", "2026-10-22", "2026-10-22"),
            ("time(3)", "12:30:00.123", "12:30:00.123"),
            ("raw_datetime", "2026-10-22 12:30:00", "2026-10-22T12:30:00"),
            (
                "instant",
                "2026-10-22 12:30:00",
                "2026-10-22T12:30:00",
            ),
        ] {
            assert_eq!(
                convert_input_value(raw, CellKind::Temporal, &FieldType::parse(ty).unwrap(), "")
                    .unwrap()
                    .kind,
                Some(Kind::Temporal(expected.into()))
            );
        }
    }
}

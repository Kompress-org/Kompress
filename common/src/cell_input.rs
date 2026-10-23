//! Turns user input into the column's typed row-write value.
use crate::field_type::FieldType;
use crate::proto::komp_ac::common::{CellKind, CellValue, Empty, LinkValue, cell_value::Kind};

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

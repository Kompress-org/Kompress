use super::*;
use crate::cell_input::convert_input_value;
use crate::proto::kompress::common::{LinkValue, Money, cell_value::Kind};
use rust_decimal::Decimal;

fn cell(kind: Kind) -> CellValue {
    CellValue { kind: Some(kind) }
}

fn ty(name: &str) -> FieldType {
    FieldType::parse(name).unwrap()
}

fn decimal(value: &str) -> ScriptValue {
    ScriptValue::Decimal(crate::decimal::parse_decimal_exact(value).unwrap())
}

fn eur(amount: &str) -> Kind {
    Kind::Money(Money {
        amount: amount.into(),
        currency: "EUR".into(),
    })
}

fn link(id: i64) -> Kind {
    Kind::Link(LinkValue { id, revision: None })
}

/// A value a script reads from a column writes back to a column of the same
/// type unchanged, so a script can copy it: a link into another link, a
/// module reference into another.
#[test]
fn a_value_read_from_a_column_writes_back_to_its_type() {
    for (field_type, cell_kind, currency, value) in [
        ("int", CellKind::Integer, None, Kind::Integer(-5)),
        ("bigint", CellKind::Integer, None, Kind::Integer(i64::MAX)),
        ("numeric", CellKind::Decimal, None, Kind::Decimal("12.50".into())),
        ("money", CellKind::Money, Some("EUR"), eur("10.50")),
        ("boolean", CellKind::Boolean, None, Kind::Boolean(true)),
        ("text", CellKind::Text, None, Kind::Text("note".into())),
        ("link(customers)", CellKind::Link, None, link(9_007_199_254_740_993)),
        ("phone_calling_code", CellKind::Integer, None, Kind::Integer(421)),
        ("accounting_table_ref", CellKind::Integer, None, Kind::Integer(7)),
        ("date", CellKind::Temporal, None, Kind::Temporal("2026-10-22".into())),
    ] {
        let field_type = ty(field_type);
        let read = ScriptValue::from_cell(&cell(value.clone()), Some(&field_type)).unwrap();
        assert_eq!(
            read.column_value(cell_kind, &field_type, currency).unwrap(),
            cell(value),
            "{field_type}"
        );
    }
}

#[test]
fn only_number_columns_read_integers_as_numbers() {
    let integer = cell(Kind::Integer(421));
    assert!(matches!(
        ScriptValue::from_cell(&integer, Some(&FieldType::Int)).unwrap(),
        ScriptValue::Decimal(value) if value == Decimal::from(421)
    ));
    for field_type in ["phone_calling_code", "accounting_table_ref"] {
        assert!(matches!(
            ScriptValue::from_cell(&integer, Some(&ty(field_type))).unwrap(),
            ScriptValue::Text(text) if text == "421"
        ));
    }
    // A count belongs to no column.
    assert!(matches!(
        ScriptValue::from_cell(&integer, None).unwrap(),
        ScriptValue::Decimal(_)
    ));
    assert!(matches!(
        ScriptValue::from_cell(&cell(link(3)), Some(&ty("link(customers)"))).unwrap(),
        ScriptValue::Text(text) if text == "3"
    ));
}

/// The text a form shows for a result, typed into the column, is the value
/// the server stores for that result.
#[test]
fn a_shown_result_saves_as_the_stored_result() {
    for (field_type, cell_kind, currency, result) in [
        ("int", CellKind::Integer, None, decimal("5.00")),
        ("numeric", CellKind::Decimal, None, decimal("2.50")),
        ("text", CellKind::Text, None, decimal("2.50")),
        ("text", CellKind::Text, None, ScriptValue::Boolean(false)),
        ("link(customers)", CellKind::Link, None, decimal("7.0")),
        ("link(customers)", CellKind::Link, None, ScriptValue::Text("7".into())),
        ("boolean", CellKind::Boolean, None, ScriptValue::Boolean(true)),
        ("money", CellKind::Money, Some("EUR"), ScriptValue::Money(
            crate::iso_money::money_from_strings("EUR", "10.5").unwrap(),
        )),
        ("text", CellKind::Text, None, ScriptValue::Empty),
    ] {
        let field_type = ty(field_type);
        let shown = result.clone().for_column(&field_type, currency).unwrap().text();
        let saved = convert_input_value(&shown, cell_kind, &field_type, currency.unwrap_or_default());
        let stored = result.column_value(cell_kind, &field_type, currency).unwrap();
        let same = match (saved.unwrap().kind.unwrap(), stored.kind.unwrap()) {
            (Kind::Money(saved), Kind::Money(stored)) => {
                crate::iso_money::money_from_proto(&saved) == crate::iso_money::money_from_proto(&stored)
            }
            (saved, stored) => saved == stored,
        };
        assert!(same, "{field_type}");
    }
}

#[test]
fn results_of_another_kind_are_refused() {
    let usd = ScriptValue::Money(crate::iso_money::money_from_strings("USD", "1").unwrap());
    for (field_type, currency, result) in [
        ("int", None, ScriptValue::Text("5".into())),
        ("int", None, decimal("1.5")),
        ("int", None, decimal("2147483648")),
        ("numeric", None, ScriptValue::Boolean(true)),
        ("boolean", None, decimal("1")),
        ("boolean", None, ScriptValue::Text("true".into())),
        ("link(customers)", None, ScriptValue::Boolean(true)),
        ("link(customers)", None, decimal("1.5")),
        ("link(customers)", None, ScriptValue::Text("KUPE SRO".into())),
        ("link(customers)", None, decimal("0")),
        ("text", None, usd.clone()),
        ("money", Some("EUR"), usd),
        ("money", Some("EUR"), decimal("1")),
    ] {
        let field_type = ty(field_type);
        let cell_kind = match &field_type {
            FieldType::Int => CellKind::Integer,
            FieldType::Numeric => CellKind::Decimal,
            FieldType::Boolean => CellKind::Boolean,
            FieldType::Link(_) => CellKind::Link,
            FieldType::Money => CellKind::Money,
            _ => CellKind::Text,
        };
        assert!(
            result.clone().column_value(cell_kind, &field_type, currency).is_err(),
            "{result:?} into {field_type}"
        );
    }
}

/// Text typed into a form reads as the value saved from it reads.
#[test]
fn typed_text_reads_as_its_saved_value() {
    for (field_type, cell_kind, currency, raw) in [
        ("int", CellKind::Integer, "", "5"),
        ("numeric", CellKind::Decimal, "", "12.50"),
        ("money", CellKind::Money, "EUR", "10.5"),
        ("boolean", CellKind::Boolean, "", "yes"),
        ("link(customers)", CellKind::Link, "", "7"),
        ("phone_calling_code", CellKind::Integer, "", "421"),
        ("raw_datetime", CellKind::Temporal, "", "2026-10-22 12:30:00"),
        ("text", CellKind::Text, "", ""),
    ] {
        let field_type = ty(field_type);
        let currency = (!currency.is_empty()).then_some(currency);
        let typed = ScriptValue::from_input(raw, &field_type, currency).unwrap();
        let saved = convert_input_value(raw, cell_kind, &field_type, currency.unwrap_or_default()).unwrap();
        let read = ScriptValue::from_cell(&saved, Some(&field_type)).unwrap();
        assert_eq!(typed.text(), read.text(), "{field_type}");
        assert_eq!(
            std::mem::discriminant(&typed),
            std::mem::discriminant(&read),
            "{field_type}"
        );
    }
}

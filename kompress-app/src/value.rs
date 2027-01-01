use common::field_type::FieldType;
use common::proto::kompress::common::{CellKind, CellValue};
use common::proto::kompress::table_structure::TableStructureResponse;
use std::collections::HashMap;

pub use common::cell_input::accepted_link_value;

pub fn convert_input_value(raw: &str, cell_kind: CellKind, field_type: &FieldType, currency: &str, field: &str) -> Result<CellValue, String> {
    common::cell_input::convert_input_value(raw, cell_kind, field_type, currency)
        .map_err(|error| format!("Invalid value for '{field}': {error}"))
}

pub fn convert_and_validate_data(
    data: &HashMap<String, String>,
    schema: &TableStructureResponse,
) -> Result<HashMap<String, CellValue>, String> {
    data.iter().filter(|(field, _)| !schema.columns.iter().any(|column| {
        column.currency_fill == common::proto::kompress::common::CurrencyFill::LockedToSource as i32
            && column.currency_column == **field
    })).map(|(field, raw)| {
        let column = schema.columns.iter().find(|column| column.name == *field)
            .ok_or_else(|| format!("Unknown column '{field}'"))?;
        let field_type = FieldType::parse(&column.field_type).map_err(|error| error.to_string())?;
        let currency = common::money_layout::row_currency(column, |name| data.get(name).map(String::as_str));
        convert_input_value(raw, CellKind::try_from(column.cell_kind).map_err(|error| error.to_string())?, &field_type, currency, field).map(|value| (field.clone(), value))
    }).collect()
}

/// The form row a script snapshot is hydrated from. Read-only values stay in
/// it, since a projected link can lead to another script input; only the
/// row's own identity and columns of no known kind are left out.
pub fn convert_hydration_data(
    data: &HashMap<String, String>,
    schema: &TableStructureResponse,
) -> Result<HashMap<String, CellValue>, String> {
    let mut inputs = data.clone();
    for column in &schema.columns {
        if column.is_primary_key
            || column.cell_kind == CellKind::Unspecified as i32
            || matches!(column.name.as_str(), "id" | "created_at" | "row_revision")
        {
            inputs.remove(&column.name);
        }
    }
    convert_and_validate_data(&inputs, schema)
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::proto::kompress::common::cell_value::Kind;
    use common::proto::kompress::table_structure::TableColumn;

    #[test]
    fn row_writes_use_column_kinds_and_reject_missing_metadata() {
        let mut schema = TableStructureResponse { columns: vec![
            TableColumn { name: "account".into(), field_type: "account".into(), cell_kind: CellKind::Text as i32, ..Default::default() },
            TableColumn { name: "amount".into(), field_type: "money".into(), currency: "EUR".into(), cell_kind: CellKind::Money as i32, ..Default::default() },
            TableColumn { name: "quantity".into(), field_type: "numeric".into(), cell_kind: CellKind::Decimal as i32, ..Default::default() },
        ] };
        let data = HashMap::from([
            ("account".into(), "1015".into()),
            ("amount".into(), "10.555".into()),
            ("quantity".into(), "9007199254740993.125".into()),
        ]);
        let row = convert_and_validate_data(&data, &schema).unwrap();
        assert_eq!(row["account"].kind, Some(Kind::Text("1015".into())));
        assert_eq!(row["quantity"].kind, Some(Kind::Decimal("9007199254740993.125".into())));
        let Some(Kind::Money(money)) = &row["amount"].kind else {
            panic!("money expected")
        };
        assert_eq!((&*money.amount, &*money.currency), ("10.555", "EUR"));
        schema.columns[0].cell_kind = CellKind::Unspecified as i32;
        assert!(convert_and_validate_data(&data, &schema).is_err());
        schema.columns[0].cell_kind = 99;
        assert!(convert_and_validate_data(&data, &schema).is_err());
        schema.columns.remove(0);
        assert!(convert_and_validate_data(&data, &schema).is_err());
    }

    #[test]
    fn source_currency_is_read_for_amounts_and_omitted_from_writes() {
        let schema = TableStructureResponse { columns: vec![
            TableColumn {
                name: "amount".into(), field_type: "money".into(), cell_kind: CellKind::Money as i32,
                currency_column: "Mena".into(),
                currency_fill: common::proto::kompress::common::CurrencyFill::LockedToSource as i32,
                currency_source_link: "account".into(), ..Default::default()
            },
        ] };
        let data = HashMap::from([("amount".into(), "10.50".into()), ("Mena".into(), "EUR".into())]);
        let row = convert_and_validate_data(&data, &schema).unwrap();
        assert_eq!(row.len(), 1);
        let Some(Kind::Money(money)) = &row["amount"].kind else { panic!("money expected") };
        assert_eq!(money.currency, "EUR");
        assert_eq!(convert_hydration_data(&data, &schema).unwrap(), row);
    }

    #[test]
    fn hydration_keeps_projected_values_and_omits_the_row_identity() {
        let schema = TableStructureResponse { columns: vec![
            TableColumn { name: "id".into(), is_primary_key: true, ..Default::default() },
            TableColumn { name: "summary".into(), read_only: true, ..Default::default() },
            TableColumn { name: "copied_customer".into(), field_type: "link(customers)".into(), read_only: true, cell_kind: CellKind::Link as i32, ..Default::default() },
            TableColumn { name: "quantity".into(), field_type: "numeric".into(), cell_kind: CellKind::Decimal as i32, ..Default::default() },
        ] };
        let data = HashMap::from([
            ("id".into(), "7".into()),
            ("summary".into(), "value".into()),
            ("copied_customer".into(), "12".into()),
            ("quantity".into(), "1.25".into()),
        ]);
        let row = convert_hydration_data(&data, &schema).unwrap();
        assert_eq!(row.len(), 2);
        assert_eq!(
            row["copied_customer"].kind,
            Some(Kind::Link(common::proto::kompress::common::LinkValue { id: 12, revision: None }))
        );
        assert_eq!(row["quantity"].kind, Some(Kind::Decimal("1.25".into())));
    }
}

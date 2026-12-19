pub mod money;
pub mod source_edit;
pub mod whitelist;
pub mod client_runtime;
pub mod formula;
mod references;
pub mod presence;

use crate::field_type::FieldType;
use crate::proto::kompress::common::{CellKind, CellValue};

#[derive(Clone, Debug)]
pub enum ScriptValue {
    Text(String),
    Decimal(rust_decimal::Decimal),
    Boolean(bool),
    Money(crate::iso_money::IsoMoney),
    Empty,
}

impl ScriptValue {
    pub fn into_steel_value(self) -> Result<steel::rvals::SteelVal, steel::rvals::SteelVal> {
        use steel::rvals::{IntoSteelVal, SteelVal};
        let result = match self {
            Self::Text(value) => return Ok(SteelVal::StringV(value.into())),
            Self::Boolean(value) => return Ok(SteelVal::BoolV(value)),
            Self::Decimal(value) => steel_decimal::ScriptDecimal::new(value).into_steelval(),
            Self::Money(value) => money::ScriptMoney::new(value).into_steelval(),
            Self::Empty => return Ok(SteelVal::Void),
        };
        result.map_err(|error| SteelVal::StringV(error.to_string().into()))
    }

    /// What a script reads for a value of a column of `field_type`. Numbers
    /// in number columns are decimals; every other value that is not a
    /// boolean or money, such as a date, a link or a module reference, is
    /// text, as it always was. A value of no column, such as a count, keeps
    /// its number: `field_type` is `None` for it.
    pub fn from_cell(
        value: &crate::proto::kompress::common::CellValue,
        field_type: Option<&FieldType>,
    ) -> Result<Self, String> {
        use crate::proto::kompress::common::cell_value::Kind;
        Ok(match value.kind.as_ref().ok_or("A cell value has no kind")? {
            Kind::AutomaticValue(_) | Kind::ManualValue(_) | Kind::ResetValue(_) => return Err("Override instructions are not cell values".into()),
            Kind::Empty(_) => Self::Empty,
            Kind::Text(value) if value.is_empty() => Self::Empty,
            Kind::Text(value) | Kind::Temporal(value) => Self::Text(value.clone()),
            Kind::Boolean(value) => Self::Boolean(*value),
            Kind::Integer(value) if field_type.is_none_or(FieldType::is_numeric) => {
                Self::Decimal(rust_decimal::Decimal::from(*value))
            }
            Kind::Integer(value) => Self::Text(value.to_string()),
            Kind::Decimal(value) => Self::Decimal(crate::decimal::parse_decimal_exact(value)?),
            Kind::Money(value) => Self::Money(crate::iso_money::money_from_proto(value)?),
            Kind::Link(link) => Self::Text(link.id.to_string()),
        })
    }

    /// What a script reads for text typed into a column of `field_type`: what
    /// [`Self::from_cell`] reads once the text is the column's value.
    pub fn from_input(raw: &str, field_type: &FieldType, currency: Option<&str>) -> Result<Self, String> {
        if raw.is_empty() {
            return Ok(Self::Empty);
        }
        if field_type.is_money() {
            let currency = currency.ok_or("Money script input has no currency")?;
            return crate::iso_money::money_from_strings(currency, raw).map(Self::Money);
        }
        if field_type.is_numeric() {
            return crate::decimal::parse_decimal_exact(raw).map(Self::Decimal);
        }
        if matches!(field_type, FieldType::Boolean) {
            return crate::cell_input::parse_boolean_input(raw)
                .map(Self::Boolean)
                .ok_or_else(|| format!("Invalid boolean script input: {raw}"));
        }
        if field_type.is_temporal() {
            let value = crate::cell_input::convert_input_value(raw, CellKind::Temporal, field_type, "")?;
            return Self::from_cell(&value, Some(field_type));
        }
        Ok(Self::Text(raw.to_string()))
    }

    /// A script result as a value of a column of `field_type`: the kind of
    /// value [`Self::from_cell`] reads from such a column, so a script can
    /// copy a value between columns of one type. A column read as text also
    /// takes a number or a boolean as the text it reads as; a link takes a
    /// whole number as its row id.
    pub fn for_column(self, field_type: &FieldType, currency: Option<&str>) -> Result<Self, String> {
        let mismatch = |value: &Self| format!("Script result {value:?} does not fit a {field_type} column");
        Ok(match self {
            Self::Empty => Self::Empty,
            Self::Money(money) if field_type.is_money() => {
                let code = money.currency().iso_alpha_code;
                if currency != Some(code) {
                    return Err(format!("Script result is in {code}, not in its column's currency"));
                }
                Self::Money(money)
            }
            value if field_type.is_money() => return Err(mismatch(&value)),
            Self::Decimal(value) if field_type.is_integer() => {
                if !value.is_integer() {
                    return Err(mismatch(&Self::Decimal(value)));
                }
                Self::Decimal(value.normalize())
            }
            Self::Decimal(value) if field_type.is_numeric() => Self::Decimal(value),
            value if field_type.is_numeric() => return Err(mismatch(&value)),
            Self::Boolean(value) if matches!(field_type, FieldType::Boolean) => Self::Boolean(value),
            value if matches!(field_type, FieldType::Boolean) => return Err(mismatch(&value)),
            value if field_type.link_target().is_some() => {
                let id = match &value {
                    Self::Decimal(id) if id.is_integer() => id.normalize().to_string(),
                    Self::Text(id) => id.clone(),
                    _ => return Err(mismatch(&value)),
                };
                if !id.parse::<i64>().is_ok_and(|id| id > 0) {
                    return Err(mismatch(&value));
                }
                Self::Text(id)
            }
            Self::Money(money) => return Err(mismatch(&Self::Money(money))),
            value => Self::Text(value.text()),
        })
    }

    /// A script result as the row-write value of a column of `field_type`
    /// that takes `cell_kind`, as the server stores it.
    pub fn column_value(
        self,
        cell_kind: CellKind,
        field_type: &FieldType,
        currency: Option<&str>,
    ) -> Result<CellValue, String> {
        use crate::proto::kompress::common::{Empty, cell_value::Kind};
        let currency_code = currency.unwrap_or_default();
        let kind = match (cell_kind, self.for_column(field_type, currency)?) {
            (_, Self::Empty) => Kind::Empty(Empty {}),
            (CellKind::Boolean, Self::Boolean(value)) => Kind::Boolean(value),
            (CellKind::Decimal, Self::Decimal(value)) => {
                Kind::Decimal(crate::decimal::format_decimal(&value))
            }
            (CellKind::Money, Self::Money(money)) => {
                Kind::Money(crate::iso_money::money_to_proto(&money))
            }
            // Text and whole numbers are read as the column reads typed text.
            (_, value @ (Self::Text(_) | Self::Decimal(_))) => {
                return crate::cell_input::convert_input_value(
                    &value.text(),
                    cell_kind,
                    field_type,
                    currency_code,
                );
            }
            (kind, value) => {
                return Err(format!("Script result {value:?} does not fit a {kind:?} column"));
            }
        };
        Ok(CellValue { kind: Some(kind) })
    }

    /// The text a form shows for a value. Typed into its column, it reads
    /// back as the value [`Self::column_value`] gives.
    pub fn text(&self) -> String {
        match self {
            Self::Text(text) => text.clone(),
            Self::Decimal(value) => crate::decimal::format_decimal(value),
            Self::Boolean(value) => value.to_string(),
            Self::Money(money) => crate::iso_money::money_text(money),
            Self::Empty => String::new(),
        }
    }
}

/// A script result rounded to the precision the script set. Money keeps its
/// amount: its column's rounding applies to it, and steel-decimal rounds only
/// its own values.
pub fn round_result(
    precision: steel_decimal::Precision,
    value: steel::rvals::SteelVal,
) -> Result<steel::rvals::SteelVal, String> {
    use steel::rvals::FromSteelVal;
    if money::ScriptMoney::from_steelval(&value).is_ok() {
        return Ok(value);
    }
    precision.apply(value).map_err(|error| error.to_string())
}

#[cfg(test)]
#[path = "script_value_tests.rs"]
mod script_value_tests;

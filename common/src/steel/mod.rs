pub mod money;
pub mod source_edit;
pub mod whitelist;
pub mod client_runtime;
mod references;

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

    /// The script input for a typed row value. An empty text is no value, and
    /// date-time and link values reach scripts as text, as they always have.
    pub fn from_cell(value: &crate::proto::komp_ac::common::CellValue) -> Result<Self, String> {
        use crate::proto::komp_ac::common::cell_value::Kind;
        Ok(match value.kind.as_ref().ok_or("A cell value has no kind")? {
            Kind::Empty(_) => Self::Empty,
            Kind::Text(value) if value.is_empty() => Self::Empty,
            Kind::Text(value) | Kind::Temporal(value) => Self::Text(value.clone()),
            Kind::Boolean(value) => Self::Boolean(*value),
            Kind::Integer(value) => Self::Decimal(rust_decimal::Decimal::from(*value)),
            Kind::Decimal(value) => Self::Decimal(crate::decimal::parse_decimal_exact(value)?),
            Kind::Money(value) => Self::Money(crate::iso_money::money_from_proto(value)?),
            Kind::Link(link) => Self::Text(link.id.to_string()),
        })
    }
}

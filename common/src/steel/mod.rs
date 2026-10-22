pub mod decimal;
pub mod decimal_transform;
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
            Self::Decimal(value) => decimal::ScriptDecimal::new(value).into_steelval(),
            Self::Money(value) => money::ScriptMoney::new(value).into_steelval(),
            Self::Empty => return Ok(SteelVal::Void),
        };
        result.map_err(|error| SteelVal::StringV(error.to_string().into()))
    }
}

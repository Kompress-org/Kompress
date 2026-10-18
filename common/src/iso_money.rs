use rust_decimal::Decimal;
use rusty_money::{Money, Round, iso};

use crate::money::MoneyRounding;

/// The canonical decimal spelling and currency validator live in `common` so the
/// client rejects exactly what this server rejects.
pub use crate::decimal::{format_decimal, parse_decimal_exact};
pub use crate::money::require_iso_currency_code;

pub type IsoMoney = Money<'static, iso::Currency>;

pub fn money_from_decimal(amount: Decimal, currency_code: &str) -> Result<IsoMoney, String> {
    Ok(IsoMoney::from_decimal(
        amount,
        require_iso_currency_code(currency_code)?,
    ))
}

pub fn money_from_strings(currency_code: &str, amount: &str) -> Result<IsoMoney, String> {
    money_from_decimal(parse_decimal_exact(amount)?, currency_code)
}

/// Parses a required protobuf money value.
pub fn money_from_proto(value: &crate::proto::komp_ac::common::Money) -> Result<IsoMoney, String> {
    money_from_strings(&value.currency, &value.amount)
}

pub fn optional_money_from_proto(
    value: Option<&crate::proto::komp_ac::common::Money>,
) -> Result<Option<IsoMoney>, String> {
    value.map(money_from_proto).transpose()
}

pub fn money_to_proto(value: &IsoMoney) -> crate::proto::komp_ac::common::Money {
    crate::proto::komp_ac::common::Money {
        amount: format_decimal(value.amount()),
        currency: value.currency().iso_alpha_code.to_owned(),
    }
}

pub fn optional_money_to_proto(
    value: Option<&IsoMoney>,
) -> Option<crate::proto::komp_ac::common::Money> {
    value.map(money_to_proto)
}

/// Money JSON uses the same amount and currency contract as protobuf.
pub mod serde {
    use super::*;
    use ::serde::{Deserialize, Deserializer, Serialize, Serializer, de::Error};

    #[derive(Serialize, Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Amount {
        #[serde(with = "crate::decimal::serde")]
        amount: Decimal,
        currency: String,
    }

    pub fn serialize<S: Serializer>(value: &IsoMoney, serializer: S) -> Result<S::Ok, S::Error> {
        Amount {
            amount: *value.amount(),
            currency: value.currency().iso_alpha_code.to_owned(),
        }
        .serialize(serializer)
    }

    pub fn to_value(value: &IsoMoney) -> serde_json::Value {
        serialize(value, serde_json::value::Serializer)
            .expect("Money contains only JSON strings")
    }

    pub fn deserialize<'de, D: Deserializer<'de>>(deserializer: D) -> Result<IsoMoney, D::Error> {
        let value = Amount::deserialize(deserializer)?;
        money_from_decimal(value.amount, &value.currency).map_err(D::Error::custom)
    }
}

pub fn round_money(money: IsoMoney, rounding: MoneyRounding) -> IsoMoney {
    match rounding {
        MoneyRounding::None => money,
        MoneyRounding::HalfUp => money.round(money.currency().exponent, Round::HalfUp),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug, ::serde::Serialize, ::serde::Deserialize)]
    struct Snapshot {
        #[serde(with = "super::serde")]
        money: IsoMoney,
        #[serde(with = "crate::decimal::serde")]
        quantity: Decimal,
    }

    #[test]
    fn proto_and_json_share_native_numbers_and_preserve_scale() {
        let value = money_from_strings("EUR", "1.50").unwrap();
        let proto = money_to_proto(&value);
        assert_eq!(proto.amount, "1.50");
        assert_eq!(proto.currency, "EUR");
        assert_eq!(money_from_proto(&proto).unwrap(), value);
        assert_eq!(optional_money_from_proto(None).unwrap(), None);
        assert_eq!(optional_money_to_proto(None), None);
        assert_eq!(optional_money_from_proto(Some(&proto)).unwrap(), Some(value));
        assert_eq!(optional_money_to_proto(Some(&value)), Some(proto));
        let json = serde_json::json!({ "money": { "amount": "+1.50", "currency": "EUR" }, "quantity": "1_000.00" });
        let snapshot: Snapshot = serde_json::from_value(json).unwrap();
        assert_eq!(snapshot.money, value);
        let json = serde_json::to_value(snapshot).unwrap();
        assert_eq!(json["money"]["amount"], "1.50");
        assert_eq!(json["quantity"], "1000.00");
    }

    #[test]
    fn money_boundaries_reject_bad_currency_and_inexact_amounts() {
        for (amount, currency) in [("1", "eur"), ("1", "AAA"), ("1e2", "EUR"), ("0.00000000000000000000000000001", "EUR")] {
            let proto = crate::proto::komp_ac::common::Money { amount: amount.into(), currency: currency.into() };
            assert!(money_from_proto(&proto).is_err());
            assert!(optional_money_from_proto(Some(&proto)).is_err());
            assert!(serde_json::from_value::<Snapshot>(serde_json::json!({ "money": proto, "quantity": "1" })).is_err());
        }
        assert!(serde_json::from_value::<Snapshot>(serde_json::json!({ "money": { "amount": 1, "currency": "EUR" }, "quantity": "1" })).is_err());
    }
}

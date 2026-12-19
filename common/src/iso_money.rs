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
pub fn money_from_proto(value: &crate::proto::kompress::common::Money) -> Result<IsoMoney, String> {
    money_from_strings(&value.currency, &value.amount)
}

/// Parses a protobuf money value that must be in `currency_code`. Money in
/// another currency is rejected, never relabelled.
pub fn money_from_proto_in(
    value: &crate::proto::kompress::common::Money,
    currency_code: &str,
) -> Result<IsoMoney, String> {
    let money = money_from_proto(value)?;
    if money.currency().iso_alpha_code != currency_code {
        return Err(format!(
            "Money is in {}, but {currency_code} is expected",
            money.currency().iso_alpha_code
        ));
    }
    Ok(money)
}

pub fn optional_money_from_proto(
    value: Option<&crate::proto::kompress::common::Money>,
) -> Result<Option<IsoMoney>, String> {
    value.map(money_from_proto).transpose()
}

pub fn money_to_proto(value: &IsoMoney) -> crate::proto::kompress::common::Money {
    crate::proto::kompress::common::Money {
        amount: money_text(value),
        currency: value.currency().iso_alpha_code.to_owned(),
    }
}

pub fn optional_money_to_proto(
    value: Option<&IsoMoney>,
) -> Option<crate::proto::kompress::common::Money> {
    value.map(money_to_proto)
}

/// The amount padded to its currency's decimals: `10.5` and `10.500` EUR are
/// `10.50`, `100` JPY stays `100`. Only trailing zeros are dropped and it never
/// rounds, so `10.505` EUR keeps its decimals. Stored amounts keep whatever
/// scale they have; money is written out in this form.
fn pad_to_currency(money: IsoMoney) -> IsoMoney {
    let mut amount = money.amount().normalize();
    let exponent = money.currency().exponent;
    if amount.scale() < exponent {
        amount.rescale(exponent);
    }
    IsoMoney::from_decimal(amount, money.currency())
}

/// Near the decimal limit, padding can stop short of the currency's exponent.
/// Check the output representation without changing the amount's stored scale.
pub fn can_pad_to_currency(money: &IsoMoney) -> bool {
    pad_to_currency(*money).amount().scale() >= money.currency().exponent
}

/// The amount as text, padded to its currency's decimals: `10.50` EUR. Every
/// amount that becomes text goes through this.
pub fn money_text(money: &IsoMoney) -> String {
    format_decimal(pad_to_currency(*money).amount())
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
            amount: *pad_to_currency(*value).amount(),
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

/// Rounds per the column's rule.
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
            let proto = crate::proto::kompress::common::Money { amount: amount.into(), currency: currency.into() };
            assert!(money_from_proto(&proto).is_err());
            assert!(optional_money_from_proto(Some(&proto)).is_err());
            assert!(serde_json::from_value::<Snapshot>(serde_json::json!({ "money": proto, "quantity": "1" })).is_err());
        }
        assert!(serde_json::from_value::<Snapshot>(serde_json::json!({ "money": { "amount": 1, "currency": "EUR" }, "quantity": "1" })).is_err());
    }

    #[test]
    fn money_read_in_a_currency_rejects_any_other_currency() {
        let proto = crate::proto::kompress::common::Money { amount: "10.50".into(), currency: "EUR".into() };
        assert_eq!(money_from_proto_in(&proto, "EUR").unwrap(), money_from_strings("EUR", "10.5").unwrap());
        for currency in ["USD", "eur", ""] {
            assert!(money_from_proto_in(&proto, currency).is_err());
        }
    }

    #[test]
    fn padding_capacity_depends_on_the_currency_and_preserves_input_scale() {
        let value = money_from_strings("EUR", "10.5").unwrap();
        assert!(can_pad_to_currency(&value));
        assert_eq!(money_text(&value), "10.50");
        assert_eq!(value.amount().scale(), 1);
        assert!(can_pad_to_currency(&money_from_strings("EUR", "10.505").unwrap()));
        assert!(can_pad_to_currency(&money_from_decimal(Decimal::MAX, "JPY").unwrap()));
        assert!(!can_pad_to_currency(&money_from_decimal(Decimal::MAX, "EUR").unwrap()));
    }

    #[test]
    fn money_is_written_padded_to_its_currency_decimals_and_never_rounded() {
        for (currency, amount, text) in [
            ("EUR", "10.5", "10.50"),
            ("EUR", "10", "10.00"),
            ("EUR", "-0.5", "-0.50"),
            ("EUR", "10.50", "10.50"),
            ("EUR", "10.555", "10.555"),
            ("EUR", "10.500", "10.50"),
            ("EUR", "10.5050", "10.505"),
            ("EUR", "-0.000", "0.00"),
            ("JPY", "100", "100"),
            ("JPY", "100.0", "100"),
            ("KWD", "1.5", "1.500"),
        ] {
            let money = money_from_strings(currency, amount).unwrap();
            assert_eq!(money_text(&money), text);
            assert_eq!(money_to_proto(&money).amount, text);
            assert_eq!(super::serde::to_value(&money)["amount"], text);
        }
        let rounded = round_money(money_from_strings("EUR", "10.555").unwrap(), MoneyRounding::HalfUp);
        assert_eq!(format_decimal(rounded.amount()), "10.56");
    }
}

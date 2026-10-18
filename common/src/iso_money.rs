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

pub fn round_money(money: IsoMoney, rounding: MoneyRounding) -> IsoMoney {
    match rounding {
        MoneyRounding::None => money,
        MoneyRounding::HalfUp => money.round(money.currency().exponent, Round::HalfUp),
    }
}

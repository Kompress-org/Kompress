//! What ledger-core assumes about rusty-money and rust_decimal.
//!
//! Nothing here is proven. Each function only calls the library, and Verus
//! takes its contract on trust, so every contract must state only what the
//! library really does. What the contract words mean is in `spec`.

use rust_decimal::Decimal;
use rusty_money::{MoneyError, Round, iso::Currency};
use vstd::prelude::*;

#[cfg(verus_keep_ghost)]
pub mod proofs;
#[cfg(verus_keep_ghost)]
mod spec;
#[cfg(verus_keep_ghost)]
pub use spec::*;

pub type IsoMoney = rusty_money::Money<'static, Currency>;

/// rusty-money's ISO money, opaque to Verus. All Verus knows about it is what
/// the functions below state.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Money(IsoMoney);

impl From<IsoMoney> for Money {
    fn from(money: IsoMoney) -> Self {
        Self(money)
    }
}

impl Money {
    pub fn iso(self) -> IsoMoney {
        self.0
    }
}

#[verus_verify(external_type_specification, external_body)]
#[allow(dead_code)]
pub struct ExDecimal(Decimal);

#[verus_verify(external_type_specification, external_body)]
#[allow(dead_code)]
pub struct ExCurrency(Currency);

#[verus_verify(external_type_specification, external_body)]
#[allow(dead_code)]
pub struct ExMoneyError(MoneyError);

#[verus_verify(external_type_specification, external_body)]
#[allow(dead_code)]
pub struct ExMoney(Money);

#[verus_verify(external_body)]
#[verus_spec(c =>
    ensures
        *c == currency(*m),
)]
pub fn currency_of(m: &Money) -> &'static Currency {
    m.0.currency()
}

/// rusty-money compares currencies with `PartialEq`; ISO currencies are
/// distinct statics, so equal means the same currency.
#[verus_verify(external_body)]
#[verus_spec(r =>
    ensures
        r == (currency(*m) == *c),
)]
pub fn has_currency(m: &Money, c: &'static Currency) -> bool {
    m.0.currency() == c
}

#[verus_verify(external_body)]
#[verus_spec(m =>
    ensures
        currency(m) == *c,
        value(m) == 0,
)]
pub fn zero(c: &'static Currency) -> Money {
    Money(IsoMoney::from_decimal(Decimal::ZERO, c))
}

#[verus_verify(external_body)]
#[verus_spec(r =>
    ensures
        r == (value(*m) == 0),
)]
pub fn is_zero(m: &Money) -> bool {
    m.0.is_zero()
}

/// `Money`'s `==`: same currency and same value, whatever the scale.
#[verus_verify(external_body)]
#[verus_spec(r =>
    ensures
        r == (currency(*a) == currency(*b) && value(*a) == value(*b)),
)]
pub fn same_money(a: &Money, b: &Money) -> bool {
    a == b
}

/// rusty-money `add`: rejects another currency, and rust_decimal's
/// `checked_add` is exact while the sum keeps every minor unit.
#[verus_verify(external_body)]
#[verus_spec(r =>
    ensures
        r matches Ok(sum) ==> currency(sum) == currency(*a) && currency(*a) == currency(b),
        currency(*a) == currency(b) && in_minor_units(*a) && in_minor_units(b)
            && within_exact_limit(value(*a) + value(b), currency(b))
            ==> (r matches Ok(sum) && value(sum) == value(*a) + value(b)),
)]
pub fn checked_add(a: &Money, b: Money) -> Result<Money, MoneyError> {
    a.0.add(b.0).map(Money)
}

/// rusty-money `sub`, on the same terms as `add`.
#[verus_verify(external_body)]
#[verus_spec(r =>
    ensures
        r matches Ok(difference) ==> currency(difference) == currency(*a) && currency(*a) == currency(b),
        currency(*a) == currency(b) && in_minor_units(*a) && in_minor_units(b)
            && within_exact_limit(value(*a) - value(b), currency(b))
            ==> (r matches Ok(difference) && value(difference) == value(*a) - value(b)),
)]
pub fn checked_sub(a: &Money, b: Money) -> Result<Money, MoneyError> {
    a.0.sub(b.0).map(Money)
}

/// rusty-money `round(exponent, Round::HalfUp)`, which is rust_decimal's
/// `MidpointAwayFromZero` at the currency's decimals.
#[verus_verify(external_body)]
#[verus_spec(r =>
    ensures
        currency(r) == currency(*m),
        value(r) == round_half_up(value(*m), minor_unit(currency(*m))),
)]
pub fn round_to_currency(m: &Money) -> Money {
    Money(m.0.round(m.0.currency().exponent, Round::HalfUp))
}

/// `money × multiply ÷ divide` in `to`, the way exchange-rate quotes convert:
/// rusty-money's `ExchangeRate` multiplies, then `div` divides.
#[verus_verify(external_body)]
#[verus_spec(r =>
    ensures
        r matches Ok(converted) ==> currency(converted) == *to && currency(*m) != *to
            && decimal_value(divide) != 0,
        r matches Ok(converted) ==> (quote_in_range(value(*m), decimal_value(multiply), decimal_value(divide))
            ==> abs(value(converted) * decimal_value(divide) - value(*m) * decimal_value(multiply))
                <= division_error() * (abs(decimal_value(divide)) + one())),
)]
pub fn convert(m: &Money, to: &'static Currency, multiply: Decimal, divide: Decimal) -> Result<Money, MoneyError> {
    rusty_money::ExchangeRate::new(m.0.currency(), to, multiply)
        .and_then(|rate| rate.convert(&m.0))
        .and_then(|converted| converted.div(divide))
        .map(Money)
}

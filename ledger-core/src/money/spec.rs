//! What the money contracts mean. Values are exact integers counted in 10^-28,
//! rust_decimal's finest step: 12.34 EUR has the value 12.34 * 10^28.

use rust_decimal::Decimal;
use rusty_money::iso::Currency;
use vstd::prelude::*;

use super::Money;

verus! {

pub open spec fn pow10(n: nat) -> int
    decreases n,
{
    if n == 0 { 1 } else { 10 * pow10((n - 1) as nat) }
}

pub open spec fn abs(x: int) -> int {
    if x < 0 { -x } else { x }
}

/// 1 in units of 10^-28.
pub open spec fn one() -> int {
    pow10(28)
}

/// A Decimal's exact value in units of 10^-28.
pub uninterp spec fn decimal_value(d: Decimal) -> int;

/// A currency's number of decimal places (rusty-money's `exponent`).
pub uninterp spec fn exponent(c: Currency) -> nat;

pub uninterp spec fn currency(m: Money) -> Currency;

/// The amount's exact value in units of 10^-28.
pub uninterp spec fn value(m: Money) -> int;

/// The currency's smallest unit, one cent for EUR, in units of 10^-28.
pub open spec fn minor_unit(c: Currency) -> int {
    pow10((28 - exponent(c)) as nat)
}

/// The amount has no more decimals than its currency allows.
pub open spec fn in_minor_units(m: Money) -> bool {
    value(m) % minor_unit(currency(m)) == 0
}

/// rust_decimal's largest mantissa, 2^96 - 1.
pub open spec fn max_mantissa() -> int {
    79_228_162_514_264_337_593_543_950_335
}

/// rust_decimal keeps every minor unit of a result up to this size; beyond it,
/// it rounds the result to fewer decimals.
pub open spec fn within_exact_limit(v: int, c: Currency) -> bool {
    abs(v) <= max_mantissa() * minor_unit(c)
}

/// Round half away from zero to a whole number of `unit`s.
pub open spec fn round_half_up(v: int, unit: int) -> int {
    if v >= 0 {
        ((v + unit / 2) / unit) * unit
    } else {
        -(((-v + unit / 2) / unit) * unit)
    }
}

/// How far rust_decimal's multiply and divide may each be from the exact
/// result: 10^-16, for results below 10^11.
pub open spec fn division_error() -> int {
    pow10(12)
}

/// The quote's exact result and the intermediate product both stay below
/// 10^11, where rust_decimal still keeps 16 decimals.
pub open spec fn quote_in_range(amount: int, multiply: int, divide: int) -> bool {
    &&& divide != 0
    &&& abs(amount * multiply) < pow10(11) * one() * one()
    &&& abs(amount * multiply) < pow10(11) * one() * abs(divide)
}

} // verus!

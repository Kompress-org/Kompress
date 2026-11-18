//! Converting journal lines into another currency.
//!
//! This is the code the server runs, with its contract above it. What the
//! contract words mean is in `spec`; the proofs behind it, and properties 8
//! and 9 about converted journals, are in `proofs`.

use rust_decimal::Decimal;
use rusty_money::{MoneyError, iso::Currency};
use vstd::prelude::*;

use crate::money::*;

#[cfg(verus_keep_ghost)]
pub mod proofs;
#[cfg(verus_keep_ghost)]
mod spec;
#[cfg(verus_keep_ghost)]
use proofs::*;
#[cfg(verus_keep_ghost)]
pub use spec::*;

/// Converts `m` into `to` at `multiply ÷ divide` and rounds half up to the
/// currency's decimals, as journal lines in a foreign currency are posted.
///
/// Property 8: the result is in whole minor units of `to` and within half a
/// minor unit, plus 10^-16, of the exact value.
#[verus_spec(r =>
    ensures
        r matches Ok(c) ==> currency(c) == *to && in_minor_units(c),
        r matches Ok(c) ==> (quote_in_range(value(*m), decimal_value(multiply), decimal_value(divide))
            ==> abs(value(c) * decimal_value(divide) - value(*m) * decimal_value(multiply))
                <= line_error(*to, decimal_value(divide))),
)]
pub fn convert_line(m: &Money, to: &'static Currency, multiply: Decimal, divide: Decimal) -> Result<Money, MoneyError> {
    let converted = match convert(m, to, multiply, divide) {
        Ok(converted) => converted,
        Err(error) => return Err(error),
    };
    let rounded = round_to_currency(&converted);
    proof! { lemma_rounded_line(converted, rounded, value(*m), decimal_value(multiply), decimal_value(divide)); }
    Ok(rounded)
}

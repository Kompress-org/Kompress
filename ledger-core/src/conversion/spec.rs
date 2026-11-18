//! What the conversion contracts mean.

use rusty_money::iso::Currency;
use vstd::prelude::*;

use crate::money::*;
use crate::posting::Side;

verus! {

/// How far one converted line may be from the exact `amount × multiply ÷
/// divide`, multiplied by `|divide|`: half a minor unit of `to` from rounding,
/// plus rust_decimal's multiply and divide error.
pub open spec fn line_error(to: Currency, divide: int) -> int {
    abs(divide) * (minor_unit(to) / 2) + division_error() * (abs(divide) + one())
}

/// Credit counts up, debit counts down.
pub open spec fn signed(side: Side, x: int) -> int {
    if side == Side::Credit { x } else { -x }
}

/// The balance of journal lines given as (side, original value, converted
/// value), before conversion.
pub open spec fn original_balance(lines: Seq<(Side, int, int)>) -> int
    decreases lines.len(),
{
    if lines.len() == 0 { 0 } else { original_balance(lines.drop_last()) + signed(lines.last().0, lines.last().1) }
}

/// The same lines' balance after conversion.
pub open spec fn converted_balance(lines: Seq<(Side, int, int)>) -> int
    decreases lines.len(),
{
    if lines.len() == 0 { 0 } else { converted_balance(lines.drop_last()) + signed(lines.last().0, lines.last().2) }
}

} // verus!

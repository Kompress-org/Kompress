//! Facts about rounding to a currency's minor unit.

use vstd::arithmetic::div_mod::{
    lemma_div_multiples_vanish_fancy, lemma_fundamental_div_mod, lemma_mod_multiples_basic, lemma_mod_pos_bound,
};
use vstd::arithmetic::mul::{lemma_mul_is_commutative, lemma_mul_unary_negation};
use vstd::prelude::*;

use super::spec::*;
use super::Money;

verus! {

pub proof fn lemma_pow10_positive(n: nat)
    ensures
        pow10(n) >= 1,
    decreases n,
{
    if n > 0 {
        lemma_pow10_positive((n - 1) as nat);
    }
}

pub proof fn lemma_minor_unit_positive(c: rusty_money::iso::Currency)
    ensures
        minor_unit(c) >= 1,
{
    lemma_pow10_positive((28 - exponent(c)) as nat);
}

/// Rounding to whole `unit`s keeps a value exactly when it already is whole.
pub proof fn lemma_round_keeps_exactly_whole_units(v: int, unit: int)
    requires
        unit >= 1,
    ensures
        round_half_up(v, unit) % unit == 0,
        (round_half_up(v, unit) == v) == (v % unit == 0),
{
    let h = unit / 2;
    let w = if v >= 0 { v } else { -v };
    let k = (w + h) / unit;
    lemma_mod_multiples_basic(k, unit);
    lemma_mod_multiples_basic(-k, unit);
    lemma_mul_unary_negation(k, unit);
    assert(round_half_up(v, unit) == if v >= 0 { k * unit } else { (-k) * unit });
    if v % unit == 0 {
        lemma_fundamental_div_mod(v, unit);
        let q = v / unit;
        lemma_mul_is_commutative(unit, q);
        lemma_mul_unary_negation(q, unit);
        let p = if v >= 0 { q } else { -q };
        assert(w == p * unit);
        lemma_mul_is_commutative(p, unit);
        lemma_div_multiples_vanish_fancy(p, h, unit);
        assert(k == p);
    }
}

/// Rounding money to its currency leaves it unchanged exactly when it already
/// fits the currency.
pub proof fn lemma_round_keeps_money_that_fits(m: Money)
    ensures
        (round_half_up(value(m), minor_unit(currency(m))) == value(m)) == in_minor_units(m),
{
    lemma_minor_unit_positive(currency(m));
    lemma_round_keeps_exactly_whole_units(value(m), minor_unit(currency(m)));
}

/// Half-up rounding moves a value by at most half a unit.
pub proof fn lemma_round_within_half(v: int, unit: int)
    requires
        unit >= 1,
    ensures
        abs(round_half_up(v, unit) - v) <= unit / 2,
{
    let h = unit / 2;
    let w = if v >= 0 { v } else { -v };
    lemma_fundamental_div_mod(w + h, unit);
    lemma_mod_pos_bound(w + h, unit);
    let k = (w + h) / unit;
    assert(w + h == unit * k + (w + h) % unit);
    assert(unit - h <= h + 1);
    assert(abs(k * unit - w) <= h) by (nonlinear_arith)
        requires
            w + h == unit * k + (w + h) % unit,
            0 <= (w + h) % unit < unit,
            unit - h <= h + 1,
            h >= 0;
}

} // verus!

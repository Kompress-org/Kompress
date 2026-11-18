//! The proof behind `convert_line`, and property 9: how far a converted
//! journal can be off, and that it really happens.

use vstd::prelude::*;

use super::spec::*;
use crate::money::proofs::{lemma_minor_unit_positive, lemma_round_keeps_exactly_whole_units, lemma_round_within_half};
use crate::money::*;
use crate::posting::Side;

verus! {

/// Property 8: rounding the converted amount keeps it within `line_error`.
pub proof fn lemma_rounded_line(converted: Money, rounded: Money, amount: int, multiply: int, divide: int)
    requires
        currency(rounded) == currency(converted),
        value(rounded) == round_half_up(value(converted), minor_unit(currency(converted))),
        quote_in_range(amount, multiply, divide) ==> abs(value(converted) * divide - amount * multiply)
            <= division_error() * (abs(divide) + one()),
    ensures
        in_minor_units(rounded),
        quote_in_range(amount, multiply, divide) ==> abs(value(rounded) * divide - amount * multiply)
            <= line_error(currency(converted), divide),
{
    let u = minor_unit(currency(converted));
    lemma_minor_unit_positive(currency(converted));
    lemma_round_keeps_exactly_whole_units(value(converted), u);
    lemma_round_within_half(value(converted), u);
    let q = value(converted);
    let r = value(rounded);
    let x = amount * multiply;
    assert(abs(r * divide - q * divide) <= abs(divide) * (u / 2)) by (nonlinear_arith)
        requires
            abs(r - q) <= u / 2;
    assert(abs(r * divide - x) <= abs(r * divide - q * divide) + abs(q * divide - x));
}

proof fn lemma_balance_error(lines: Seq<(Side, int, int)>, multiply: int, divide: int, per_line: int)
    requires
        forall|i: int| 0 <= i < lines.len() ==> abs(#[trigger] lines[i].2 * divide - lines[i].1 * multiply) <= per_line,
    ensures
        abs(converted_balance(lines) * divide - original_balance(lines) * multiply) <= lines.len() * per_line,
    decreases lines.len(),
{
    if lines.len() > 0 {
        let rest = lines.drop_last();
        assert forall|i: int| 0 <= i < rest.len() implies abs(#[trigger] rest[i].2 * divide - rest[i].1 * multiply) <= per_line by {
            assert(rest[i] == lines[i]);
        }
        lemma_balance_error(rest, multiply, divide, per_line);
        let last = lines.last();
        assert(last == lines[lines.len() - 1]);
        let c = converted_balance(rest);
        let o = original_balance(rest);
        let n = rest.len();
        let (x, y) = if last.0 == Side::Credit { (last.2, last.1) } else { (-last.2, -last.1) };
        assert(abs(x * divide - y * multiply) <= per_line) by (nonlinear_arith)
            requires
                abs(last.2 * divide - last.1 * multiply) <= per_line,
                (x == last.2 && y == last.1) || (x == -last.2 && y == -last.1);
        assert(abs((c + x) * divide - (o + y) * multiply) <= (n + 1) * per_line) by (nonlinear_arith)
            requires
                abs(c * divide - o * multiply) <= n * per_line,
                abs(x * divide - y * multiply) <= per_line;
    }
}

/// Property 9, the bound: when every line of a balanced journal is converted at
/// the same quote, each within `per_line` (`line_error` for `convert_line`),
/// the converted journal is off by at most `n × per_line ÷ |divide|`: about
/// half a minor unit per line.
pub proof fn lemma_converted_journal_gap(lines: Seq<(Side, int, int)>, multiply: int, divide: int, per_line: int)
    requires
        forall|i: int| 0 <= i < lines.len() ==> abs(#[trigger] lines[i].2 * divide - lines[i].1 * multiply) <= per_line,
        original_balance(lines) == 0,
    ensures
        abs(converted_balance(lines) * divide) <= lines.len() * per_line,
{
    lemma_balance_error(lines, multiply, divide, per_line);
}

/// Property 9, the gap is real: 70 CZK debit against 35 + 35 CZK credit at
/// 30 CZK per EUR. Whatever rust_decimal's division returns within its error,
/// the lines round to 2.33 EUR against 1.17 + 1.17 EUR, one cent apart.
pub proof fn lemma_cent_gap_happens(debit: int, credit1: int, credit2: int)
    requires
        // The unrounded converted values, as `convert` guarantees them for a
        // quote of 1 EUR (multiply) per 30 CZK (divide).
        abs(debit * (30 * one()) - (70 * one()) * one()) <= division_error() * (30 * one() + one()),
        abs(credit1 * (30 * one()) - (35 * one()) * one()) <= division_error() * (30 * one() + one()),
        abs(credit2 * (30 * one()) - (35 * one()) * one()) <= division_error() * (30 * one() + one()),
    ensures
        // EUR cents are 10^26 in units of 10^-28.
        round_half_up(debit, pow10(26)) == 233 * pow10(26),
        round_half_up(credit1, pow10(26)) == 117 * pow10(26),
        round_half_up(credit2, pow10(26)) == 117 * pow10(26),
        round_half_up(credit1, pow10(26)) + round_half_up(credit2, pow10(26)) - round_half_up(debit, pow10(26))
            == pow10(26),
{
    assert(pow10(28) == 10_000_000_000_000_000_000_000_000_000) by (compute_only);
    assert(pow10(26) == 100_000_000_000_000_000_000_000_000) by (compute_only);
    assert(pow10(12) == 1_000_000_000_000) by (compute_only);
    let s = pow10(28);
    // In plain numbers: |q × 3·10^29 − x| ≤ 3.1·10^41, so each q is its exact
    // value give or take 1.1·10^12, far from any half cent.
    assert(debit * (30 * s) == debit * 300_000_000_000_000_000_000_000_000_000) by (nonlinear_arith)
        requires s == 10_000_000_000_000_000_000_000_000_000;
    assert(credit1 * (30 * s) == credit1 * 300_000_000_000_000_000_000_000_000_000) by (nonlinear_arith)
        requires s == 10_000_000_000_000_000_000_000_000_000;
    assert(credit2 * (30 * s) == credit2 * 300_000_000_000_000_000_000_000_000_000) by (nonlinear_arith)
        requires s == 10_000_000_000_000_000_000_000_000_000;
    assert((70 * s) * s == 7_000_000_000_000_000_000_000_000_000_000_000_000_000_000_000_000_000_000_000) by (nonlinear_arith)
        requires s == 10_000_000_000_000_000_000_000_000_000;
    assert((35 * s) * s == 3_500_000_000_000_000_000_000_000_000_000_000_000_000_000_000_000_000_000_000) by (nonlinear_arith)
        requires s == 10_000_000_000_000_000_000_000_000_000;
    assert(division_error() * (30 * s + s) == 310_000_000_000_000_000_000_000_000_000_000_000_000_000) by (nonlinear_arith)
        requires s == 10_000_000_000_000_000_000_000_000_000, division_error() == 1_000_000_000_000;
}

} // verus!

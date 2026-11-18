//! Journal lines, posting totals and balance.
//!
//! This is the code the server runs. Each function's contract sits above it;
//! what the contract words mean is in `spec`, the proofs behind them in
//! `proofs`.

use rusty_money::{MoneyError, iso::Currency};
use vstd::prelude::*;

use crate::money::*;

#[cfg(verus_keep_ghost)]
pub mod proofs;
#[cfg(verus_keep_ghost)]
mod spec;
#[cfg(verus_keep_ghost)]
use crate::money::proofs::*;
#[cfg(verus_keep_ghost)]
use proofs::*;
#[cfg(verus_keep_ghost)]
pub use spec::*;

#[verus_verify]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Side {
    Debit,
    Credit,
}

/// A journal line's side and amount. A negative amount is a contra movement on
/// its own side. A line only exists when its amount has no more decimals than
/// its currency allows.
#[verus_verify]
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Line {
    side: Side,
    money: Money,
}

#[verus_verify]
impl Line {
    /// Property 1: a line is accepted exactly when its amount fits its currency.
    #[verus_spec(line =>
        ensures
            line matches Some(l) ==> l.spec_side() == side && l.spec_money() == money,
            line is Some <==> in_minor_units(money),
    )]
    pub fn new(side: Side, money: Money) -> Option<Line> {
        let rounded = round_to_currency(&money);
        proof! { lemma_round_keeps_money_that_fits(money); }
        if same_money(&rounded, &money) {
            Some(Line { side, money })
        } else {
            None
        }
    }

    #[verus_spec(side =>
        ensures
            side == self.spec_side(),
    )]
    pub fn side(&self) -> Side {
        self.side
    }

    #[verus_spec(money =>
        ensures
            money == self.spec_money(),
            in_minor_units(money),
    )]
    pub fn money(&self) -> Money {
        proof! { use_type_invariant(self); }
        self.money
    }
}

#[verus_verify]
#[derive(Clone, Copy, Debug)]
pub struct Totals {
    pub debit: Money,
    pub credit: Money,
}

#[verus_verify]
#[derive(Debug)]
pub enum SumError {
    /// The line at `index` is in another currency.
    CurrencyMismatch { index: usize },
    Money(MoneyError),
}

#[verus_verify]
#[derive(Debug)]
pub enum PostingError {
    Empty,
    NothingMoves,
    /// The line at `index` is in another currency than the first line.
    CurrencyMismatch { index: usize },
    Money(MoneyError),
}

// Loop contracts need the `verus!` form: the attribute form for loops only
// builds on nightly Rust.
verus! {

/// Adds up debit and credit of `lines`, all in `c`.
///
/// Property 2: totals exist only when every line is in `c`.
/// Property 3: they are the exact sums while the running totals stay where
/// rust_decimal adds exactly, and then the sum never fails; beyond that it
/// returns an error or rust_decimal's rounded sum, and it never panics.
pub fn sum_sides(lines: &[Line], c: &'static Currency) -> (r: Result<Totals, SumError>)
    ensures
        r matches Ok(t) ==> currency(t.debit) == *c && currency(t.credit) == *c && all_in(lines@, *c),
        r matches Ok(t) ==> (sums_fit(lines@, *c) ==> value(t.debit) == side_total(lines@, Side::Debit)
            && value(t.credit) == side_total(lines@, Side::Credit)),
        r matches Err(SumError::CurrencyMismatch { index }) ==> index < lines@.len()
            && currency(lines@[index as int].spec_money()) != *c,
        all_in(lines@, *c) && sums_fit(lines@, *c) ==> r is Ok,
{
    let mut debit = zero(c);
    let mut credit = zero(c);
    let mut i: usize = 0;
    while i < lines.len()
        invariant
            i <= lines@.len(),
            currency(debit) == *c,
            currency(credit) == *c,
            all_in(lines@.take(i as int), *c),
            forall|j: int| 0 <= j < i ==> in_minor_units(#[trigger] lines@[j].spec_money()),
            sums_fit(lines@, *c) ==> value(debit) == side_total(lines@.take(i as int), Side::Debit)
                && value(credit) == side_total(lines@.take(i as int), Side::Credit),
        decreases lines@.len() - i,
    {
        let line = lines[i];
        let money = line.money();
        if !has_currency(&money, c) {
            proof { assert(currency(lines@[i as int].spec_money()) != *c); }
            return Err(SumError::CurrencyMismatch { index: i });
        }
        proof { lemma_sum_step(lines@, i as int, *c); }
        match line.side() {
            Side::Debit => {
                debit = match checked_add(&debit, money) {
                    Ok(sum) => sum,
                    Err(error) => return Err(SumError::Money(error)),
                };
            }
            Side::Credit => {
                credit = match checked_add(&credit, money) {
                    Ok(sum) => sum,
                    Err(error) => return Err(SumError::Money(error)),
                };
            }
        }
        i += 1;
    }
    proof { assert(lines@.take(lines@.len() as int) =~= lines@); }
    Ok(Totals { debit, credit })
}

/// Checks a posting and adds it up.
///
/// Property 5: a valid posting has lines and moves something.
/// Properties 2 and 3 as in `sum_sides`, in the first line's currency.
pub fn validate(lines: &[Line]) -> (r: Result<Totals, PostingError>)
    ensures
        r is Ok ==> lines@.len() > 0 && moves_something(lines@),
        r matches Ok(t) ==> currency(t.credit) == currency(t.debit) && all_in(lines@, currency(t.debit)),
        r matches Ok(t) ==> (sums_fit(lines@, currency(t.debit)) ==> value(t.debit) == side_total(lines@, Side::Debit)
            && value(t.credit) == side_total(lines@, Side::Credit)),
        lines@.len() == 0 ==> r matches Err(PostingError::Empty),
        lines@.len() > 0 && !moves_something(lines@) ==> r matches Err(PostingError::NothingMoves),
        lines@.len() > 0 && moves_something(lines@) && all_in(lines@, currency(lines@[0].spec_money()))
            && sums_fit(lines@, currency(lines@[0].spec_money())) ==> r is Ok,
{
    if lines.len() == 0 {
        return Err(PostingError::Empty);
    }
    let mut moved = false;
    let mut i: usize = 0;
    while i < lines.len()
        invariant
            i <= lines@.len(),
            moved == exists|j: int| 0 <= j < i && value(#[trigger] lines@[j].spec_money()) != 0,
        decreases lines@.len() - i,
    {
        let money = lines[i].money();
        if !is_zero(&money) {
            moved = true;
        }
        i += 1;
    }
    if !moved {
        return Err(PostingError::NothingMoves);
    }
    let first = lines[0].money();
    let c = currency_of(&first);
    match sum_sides(lines, c) {
        Ok(totals) => Ok(totals),
        Err(SumError::CurrencyMismatch { index }) => Err(PostingError::CurrencyMismatch { index }),
        Err(SumError::Money(error)) => Err(PostingError::Money(error)),
    }
}

} // verus!

/// Property 4: the balance is credit minus debit, exact while it stays where
/// rust_decimal subtracts exactly.
#[verus_spec(r =>
    ensures
        r matches Ok(b) ==> currency(b) == currency(t.credit),
        currency(t.debit) == currency(t.credit) && in_minor_units(t.debit) && in_minor_units(t.credit)
            && within_exact_limit(value(t.credit) - value(t.debit), currency(t.debit))
            ==> (r matches Ok(b) && value(b) == value(t.credit) - value(t.debit)),
)]
pub fn balance(t: &Totals) -> Result<Money, MoneyError> {
    checked_sub(&t.credit, t.debit)
}

/// Properties 4, 7 and 10: balanced means debit equals credit. Posting
/// templates and journal closing accept only what this accepts.
#[verus_spec(r =>
    ensures
        r == (currency(t.debit) == currency(t.credit) && value(t.debit) == value(t.credit)),
)]
pub fn is_balanced(t: &Totals) -> bool {
    same_money(&t.debit, &t.credit)
}

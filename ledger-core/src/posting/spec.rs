//! What the posting contracts mean.

use rusty_money::iso::Currency;
use vstd::prelude::*;

use super::{Line, Side};
use crate::money::*;

verus! {

impl Line {
    #[verifier::type_invariant]
    pub(in crate::posting) open(in crate::posting) spec fn fits_currency(self) -> bool {
        in_minor_units(self.money)
    }

    pub open(in crate::posting) spec fn spec_side(self) -> Side {
        self.side
    }

    pub open(in crate::posting) spec fn spec_money(self) -> Money {
        self.money
    }
}

/// What `side` adds up to over `lines`.
pub open spec fn side_total(lines: Seq<Line>, side: Side) -> int
    decreases lines.len(),
{
    if lines.len() == 0 {
        0
    } else {
        side_total(lines.drop_last(), side) + if lines.last().spec_side() == side {
            value(lines.last().spec_money())
        } else {
            0
        }
    }
}

/// Credit minus debit.
pub open spec fn balance_of(lines: Seq<Line>) -> int {
    side_total(lines, Side::Credit) - side_total(lines, Side::Debit)
}

/// Every running total stays where rust_decimal adds exactly.
pub open spec fn sums_fit(lines: Seq<Line>, c: Currency) -> bool {
    forall|k: int|
        0 <= k <= lines.len() ==> within_exact_limit(#[trigger] side_total(lines.take(k), Side::Debit), c)
            && within_exact_limit(side_total(lines.take(k), Side::Credit), c)
}

pub open spec fn all_in(lines: Seq<Line>, c: Currency) -> bool {
    forall|i: int| 0 <= i < lines.len() ==> currency(#[trigger] lines[i].spec_money()) == c
}

pub open spec fn moves_something(lines: Seq<Line>) -> bool {
    exists|i: int| 0 <= i < lines.len() && value(#[trigger] lines[i].spec_money()) != 0
}

/// `reversed` is `lines` with every amount negated and every side kept, as a
/// storno posts it.
pub open spec fn reverses(reversed: Seq<Line>, lines: Seq<Line>) -> bool {
    &&& reversed.len() == lines.len()
    &&& forall|i: int|
        0 <= i < lines.len() ==> (#[trigger] reversed[i]).spec_side() == lines[i].spec_side()
            && value(reversed[i].spec_money()) == -value(lines[i].spec_money())
}

/// The lines of postings, one after another, as a journal holds them.
pub open spec fn joined(postings: Seq<Seq<Line>>) -> Seq<Line>
    decreases postings.len(),
{
    if postings.len() == 0 {
        Seq::empty()
    } else {
        joined(postings.drop_last()) + postings.last()
    }
}

} // verus!

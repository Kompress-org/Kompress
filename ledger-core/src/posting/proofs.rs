//! The proofs behind the posting contracts, and properties 4, 6 and 7 about
//! postings as a whole.

use rusty_money::iso::Currency;
use vstd::arithmetic::div_mod::{lemma_add_mod_noop, lemma_mod_multiples_basic};
use vstd::prelude::*;

use super::spec::*;
use super::{Line, Side};
use crate::money::proofs::lemma_minor_unit_positive;
use crate::money::*;

verus! {

/// What `sum_sides` needs to know when it adds line `i`.
pub proof fn lemma_sum_step(lines: Seq<Line>, i: int, c: Currency)
    requires
        0 <= i < lines.len(),
        all_in(lines.take(i), c),
        forall|j: int| 0 <= j < i ==> in_minor_units(#[trigger] lines[j].spec_money()),
        currency(lines[i].spec_money()) == c,
        in_minor_units(lines[i].spec_money()),
    ensures
        all_in(lines.take(i + 1), c),
        forall|j: int| 0 <= j < i + 1 ==> in_minor_units(#[trigger] lines[j].spec_money()),
        minor_unit(c) >= 1,
        side_total(lines.take(i), Side::Debit) % minor_unit(c) == 0,
        side_total(lines.take(i), Side::Credit) % minor_unit(c) == 0,
        side_total(lines.take(i + 1), Side::Debit) == side_total(lines.take(i), Side::Debit)
            + if lines[i].spec_side() == Side::Debit { value(lines[i].spec_money()) } else { 0 },
        side_total(lines.take(i + 1), Side::Credit) == side_total(lines.take(i), Side::Credit)
            + if lines[i].spec_side() == Side::Credit { value(lines[i].spec_money()) } else { 0 },
{
    let next = lines.take(i + 1);
    assert(next.drop_last() =~= lines.take(i));
    assert(next.last() == lines[i]);
    lemma_minor_unit_positive(c);
    assert forall|j: int| 0 <= j < i + 1 implies in_minor_units(#[trigger] lines[j].spec_money()) by {}
    lemma_total_in_minor_units(lines.take(i), Side::Debit, c);
    lemma_total_in_minor_units(lines.take(i), Side::Credit, c);
    assert(all_in(next, c)) by {
        assert forall|j: int| 0 <= j < next.len() implies currency(#[trigger] next[j].spec_money()) == c by {
            if j < i {
                assert(next[j] == lines.take(i)[j]);
            }
        }
    }
}

/// A sum of lines that fit their currency fits it too.
proof fn lemma_total_in_minor_units(lines: Seq<Line>, side: Side, c: Currency)
    requires
        all_in(lines, c),
        forall|j: int| 0 <= j < lines.len() ==> in_minor_units(#[trigger] lines[j].spec_money()),
        minor_unit(c) >= 1,
    ensures
        side_total(lines, side) % minor_unit(c) == 0,
    decreases lines.len(),
{
    lemma_mod_multiples_basic(0, minor_unit(c));
    if lines.len() > 0 {
        let rest = lines.drop_last();
        assert forall|j: int| 0 <= j < rest.len() implies currency(#[trigger] rest[j].spec_money()) == c
            && in_minor_units(rest[j].spec_money()) by {
            assert(rest[j] == lines[j]);
        }
        lemma_total_in_minor_units(rest, side, c);
        let last = lines.last();
        assert(last == lines[lines.len() - 1]);
        assert(currency(lines[lines.len() - 1].spec_money()) == c);
        assert(in_minor_units(lines[lines.len() - 1].spec_money()));
        let u = minor_unit(c);
        let a = side_total(rest, side);
        let b = if last.spec_side() == side { value(last.spec_money()) } else { 0 };
        assert(b % u == 0);
        assert(side_total(lines, side) == a + b);
        lemma_add_mod_noop(a, b, u);
    }
}

/// Property 4: a negative debit counts the same as the matching positive credit.
pub proof fn lemma_contra_debit_counts_as_credit(debit: Line, credit: Line)
    requires
        debit.spec_side() == Side::Debit,
        credit.spec_side() == Side::Credit,
        value(debit.spec_money()) == -value(credit.spec_money()),
    ensures
        balance_of(seq![debit]) == balance_of(seq![credit]),
{
    assert(seq![debit].drop_last() =~= Seq::<Line>::empty());
    assert(seq![credit].drop_last() =~= Seq::<Line>::empty());
}

proof fn lemma_reversed_side_total(reversed: Seq<Line>, lines: Seq<Line>, side: Side)
    requires
        reverses(reversed, lines),
    ensures
        side_total(reversed, side) == -side_total(lines, side),
    decreases lines.len(),
{
    if lines.len() > 0 {
        assert(reverses(reversed.drop_last(), lines.drop_last())) by {
            assert forall|i: int| 0 <= i < lines.len() - 1 implies
                (#[trigger] reversed.drop_last()[i]).spec_side() == lines.drop_last()[i].spec_side()
                && value(reversed.drop_last()[i].spec_money()) == -value(lines.drop_last()[i].spec_money()) by {
                assert(reversed.drop_last()[i] == reversed[i]);
                assert(lines.drop_last()[i] == lines[i]);
            }
        }
        lemma_reversed_side_total(reversed.drop_last(), lines.drop_last(), side);
        assert(reversed.last() == reversed[lines.len() - 1]);
    }
}

/// Property 6: negating every line of a posting negates its balance, so the
/// reversal of a balanced posting is balanced.
pub proof fn lemma_reversal_stays_balanced(reversed: Seq<Line>, lines: Seq<Line>)
    requires
        reverses(reversed, lines),
    ensures
        balance_of(reversed) == -balance_of(lines),
        balance_of(lines) == 0 ==> balance_of(reversed) == 0,
{
    lemma_reversed_side_total(reversed, lines, Side::Debit);
    lemma_reversed_side_total(reversed, lines, Side::Credit);
}

proof fn lemma_side_total_concat(a: Seq<Line>, b: Seq<Line>, side: Side)
    ensures
        side_total(a + b, side) == side_total(a, side) + side_total(b, side),
    decreases b.len(),
{
    if b.len() == 0 {
        assert(a + b =~= a);
    } else {
        assert((a + b).drop_last() =~= a + b.drop_last());
        assert((a + b).last() == b.last());
        lemma_side_total_concat(a, b.drop_last(), side);
    }
}

/// Property 7: a journal made of balanced postings is balanced. With
/// `sum_sides` adding it up exactly in the accounting currency, `is_balanced`
/// accepts it, so the journal can be closed.
pub proof fn lemma_balanced_postings_make_a_balanced_journal(postings: Seq<Seq<Line>>)
    requires
        forall|i: int| 0 <= i < postings.len() ==> balance_of(#[trigger] postings[i]) == 0,
    ensures
        balance_of(joined(postings)) == 0,
    decreases postings.len(),
{
    if postings.len() > 0 {
        let rest = postings.drop_last();
        assert forall|i: int| 0 <= i < rest.len() implies balance_of(#[trigger] rest[i]) == 0 by {
            assert(rest[i] == postings[i]);
        }
        lemma_balanced_postings_make_a_balanced_journal(rest);
        assert(balance_of(postings.last()) == 0) by {
            assert(postings.last() == postings[postings.len() - 1]);
        }
        lemma_side_total_concat(joined(rest), postings.last(), Side::Debit);
        lemma_side_total_concat(joined(rest), postings.last(), Side::Credit);
    }
}

} // verus!

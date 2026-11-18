# ledger-core findings

What moving double-entry logic into `ledger-core` and proving it with Verus
turned up. Newest at the bottom of each section.

Status words: **bug** (wrong books for a concrete input), **risk** (can go
wrong depending on data or callers), **note** (worth knowing, not wrong).

## Proven so far

- `Line::new`: a line exists only when its amount has no more decimals than its
  currency allows.
- `sum_sides`, `validate`: totals only in one currency; exact sums while below
  rust_decimal's exact limit; empty and all-zero postings rejected.
- `balance`, `is_balanced`: credit minus debit; balanced means equal totals.
- Correct input is never rejected: `Line::new` accepts exactly the amounts with
  no more decimals than their currency; `sum_sides` always succeeds for lines
  in its currency below rust_decimal's exact limit; `validate` always succeeds
  for a non-empty posting that moves something, in one currency, below that
  limit. So `refresh_journal_totals` can only fail on a stored line that has
  too many decimals or is in another currency.

## Trusted, not proven

- `money.rs` contracts describe rusty-money and rust_decimal. Not yet checked by
  tests against the real libraries.
- rust_decimal rounds sums beyond about 7.9·10^26 in the currency's units, so
  totals are exact only below that.
- The conversion error bound (10^-16 per multiply/divide) holds only for amounts
  and results below about 10^11.

## Findings

- **risk** FX journals can be one cent off per pair of lines after converting
  line by line (70 CZK = 35 + 35 CZK at 30 CZK/EUR gives 2.33 vs 2.34 EUR), and
  then cannot be closed. Already parked as the FX journal cent gap.
- **note** Two sign conventions: `ledger-core` balance is credit − debit,
  carry-forward computes debit − credit
  (`server/src/modules/accounting/periods/balance_carry_forward.rs:539`).
- **note** `refresh_journal_totals` now rejects stored lines with more decimals
  than their currency allows (it used to add them up silently).

### Audit 2026-11-18 (codex sol, checked by hand against the code)

- **bug** Renaming only a source row's journal does not move its posting.
  `unchanged_line` compares account, date, amount and FX options but not the
  journal, so the line stays in journal A while the row names journal B.
  `server/src/modules/accounting/posting/operations.rs:730`,
  `operations.rs:786`.
- **bug** Moving a changed source posting to another journal leaves the old
  journal's totals stale. `append_storno` writes the reversal into the new
  journal B (`operations.rs:767`), and `effective_journal_lines` hides the
  original and its reversal everywhere, whatever journal each is in
  (`server/src/modules/accounting/relations.rs:71`). Only B is refreshed
  (`insert_source_line`, `operations.rs:704`), so A keeps its old debit/credit
  and line count. B's raw lines no longer balance even when its effective totals
  do (−100 and +110 debit against 110 credit), and period balances read raw
  lines (`server/src/modules/accounting/periods/balances.rs:396`).
- **bug** Soft-deleting a reversal line keeps hiding the original. The
  `NOT EXISTS (… reversal.reverses_line_id = line.id)` filter in
  `effective_journal_lines` ignores `reversal.deleted`, and
  `soft_delete_journal_line` accepts reversal and source-generated lines
  (`server/src/modules/accounting/posting/journal.rs:749`). After
  `100, −100, 110` and deleting `−100`, journal totals say 110, raw lines and
  account tracking say 210.
- **bug** Very large amounts can falsely balance. `sum_sides` adds with
  rust_decimal, which rounds once a sum needs more than 96 bits; the proof only
  promised exact sums below that limit. EUR debit
  `792281625142643375935439503.35` + `0.01` against credit
  `792281625142643375935439503.4` closes as balanced although credits exceed
  debits by 0.04 (`server/src/modules/accounting/posting/double_entry.rs:387`
  test shows the rounding). Unrealistic amounts, but the books are wrong.
  Open; the server test `journal_totals_follow_native_decimal_precision`
  asserts this rounding.
- **bug** Revaluation drops currencies when one account holds several. Basic
  carry-forward deliberately keeps every currency on a combined account
  (`server/src/modules/carry_accounts/engine.rs:297`), but revaluation keys
  quantities by account only, so the last currency wins
  (`server/src/modules/accounting/periods/revaluation.rs:862`). GBP 100 (EUR
  120) + USD 100 (EUR 90) on one account at unchanged rates posts a false
  EUR 120 loss.
- **risk** A source storno keeps the original posting date but goes into the
  journal chosen for the new date, so the line can sit in a journal of another
  period (`operations.rs:767`).
- **risk** Manual carry hooks `store_after_close` and `clear_after_reopen` skip
  `guard_change`, so closing or reopening a source period can rewrite a closed
  or approved target's opening books
  (`server/src/modules/carry_manual/rules.rs:2441`, `rules.rs:2482`).
- **risk** A failed manual carry-forward is rolled back to a savepoint, logged
  and reported as success, so a period can close without its target opening
  journals (`server/src/modules/carry_manual/rules.rs:2436`).
- **risk** Revaluation does not check account classes: an adjustment account
  classified as an expense is cleared again by profit/loss
  (`server/src/modules/accounting/periods/revaluation.rs:724`).
- **risk** Closing a year directly closes its months with
  `AnnualFinalization`, which skips month-end revaluation
  (`server/src/modules/accounting/periods/closing.rs:260`,
  `server/src/modules/accounting/periods/lifecycle.rs:354`).
- **risk** FX preview and save take separate quotes, so a saved amount can
  differ from the planned one if the rate selection changes in between
  (`operations.rs:227`, `operations.rs:583`).
- **risk** A template is checked for balance before insertion; cash rounding
  and computed columns added during insertion are not re-checked
  (`server/src/modules/posting_templates/apply.rs:175`).
- **note** The database already guards every line write: a trigger locks the
  journal and rejects changes to closed journals; closed journals must have
  equal cached totals. Period mutability, currency and posting validation are
  Rust-only
  (`server/migrations/modules/accounting/20260720113853_create_double_entry_accounting.sql:72`).
- **note** Generated journals (profit/loss, revaluation, carry-forward) skip
  `PostingPlan::validate`; they are balanced by construction as equal
  debit/credit pairs.

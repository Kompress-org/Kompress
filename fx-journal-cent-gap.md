# Known gap: converted journals can be 0.01 off

Status: we want to fix this but don't know how yet. Parked on 2026-11-02.

## Problem

Each journal line is converted and rounded half-up on its own
(`server/src/modules/accounting/posting/journal.rs`), so the lines may not add up
afterwards. The journal posts, but it can't be closed, because closing requires
debit = credit.

Found by reading the code. Not reproduced yet.

| 70 CZK at 30 CZK/EUR | CZK | EUR |
|---|---|---|
| Debit | 70 | 2.33 |
| Credit | 35 | 1.17 |
| Credit | 35 | 1.17 |
| **Total credit** | 70 | 2.34 |

## What the law says

Accounting act 431/2002 says nothing about this that we could find:

- § 8: the books must be correct, complete, verifiable and understandable.
- § 11(3): a fact that belongs in the books may not be hidden or left out.
- § 24(2): convert at the ECB or NBS reference rate.
- Nothing on a 0.01 difference, on how to round a conversion, or on which account
  takes the leftover cent.

Only about two thirds of the act and excerpts of the Ministry's *postupy účtovania*
(23054/2002-92) were read, so the rule may still be there.

## Candidate fix, not decided

Book the leftover cent to 563 / 663 (exchange loss / gain). Guidance uses these for
exchange differences, but none of it covers a conversion rounding cent directly.
548 / 648 appear in guidance only for cash payment rounding.

An accountant or the full *postupy účtovania* text has to settle it.

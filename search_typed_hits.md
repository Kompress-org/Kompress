# Search returns rows the same way GetTableData does

## What we are doing

Making money padded to its currency's decimals everywhere the server stores or
writes it: `10.5` EUR is stored and returned as `10.50`, never rounded.

Done (uncompiled, in the working tree):

- `common::iso_money`: `pad_to_currency`, `money_text`; `money_to_proto`, the
  money JSON serde and `round_money` pad.
- User tables: post/put pass money through `round_money`, which pads before
  binding.
- Module tables: every direct money bind goes through
  `stored_money::stored_amount` (journal lines and totals, period balances,
  profit/loss, revaluation, carry-forward, account projections, quantity
  ledger, single-entry, bank allocations, pricing decisions, inventory results,
  exchange-rate conversions).
- Reads and reports: every money-to-text conversion uses `money_text`.

The search index keeps normalized keys (`10.5`) on purpose, so a search for
`10.5` or `10.50`, with or without a column, finds the row. That is a lookup
key and never reaches anyone as an amount.

## The problem

Search does not read rows the way `GetTableData` does. It loads them with its
own untyped reader:

```
GetTableData                              search
money    StoredDecimal → IsoMoney         to_jsonb → JSON number → f64
         → money_text  "10.50"            → "10.5"; large amounts lose digits
temporal jiff_sqlx → jiff, user zone      Postgres writes the JSON text
```

The three loaders:

- `search/src/lib.rs:1273` `fetch_ordered_rows` (grid / listing)
- `search/src/lib.rs:1555` `run_search` (full-text hits)
- `search/src/lib.rs:1716` `fetch_ordered_candidate_rows` (ordered hits)
- `server/src/search/structured/grpc.rs` (structured search; patches temporals
  by hand, forgot money)

Archived hits are fine: archive snapshots already hold numbers as text.

Search hits are used as data, not only displayed:

| Where | Effect |
|---|---|
| Grid, pickers, search list (both clients) | Shows `10.5` instead of `10.50` |
| Printed invoice lines (`client-gui2` `PrintPage.tsx:295`) | Line amounts on the document come from hits |
| Grid save (`client-gui2` `RecordGridView.tsx:588`) | Sends every field, including untouched hit values; a large amount damaged by f64 is saved |
| Form after selecting a hit | Fine: reloads with `GetTableData` |

Search returns row content at all because it is the only call that returns
many rows; `GetTableData` reads one row per call.

## The solution

Search only finds rows. The server reads their content with `GetTableData`'s
reader, so hits equal what `GetTableData` returns for the same row.

```
search ─► [(id, version, score/order)]           ids only, no to_jsonb
             │
             ▼
server ─► TableReadPlan (cached) + one batch query per page
          decode_column_value
            money    StoredDecimal → IsoMoney (rusty-money) → money_text
            temporal jiff_sqlx → jiff
            other    ::TEXT (exact; no money or time involved)
          bindings, option aliases, column visibility
             │
             ▼
hit.content_json / row_display_values  ==  GetTableData response
```

This follows the rules: temporals come from Postgres only through
`jiff_sqlx`, money only through rusty-money.

### Steps

1. Expose the batch row reader in `get_table_data.rs` (today
   `load_link_rows_batch`, used for linked rows) as a `pub(crate)` reader
   taking `(id, version)` pairs. It handles live rows and archived versions.
2. Batch module value bindings: `expose_output` per page instead of per row
   (see Speed).
3. The search crate returns ids, versions and scores only; remove its
   `to_jsonb` loaders.
4. `server/src/search/fulltext/grpc.rs` and `structured/grpc.rs` fill each page
   of hits from the batch reader; remove the hand-written temporal patch in
   structured search.
5. Test: save a row with money `10.5` EUR, a large numeric, an instant and a
   date; every search path returns a hit equal to `GetTableData`'s response,
   and a page of an accounting table loads with a fixed number of queries.

### Speed

| Step | Today | With the shared reader |
|---|---|---|
| Table metadata | 4–8 queries per table per request | Cached `TableReadPlan`, usually 0 |
| Row content | 1 batch query | 1 batch query |
| Decoding | Postgres builds JSON, Rust parses it | Binary column decode |
| Ordered listing | 1 query | ids + batch read, or 1 joined query |

The one risk: `GetTableData`'s accounting account binding runs a query per row
(`expose_account_output`, `external_account_for_id`). Search avoids it today
by reading the account path from the index (`expose_search_output`). Reused
naively, a 50-row ledger page would add 50 lookups. Batching bindings per page
(step 2) keeps it at one or two queries per page.

### To confirm while implementing

- Hit instants switch from UTC to the user's time zone, matching
  `GetTableData`.
- Module public projections added to hits (`fulltext/grpc.rs:106`) must match
  what `GetTableData` adds (`decorate_read_response`).

## Not in scope (clients)

- `client/src/pages/accounting/report.rs:576,668` use `format_decimal` on
  money.
- `client-gui2` `money_minimum` returns the amount as typed.
- `client-gui2` grid save sends untouched fields.
- TS code reading `content_json` may do arithmetic on values that become
  strings.

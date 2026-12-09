# Money and temporal cleanup

Target state:

- Money goes only through rusty-money, via `common::iso_money` (`IsoMoney`, `MoneyCalculation`). Nothing hand-rolled.
- Temporal values use only jiff. Temporal database values use only jiff_sqlx.
- client-gui2 is a Tauri app: Tauri does the parsing, validation and calculation, and TS only renders the results and sends input back.

Batches A–C were done on 2026-10-15. **None of the Rust was compiled.** No cached build with a matching feature set was confirmed, so under the disk rules nothing was built. The first `cargo check` may show small errors.

## Done

### A — money in Rust

- `common/src/iso_money.rs`: added `IsoMoney::from_minor_units` and `to_minor_units`. They wrap rusty-money's `try_from_minor` / `try_to_minor_units` and keep its typed `MoneyError`.
- TUI (`client/src/pages/accounting/{loader,model,report}.rs`, `client/src/pages/ledger.rs`): journal balances, the balanced check and revaluation amounts are parsed with `money_from_strings` in their own currency. The carry-forward report sums use `IsoMoney::add`, so a currency mismatch is an error instead of plain `Decimal` addition.
- Dependency loading (`server/src/tables_data/operations/put_table_data.rs`, `server/src/table_script/operations/hydrate.rs`): ordinary NUMERIC columns are now read with `stored_decimal::read_optional` instead of `::TEXT`, like money and temporal columns already were.
- Eshop (`server/src/modules/eshop/mapping.rs`): EUR cents go through rusty-money minor units in both directions. The hard-coded `×100` and scale 2 are gone. Overflow still maps to `out_of_range`, and fractional cents to `invalid_argument`.
- `client-gui2/src-tauri/Cargo.toml`: removed `rust_decimal` and `rusty-money`. Neither has a direct use, and `common` still brings in the same versions and features.

### B — GUI money through Tauri

- New `client-gui2/src-tauri/src/commands/money.rs` with the commands `decimal_parse`, `money_sum`, `money_minimum` and `single_entry_unclassified`, all backed by `common`'s money types. Rust tests are included but have not been run.
- Deleted TS money code:
  - `parts`, `minorUnits`, `minor`, `major` and `unclassified` in `singleEntryDrafts.ts`. The currency precision came from `Intl`; it now comes from rusty-money's currency exponent.
  - `sumDecimals` in `accounting.ts`.
  - `minimumAmount` in `bankReconciliation.ts`.
  - The totals in `carryForwardStreams.ts`.
- Callers now call Tauri:
  - `SingleEntryPostingLines.tsx`: the unclassified-balance preview.
  - `CarryForwardStreams.tsx`: stream totals through the new `components/accounting/MoneySum.tsx`, and the typed-amount check.
  - `BankTransactionReview.tsx`: the suggested allocation amount.
  - `RecordPage.tsx`: the decimal check on save.
- The TS tests for the deleted helpers were moved to Rust.

### C — temporal

- `last_connected_at` changed from Unix seconds to `Option<jiff::Timestamp>` in kompress-app, the TUI, Tauri and TS (`string | null`). A saved connections file that still holds a number will not load.
- Search-index outbox health (`server/src/search/fulltext/indexer.rs`): reads `CURRENT_TIMESTAMP` and `MIN(created_at)` as `jiff_sqlx::Timestamp` and logs the age as a jiff duration. The `EXTRACT(EPOCH …)::BIGINT` is gone.
- The Tauri client diagnostics log writes a standard jiff timestamp instead of `as_second()`.
- The idempotency cleanup test binds whole days through `make_interval(days => $2)` instead of the string `"8 days"`.
- The journal balance test reads `basis_date` and `rate_date` as `jiff_sqlx::Date` instead of `::TEXT`.

## Left

1. **Item 8: typed money in the server modules.** `server/src/modules/bank_reconciliation/model.rs` (`sum`, `subtract`, `signed`) and `server/src/modules/single_entry_accounting/model.rs` (`add`, `subtract`, `same`, `currency_amount`) take and return a bare `Decimal` plus a currency string. Every operation goes through `IsoMoney`, but the currency type is lost in between. These should carry `IsoMoney` from end to end.
2. **D: security policy durations.** The `*_seconds` columns should become `INTERVAL`, decoded through `PgInterval` into `SignedDuration`. `Policy` fields should become durations, the proto should get a duration type, and the GUI, TUI and descriptors should be updated together. The security panels would then stop multiplying by 86400.
3. **E: form-field checks through Tauri.** `client-gui2/src/lib/forms/semantics.ts` (`parseDecimalExact`, `diagnosticsFor`) still checks decimals, dates, times, email, IBAN, card numbers and GTINs in TS. The time regex accepts `99:99`, and date-times rely on `Date.parse`, including in `temporalInput.ts`. The Tauri crate already depends on `phonenumber`, `iban_validate`, `email_address`, `card-validate` and `gtin-validate`, but no source file uses them. The same batch also covers:
   - the duplicated duration display in `RatesPage`,
   - `calendarToday` in the date picker,
   - `toLocaleTimeString` in eshop notices.
4. **TS zero checks and exact decimals that remain:**
   - `isBalanced` in `client-gui2/src/lib/accountingWorkspace.ts`: a regex zero check with 10 callers.
   - The zero regex in `importedComparatives` in `singleEntryDrafts.ts`.
   - `client-gui2/src/lib/reporting/numbers.ts`: a BigInt decimal parser, compare (sorting) and half-up rounding for display.
5. **Not verified:**
   - No Rust build, check or test has run for this work.
   - The new `money.rs` was formatted by hand because `rustfmt` was denied.
   - `client-gui2/src/lib/bankReconciliation.test.ts` does not run under plain `node --test`: `temporal.ts` imports the `i18n` directory, which Node's ESM loader rejects. This failure was already there.

Intentional exceptions, not to change:

- JWT `iat` and TOTP use Unix seconds because their external specs require it.
- The TUI status-line spinner uses `SystemTime` only to pick an animation frame.

## Why these were skipped

- **Item 8.** Retyping both modules changes struct fields, storage reads and proto output at about 160 call sites. Without a compiler that almost certainly leaves a broken build, and the disk rules allow a build only when its cache is known to match. It needs one `cargo check -p server` loop against the existing target once the cache is confirmed or the disk cost is accepted.
- **Form-field checks (E).** `diagnosticsFor` runs synchronously:
  - at render time for every field in `RecordPage`,
  - inside the ag-grid cell validation,
  - inside carry mappings and form state.

  A Tauri call is async. Moving only the decimal case would still mean making that whole pipeline async, which is exactly the rework E needs for dates and the other field kinds, so it belongs with E. The direct `parseDecimalExact` calls outside that pipeline (save path, carry-forward typed amount) were moved to Tauri now.
- **`isBalanced`, `importedComparatives`, `reporting/numbers.ts`.** These were not in the agreed scope of B, which was the four money implementations and `parseDecimalExact`. `isBalanced` has 10 synchronous callers. `reporting/numbers.ts` backs synchronous chart and table sort comparators and localized display. The cleaner fix is probably the server sending these values already decided (balanced or not, formatted text) rather than a Tauri call per comparison, which is a separate decision.
- **D.** Not part of A–C. It breaks the proto contract for every client.
- **jiff's `serde` feature for `last_connected_at`.** No crate enables it, so turning it on would rebuild jiff and everything that depends on it. A small adapter in `kompress-app/src/connection_management/model.rs` uses jiff's own `Display` / `FromStr` instead.

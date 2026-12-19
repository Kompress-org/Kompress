# Exchange rates on records

## Share a rate

Enable exchange rates for the profile. Define **Invoice** on the invoice table with a fixed source currency or a row currency column, a target currency and a required date column. One side of the currency pair must be the accounting currency. You can save the header with its own quote even if all the amounts are on invoice lines.

For each money column, choose the rate to use. Net and Tax can both reference Invoice. During schema design, removing Net leaves Invoice available to Tax. The general restriction on removing columns from populated tables still applies. The rate cannot be removed while it has dependents. For an independent payment quote, define a second rate on the same pair. **Convert** can also create a rate while adding an amount.

A local rate has three selection fields and its own accepted quote. Each amount adds one converted value and one proof. Net, Tax and Total therefore need ten additional columns when they share one local rate.

Choose the automatic official rate, a specific official publication date, or a saved custom rate. You can also require the custom rate’s date to match a date you enter. Each converted amount has its own immutable proof showing the original and converted money, basis and rate dates, who accepted it, and the exact official observation or saved custom rate version.

## Edit or refresh a draft

Editing an amount keeps the accepted quote. Refreshing Invoice reviews every amount that uses it.

| Action | USD per EUR | Net in USD | Net in EUR | Tax in USD | Tax in EUR |
|---|---:|---:|---:|---:|---:|
| Save the draft | 1.10 | 110.00 | 100.00 | 22.00 | 20.00 |
| Edit Net | 1.10 | 220.00 | 200.00 | 22.00 | 20.00 |
| Refresh Invoice | 2.20 | 220.00 | 100.00 | 22.00 | 10.00 |

Use **Review rate refresh and edits** in the desktop record inspector or `:exchange-rates refresh Invoice` in the terminal. Use the rate column name. Review the affected records before confirming. A changed currency, basis date or rate selection also triggers a new lookup. Earlier proofs remain available. If a replacement is unavailable, the previous conversion stays in place. Record locks and accounting correction rules still apply.

## Review where a saved custom rate is used

In the desktop app, open a saved custom rate or select it in the grid and choose **Rate usage**. Compare the current rate version with the version each rate or amount uses. Only records you can view appear here. Counts update as you choose **Load more**.

Select eligible drafts and choose **Review selected**. Review the conversions and ledger effects for each record, then choose **Refresh this record** or **Skip**. Each confirmation applies to one draft and any affected records shown in its review. Locked, sealed and read-only records cannot be selected. Refresh inherited amounts on their owner.

## Owners, copies and history

On an owned table, choose **From owner** and select the rate on the owner. The currency pair must match. The child uses the owner’s accepted quote and basis date without a local date column. Select or refresh the rate on the owner. The save includes affected descendants and fails as a whole if an affected record is locked or you lack access.

Duplicates keep the quote or waiting state when the selection, currency and basis date stay the same. **Refresh copied fields and exchange rates** retries pending conversions and looks up current rates. Inherited amounts follow the new owner. A restore uses the historical quote or waiting state. Include affected owned records when restoring the owner. New conversions get new proofs.

## Resolve missing rates

Open **Pending conversions** or run `:healthcheck`. Wait for publication or synchronization, choose a supported source or saved custom rate, or resolve the owner’s rate. Save the record again to accept an available quote. Importing rates alone leaves records unchanged. Waiting amounts block period close through the closing date.

Steel rejects related money sums, minima and maxima if any included amount still needs conversion. Empty originals and amounts already in the target currency need no quote. Scripts and ledger postings run before conversion. If conversion would then change one of their inputs, the save fails to avoid stale results or repeated effects. Use the original amount or calculate on a separate record after conversion.

## Follow-up work

- [TODO #40, recalculate dependent scripts during review](https://git.farmeris.sk/filipriec/Kompress/issues/40). A blocked save keeps the draft open. Inspect the affected calculation before trying the refresh again. No script or posting is replayed automatically.
- [TODO #41, reconcile rounding differences](https://git.farmeris.sk/filipriec/Kompress/issues/41). Inspect the short side of an unbalanced journal and its lines. A difference of one cent does not establish a rounding error. Closing still requires a balanced journal. No correction account or adjustment is chosen automatically.

## Schema rollout

Profile blueprints use version 6 only. Each rate is a copied link to `rate_evidence` with an `exchange_rate` definition. Each converted money column references its rate by name. A minimal fixed-currency example follows.

```json
[
  { "name": "Issued", "field_type": "date", "required": true },
  { "name": "Invoice", "field_type": "link(rate_evidence)", "link_mode": "Copied",
    "exchange_rate": { "source_currency": "USD", "target_currency": "EUR", "date_column": "Issued" } },
  { "name": "Net", "field_type": "money", "currency": "USD", "conversion": { "rate_column": "Invoice" } },
  { "name": "Tax", "field_type": "money", "currency": "USD", "conversion": { "rate_column": "Invoice" } }
]
```

On an owned table replace `date_column` with `owner_rate_column` naming the owner's rate. Use `source_currency_column` instead of `source_currency` when the currency varies by row.

The preproduction schema is defined by the current migrations. Use a fresh database and matching clients and server. Earlier blueprints and inline conversion settings are rejected. There is no automatic upgrade migration.

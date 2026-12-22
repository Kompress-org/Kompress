# Exchange rates on records

## Share a rate

Enable exchange rates for the profile. Define **Invoice** on the invoice table with a fixed source currency or a row currency column, a target currency and a required date column. One side of the currency pair must be the accounting currency. You can save the header with its own quote even if all the amounts are on invoice lines.

For each money column, choose the rate to use. Net and Tax can both reference Invoice. During schema design, removing Net leaves Invoice available to Tax. The general restriction on removing columns from populated tables still applies. The rate cannot be removed while it has dependents. For an independent payment quote, define a second rate on the same pair. **Convert** can also create a rate while adding an amount.

A local rate has three selection fields and its own accepted quote. Each amount adds two columns, one for the target amount and one for the conversion proof. Net, Tax and Total therefore need ten additional columns when they share one local rate.

Choose the automatic official rate, a specific official publication date, or a saved custom rate. You can also require the custom rate’s date to match a date you enter. Each converted amount has its own immutable proof showing the original and converted money, basis and rate dates, who accepted it, and the exact official observation or saved custom rate version.

## Edit or refresh a draft

Editing an amount keeps the accepted quote. Refreshing Invoice reviews every amount that uses it.

| Action | USD per EUR | Net in USD | Net in EUR | Tax in USD | Tax in EUR |
|---|---:|---:|---:|---:|---:|
| Save the draft | 1.10 | 110.00 | 100.00 | 22.00 | 20.00 |
| Edit Net | 1.10 | 220.00 | 200.00 | 22.00 | 20.00 |
| Refresh Invoice | 2.20 | 220.00 | 100.00 | 22.00 | 10.00 |

Use **Review rate refresh and edits** in the desktop record inspector or `:exchange-rates refresh Invoice` in the terminal. Use the rate column name. A changed currency, basis date or rate selection also triggers a new lookup. Earlier proofs remain available. If a replacement is unavailable, the previous conversion stays in place.

Edits, moves and refreshes share one review. For example, a 10% commission on the edited Net above changes from €20.00 to €10.00 on refresh. Review the affected records, amounts, calculations and ledger changes together. The preview runs the save and rolls it back. Confirmation repeats the calculation and checks the result against the preview. If a line has changed or become locked, the whole change fails. Keep the draft and review the current values before trying again.

## When a rate is corrected later

A saved record keeps the rate it accepted. If a custom rate or an ECB rate it used is corrected afterwards, the open record shows the rate it used and the current one. Choose **Review the change** in the desktop app or run `:exchange-rates refresh Invoice` in the terminal. All new amounts are shown before you confirm. Nothing changes until then. A locked or issued record shows the same notice, but its amounts stay as they are.

In a desktop review, expand **Why did these values change?** to see which inputs changed for each calculation. When editing one record, choose **Revert** beside the date name to restore that date and keep your other edits, then save again to review the revised draft. In **Copied values**, select the fields to refresh and choose **Preview** to check the affected rates, records and balances together.

## Review where a saved custom rate is used

In the desktop app, open a saved custom rate or select it in the grid and choose **Rate usage**. Compare the current rate version with the version each rate or amount uses. Only records you can view appear here. Counts update as you choose **Load more**.

Select eligible drafts and choose **Review selected**. Review the conversions and ledger effects for each record, then choose **Refresh this record** or **Skip**. Each confirmation applies to one draft and any affected records shown in its review. Locked, sealed and read-only records cannot be selected. Refresh inherited amounts on their owner.

## Owners, copies and history

On an owned table, choose **From owner** and select the rate on the owner. The child uses the owner’s accepted quote and basis date. It has no local rate selectors. Select or refresh the rate on the owner. A foreign amount must match the owner’s currency pair. A line already in the target currency keeps its exact amount even while the owner is waiting for a quote.

Duplicates keep the quote or waiting state when the selection, currency and basis date stay the same. **Refresh copied fields and exchange rates** retries pending conversions and looks up current rates. Inherited amounts follow the new owner. A restore uses the historical quote or waiting state. Include affected owned records when restoring the owner. New conversions get new proofs.

## Resolve missing rates

After a save, a message says how many amounts still wait for a rate. **Show them** opens the list. You can also open **Pending conversions** or run `:healthcheck` at any time. Wait for publication or synchronization, choose a supported source or saved custom rate, or resolve the owner’s rate. Save the record again to accept an available quote. Importing rates alone leaves records unchanged. Waiting amounts block period close through the closing date.

When lines use their own currencies, **Price in EUR** includes lines already in euros. At 1.10 USD per EUR, a $220.00 line contributes €200.00 and a €25.00 line contributes exactly €25.00, for a total of **€225.00**. The euro amount is copied without rounding, a rate or a conversion proof.

**Waiting** means a calculation still needs an input. You can save the draft. Inspect the reason and source shown on the field. A waiting amount keeps dependent formulas, sums, minimums, maximums and ledger balances waiting too. Counting rows still works. A truly empty amount contributes nothing. A missing rate stays visible even if another input is empty. A manual value can resolve a field where overrides are allowed.

Waiting records stay visible in grids, also when you sort or filter by the waiting field. A report fails only if it includes such a record. The message names the field, the table and the records to complete.

If the invoice already totals €100.00 and you add a line whose conversion is waiting, the total shows **Waiting**. Once the rate is available, save or refresh the draft. The new amount contributes to the total and ledger once. Resolve waiting values before issuing the document or closing the period. In the period checklist, choose a record under **Pending conversions** to open it and resolve the missing input, then recheck the period.

**Invalid** means a calculation failed. An invalid result during a save rejects the change. A live calculation can fail while you view a record. Inspect the indicated formula or input before using that result.

## Which values follow a change

The server determines dependencies from ownership, links and postings. It calculates conversions and formulas in one order that is compiled from the definitions, then reconciles each record’s final ledger contributions once. This implements [dependent calculation review, issue #40](https://git.farmeris.sk/filipriec/Kompress/issues/40).

| Value | When it changes |
|---|---|
| Owned line total | Adding, editing or deleting a line updates the invoice in the same transaction. Moving a line updates both invoices. An import collects the lines before recalculating each invoice. |
| Owner field used by a line | Changing an invoice field that its lines calculate with updates the lines, the invoice total and the ledger in the same save. A field the lines only show does not write them. If such a line is locked, the whole change is refused. A line that was unlocked follows again after you restore its LOOKUPs. |
| Ledger balance | The final postings change the balance and recalculate formulas that use it in the same transaction. An original amount and its converted amount can have separate postings in their own currencies. |
| Live payment total | Opening the invoice calculates Paid from linked bank and cash payments. Due follows Paid. Payments can change these values on a sealed invoice without editing it. The issued version keeps the figures at issue. Live calculations cannot post to a ledger. |
| Copied value or accepted rate | A later source change leaves the accepted value in place until you refresh it. |

A formula can read a field of the record that owns it. For any other link the formula needs a copied value, because a linked record can change at any time. A new formula applies only to records created after it was saved. Changing ownership is refused if it would switch existing records between live and stored totals. Ownership cannot be turned off while a formula reads the owner.

The review of a change lists every record that would be written and at most 50 records that only read the changed value. The rest are counted.

Permission to edit a line lets the server update its calculated invoice total. It grants no other editing rights on the invoice. Locks, seals and accounting correction rules still apply.

## Follow-up work

- Sorting and filtering by live formulas remain future work.
- [TODO #41, reconcile rounding differences](https://git.farmeris.sk/filipriec/Kompress/issues/41). Inspect the short side of an unbalanced journal and its lines. A difference of one cent does not establish a rounding error. Closing still requires a balanced journal. No correction account or adjustment is chosen automatically.

## Schema rollout

Profile blueprints use version 6 only. Declare the rate as an `exchange_rate` column. Each converted money column references its rate by name. The following example shows the columns for an invoice in USD.

```json
[
  { "name": "Issued", "field_type": "date", "required": true },
  { "name": "Invoice", "field_type": "exchange_rate",
    "exchange_rate": { "source_currency": "USD", "target_currency": "EUR", "date_column": "Issued" } },
  { "name": "Net", "field_type": "money", "currency": "USD", "conversion": { "rate_column": "Invoice" } },
  { "name": "Tax", "field_type": "money", "currency": "USD", "conversion": { "rate_column": "Invoice" } }
]
```

On an owned table replace `date_column` with `owner_rate_column` naming the owner's rate. Use `source_currency_column` instead of `source_currency` when the currency varies by row.

The preproduction schema is defined by the current migrations. Use a fresh database and matching clients and server. Earlier blueprints and inline conversion settings are rejected. There is no automatic upgrade migration.

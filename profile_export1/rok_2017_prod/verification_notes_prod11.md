# Rok 2017 prod11 inventory

Import prod11 into a fresh profile. Existing prod10 records and their ledger history stay unchanged.

Apply the Slovak eFaktúra settings on the eFaktúra page first. prod11 brings the connections `Príjem tovaru` and `Faktúra zo Zákazky`, and `Prijem.Riadok_faktury` links to the received invoice lines. Without those tables the import preview names `received_lines` as missing and imports nothing.

## Outgoing invoice

Save a `Zakazka` and add a `Tovar` line. The order and its lines show `e` and there is no draft. In `Fakturacia`, link the order, enter the date and choose `k`. The draft follows the saved order and suggests unit `H87`. Change the same row to `e` or `s` to remove the draft, then back to `k` to create a fresh one.

The new invoice suggests today for `Issue date`. Change it on the invoice, save another order line and check the date again before confirming issue. The invoice keeps the date you chose. Issuing the invoice locks the reviewed data. This connection has no `on_issue` posting, so `Fakturacia` keeps its date and `k`. Marking a manual delivery as sent also leaves them unchanged. Only an accepted provider delivery uses the `on_seal` value `fs`. None of these steps moves stock.

## Physical stock

`Prijem.Pocet_MJ` adds to the card's `Pocet_MJ` and `Vydaj.Pocet_MJ` subtracts from it. The final balance must be at least zero, including after a correction or deletion. A `Tovar` order can exceed physical stock or precede the first receipt. It neither reserves nor withdraws units.

## Purchase cost

`Skladova_karta.Hodnota` is a strict calculation of `Nakupna_cena × Pocet_MJ` with EUR half-up rounding. The server refreshes it from the two ledgers after stock movements. The receipt and issue keep their own `Spolu` totals. Neither posts to a separate value ledger.

`Prijem.Karta` remains unique. Correcting the single receipt's unit cost revalues the units still on hand. Existing order lines keep their copied costs until reviewed refresh. A new card can show a blank value before the first movement. As in prod10, a missing purchase price and an explicit zero both yield EUR 0.00 in the unit price ledger.

## Verification sequence

1. Order 12 units of a new card. Confirm that physical stock stays at zero and issuing one unit fails.
2. Receive 10 units at EUR 8.00 each. Confirm a value of EUR 80.00.
3. Issue 3 units at EUR 12.00 each. The sale totals EUR 36.00. The 7 remaining units are worth EUR 56.00. Changing the sale price leaves that value unchanged.
4. Correct the receipt to EUR 9.00 per unit. The remaining value becomes EUR 63.00. Reducing the receipt below 3 units or deleting it must fail without changing the balances.
5. Issue the final 7 units. Both quantity and value reach zero. A further issue must fail.

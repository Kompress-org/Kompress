# Rok 2017 prod10 field choices

This blueprint is for a fresh import. It leaves earlier exports, existing records and their history unchanged.

## Order lines (`Tovar`)

| Fields | What an editable line follows |
| --- | --- |
| `C.Zakazky`, `Odberatel` | The order owns the line. The customer follows that order. |
| `C.Karty`, `C.Tovaru`, `Tovar`, `Dodavatel` | The stock card is a live reference. The product, description and supplier follow catalog corrections. The DataMenu shows the card date and current stock. |
| `JNC` | Copy the card's unit cost at its ledger movement. A receipt correction leaves the line cost unchanged until refresh. `NC` multiplies that cost by `PocetMJ`. |
| `JPC`, `DPH %` | Copy the selling price and VAT rate separately. Prod10 allows manual exceptions for both. The separate `PC` field has no new calculation. |
| `Sarza`, `Ks v Kart` | Prod10 assumes batch and pack size describe the order at selection. Later card edits require an explicit refresh to change either copy. |

## Stock issues (`Vydaj`)

`Karta` remains a copied reference. `C.Tovaru` copies the product link, and `Tovar` looks up the description through that product. `Sarza` and `Cena` now copy the card's batch and selling price independently and allow manual overrides. Refreshing a copy keeps a manual choice. Resetting reveals the saved copy, which can differ from the latest card value.

`Pocet_MJ` reduces stock. `Spolu` still multiplies the effective issue price by quantity and reduces `Hodnota` by that amount. Review the value movement when changing an issue price.

## Receipt assumption

`Prijem.Karta` is required and unique. Each card therefore has at most one receipt, so its `Nakupna_cena` ledger holds the receipt's unit price directly. With no contribution the balance is EUR 0.00. Allowing multiple receipts would add their unit prices and would require a different cost rule.

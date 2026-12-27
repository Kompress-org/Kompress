# Warehouse sales with `sklad_a_predaj`

## Part 1 for people

This file sets up one accounting year. It tracks goods from receipt to sale and shows who owes whom. You approve supplier bills and send each `eFaktúra` yourself. This guide covers decisions through 27 December 2026.

### Two chairs from order to payment

There are ten chairs on a stock card. On `Zakazka`, enter the number and customer. Add one `Tovar` line for two chairs at 150.00 EUR each before DPH. At 23 % the order comes to **300.00 + 69.00 = 369.00 EUR**.

To change `Zakazka.Stav`, select the order in `Fakturacia`. Enter the date and letter. Update that same row as work proceeds.

| Letter | When to use it | What happens by itself |
|---|---|---|
| `e` | Automatic on a new order. | All ten chairs remain free. |
| `os` | Leave unused. Its old meaning is unknown. | No stock movement or invoice. |
| `p` | Set the chairs aside. | Ten remain in stock, two reserved, eight free. |
| `v` | The chairs leave. Enter `Datum_vydaja` on the order first. | Eight remain, all free. The issue takes that date. Enter `V/P_cislo` by hand. |
| `k` | Enter the delivery, issue and due dates, then prepare an `eFaktúra`. | A draft follows the order. The customer owes 369.00. Stock stays at eight. |
| `f` | The buyer is a private person or a customer abroad, so no `eFaktúra` is sent. Enter the same three dates first. | Same stock and debt as `k`, without an electronic draft. The customer gets the printed `Faktúra`. |
| `s` | Cancel before sealing, with the chairs back. | The draft disappears. All ten are free. The payment record stays. |
| `fs` | **Never type this.** Send by hand and wait for the seal. | The invoice becomes final. Eight chairs remain. Payment can follow. |

Reserve with `p`, enter `Datum_vydaja` and dispatch with `v`. Enter the delivery, issue and due dates, choose `k`, check the draft and send it. When 200.00 arrives, record it in `Uhrada`. Under `dlžia nám` in `Evidencia_faktur`, `Zostava` falls to 169.00. The last 169.00 brings it to 0.00. Check both payments against the bank statement.

**If the buyer pays 200.00 before sealing and you cancel**, `s` leaves `Spolu` blank and `Zostava` at −200.00. Enter the refund as −200.00 in `Uhrada` to reach 0.00. After sealing, issue a separate `dobropis` for a credit. Decide whether to restock through a new card and `Prijem`.

### The printed `Faktúra`

Open the order and choose **Dokumenty**. The page shows the number, dates, customer, goods, DPH for each rate and the total, all from the order. **Vystaviť dokument** fixes it as a PDF.

| Letter | What the page says at the top |
|---|---|
| `f` | `FAKTÚRA`. This is the invoice for the customer. |
| `k`, `fs` | `KÓPIA FAKTÚRY`. A readable copy, the `eFaktúra` stays the invoice. |
| any other | `NÁVRH FAKTÚRY`. Not valid as an invoice. |

An issued PDF never changes. The order itself stays open at `f`, so do not change it after handing the invoice over. Our company, its numbers and the IBAN stand at the top of the layout. **Fill them in before the first import**, they are only placeholders now.

A sale abroad without DPH still lacks the sentence that explains why. Do not use the page for such a sale yet.

### Where the 23 steps are recorded

| Step | Where to look | Step | Where to look |
|---|---|---|---|
| 1 Order received | New `Zakazka` with its customer | 13 Ready for dispatch | `C.DL` for the `dodací list` number |
| 2 Draft | `e` and `Tovar` | 14 Dispatched | `Datum_vydaja`, then `v` makes `Vydaj` rows |
| 3 Under review | Check lines at `e` | 15 Courier collection | `Datum_vyzdvihnutia` in `Preprava`, no form |
| 4 Confirmed | Optional `Datum_potvrdenia` | 16 In transit | Track with the courier |
| 5 Reserved | `p` | 17 Out for delivery | Courier only |
| 6 Ready to pick | `Rezervacia`, no printed list | 18 Delivered | Enter `Datum_dodania` |
| 7 Picking | Remain at `p` | 19 Invoiced | `k` then manual send and `fs`, or `f` |
| 8 Picked | No separate mark | 20 Awaiting payment | Positive `Zostava` |
| 9 Packing | Use the same lines | 21 Paid | `Uhrada` and bank record |
| 10 Packed | Optional `Datum_zabalenia`, no list | 22 Reconciled | Compare with books by hand |
| 11 Transport ordered | `Datum_objednania` in optional `Preprava` | 23 Completed | Check delivery, invoicing and settlement. No extra letter. |
| 12 Shipment registered | `Preprava.C.zasielky`, label from courier | | |

### Receiving goods and paying suppliers

Review the supplier’s `faktúra`. Link an earlier receipt or create one. Skip carriage for stock, check pack sizes and approve. Enter paper bills and DPH by hand. At 23 %, our calculation on 151.50 gives 34.85. Keep the supplier’s 34.84. We owe **186.34 EUR** under `dlžíme my`. Enter 186.34 when you pay.

### Where to enter things

| Table | Your part and what fills itself |
|---|---|
| `adresar` | Choose a firm and add contact details. Its registered details appear. |
| `Dodacia_adresa` | One row for each place where a customer takes goods. Pick it on `Zakazka` and the street, town, postal code and country fill themselves. Enter `Stat` as a code such as `SK`. Leave the order empty to deliver to the firm itself. |
| `Otvaracie_hodiny` | Optional. Say what it is in `Nazov`, for example an office, or pick the delivery address. Then days, from and to. A lunch break is a second row. |
| `Sk_Osnova` | Give a product its number and name once. Every year uses the same list. |
| `Skladova_karta` | Choose the product and set sale terms. Stock, reservations, free units and value follow movements. |
| `Prijem` | Enter or accept the date, quantity and unit cost. It adds stock and calculates value. |
| `Prevod_tovaru` | Check the suggested product and pack size. It remembers the supplier’s units. |
| `Zakazka` | Enter numbers, customer and dates. `Datum_vydaja` is the day the goods left and is needed for `v`. Three dates matter for the `faktúra`: `Datum_dodania`, `Datum_vystavenia` and `Datum_splatnosti`. The letter and total fill themselves. |
| `Tovar` | Pick a card and quantity. Check the suggested price and DPH. The line adds up. |
| `Fakturacia` | Enter one dated letter. The order and its lines follow. |
| `Rezervacia` | Read the goods held at `p`. |
| `Vydaj` | Check each issue and add its number. The order supplies the date, quantity and sale price. |
| `Preprava` | Enter one row per shipment. The order shows the count. |
| `DPH_polozka` | Each goods line joins its DPH rate automatically. |
| `DPH_zakazky` | Read the base, DPH and total for each rate. |
| `Prijata_faktura` | Check supplier, dates and amount due. The DPH rows give the total. |
| `DPH_prijata` | Keep the supplier’s amounts. Paper entries get a suggested DPH. |
| `Evidencia_faktur` | Read both directions, totals, payments and balances together. One list for all years. |
| `Uhrada` | Enter date, invoice and amount for each payment or refund. Also shared by all years. |
| `Uc_Osnova` | Set up the accounts and their classes. |
| `Uctovnictvo` | Enter the books separately, with the same three dates. `Datum_dodania` selects the period. |

### Before you send

- Enter either the customer’s order number or their reference by hand on every draft ([Peppol R003](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-peppol/PEPPOL-EN16931-R003/)). `Obj` and the `variabilný symbol` do not copy. Check seller, account, dates and amount due. If the customer already paid something, the `eFaktúra` still asks for the whole amount.
- For an ordinary domestic sale covered from 1 January 2027, issue within 15 days of delivery. Delivery on 10 February gives 25 February. Track this yourself. The order has no countdown. The separate invoice check can show a deadline. See [VAT Act § 85o(2), (3) and (6)(a)](https://static.slov-lex.sk/pdf/SK/ZZ/2004/222/ZZ_2004_222_20270101.pdf).
- A `dobropis` leaves the recorded debt unchanged. The `dodací list` and the order confirmation have no print form yet.

### Why these choices were made

| Date in 2026 | Decision | What would go wrong otherwise |
|---|---|---|
| 24 Dec | One final `faktúra` per order. Send by hand, seal on the final result. | A queued message is still pending. Later edits would change the record of what went out. |
| 25 Dec | Separate years share invoices and addresses within one business. Review incoming changes. | A January bill can belong to December. A changed phone number must never create a second supplier. |
| 26 Dec | Sell finished stock only. Count it on the card. | Planned production and pooled batches could promise unavailable goods. |
| 26 Dec | One letter controls the whole order. Drafts follow edits. | A separate cancel switch or a refresh button could leave an old draft ready to send. |
| 27 Dec | One receipt per card. Issue at dispatch. Read cost on the card. | Adding two unit costs distorts value. Waiting for invoicing leaves departed stock for sale. |
| 27 Dec | Separate delivery and due dates. Calculate sales DPH once per rate, keep supplier figures. | January payment terms could move a December sale. Rounding each line can change cents. |
| 27 Dec | Keep both debts together and every payment separate. Send before payment if needed. | Deleting a paid cancellation hides the refund. Waiting for money may delay the buyer’s bill. |
| 27 Dec | Use `f` for sales outside electronic sending. Keep one order per bill. | Faking `fs` would claim a seal. A monthly bundle loses the individual order’s history. |
| 27 Dec | `Datum_vystavenia` on `Zakazka` and `Uctovnictvo`. The `eFaktúra` takes it from the order. | The issue date would exist only on the `eFaktúra`, and the books would not show it. |
| 27 Dec | The plain `Datum` on `Zakazka` is removed. Each `Tovar` line shows `Datum_dodania` of its order. | Nobody could tell which date it means. The three named dates say it, and a line cannot differ from its order. |
| 27 Dec | `k` and `f` are refused until `Datum_dodania`, `Datum_vystavenia` and `Datum_splatnosti` are filled. | An invoice would leave with a missing date, or with today’s date by accident. |
| 27 Dec | No rows are moved over from `rok_2017_prod11`. The new file starts empty. | Old columns with an unclear meaning would have to be guessed for every old row. |
| 27 Dec | `Sk_Osnova` is shared by all years. | Every year would need the same goods typed again, and the new-year button could not tell which goods a card holds. |
| 27 Dec | Payments may be dated in a closed year. The few orders still open on 31 December are entered again in the new year by hand. | Refusing a payment that really arrived helps nobody. Moving a handful of orders is not worth a new function. |
| 27 Dec | Optional dates and shipments. Keep transport pricing for later. | One box number cannot cover several shipments. Missing paperwork must never stop dispatch. |
| 27 Dec | `Evidencia_faktur` and `Uhrada` are shared by all years, like `adresar`. | A December bill paid in January would have to be typed again as a new debt, and the two copies could differ. |
| 27 Dec | Delivery addresses are an own table under the customer, shared by all years. The order keeps a copy. | Typing the address on each order repeats work and mistakes. A live address would rewrite where old goods went. |
| 27 Dec | A printed `Faktúra` for `f`, filled from the order. It does not touch the `eFaktúra` tables or sending. | Private people and customers abroad would get no invoice at all. |
| 27 Dec | Closed books also close the stock. After January is closed, no `Prijem` or `Vydaj` dated in January or earlier can be added, changed or removed. A closed year refuses every one. | Stock could change under a balance that is already closed. |
| 27 Dec | `Prijem` and `Vydaj` always need a date. `Datum_vydaja` on the order is the day the goods really left and `v`, `k` and `f` are refused without it. | Goods that left on 30 January but were typed on 2 February would land in the wrong month. |
| 27 Dec | A link offers only rows that fit. `Dodacia_adresa` of the buyer, `Rezervacia` lines of its own order, `Otvaracie_hodiny` of the same firm. | An order could be sent to the address of another customer. |
| 27 Dec | Three papers: `dodací list`, `faktúra` for `f` and `potvrdenie objednávky`. Each only when somebody presses the button. They read the same tables as the `eFaktúra`. Only the `faktúra` is in the file so far. | A paper made by itself for every order is mostly waste. A second place for the same values could show different numbers. |
| 27 Dec | With the desktop update, Duplicate resets numbers and dates. Keep old fields pending review. | Copying an old number risks billing twice. Guessing a field’s meaning can lose history. |

### Delivery to another place

The buyer is in Nitra and wants the chairs in the warehouse in Žilina. Add the warehouse once in `Dodacia_adresa` and pick it on `Zakazka`.

| What happens | Street on the order |
|---|---|
| You pick Sklad Žilina | Stavba 5 |
| The warehouse moves and you rewrite its row to Nová 20 | old orders keep Stavba 5, new ones get Nová 20 |
| An open order should go to the new place | refresh the copied values on that order |

When a warehouse closes for good, open its row and choose **Vyradiť** in the record actions. The address disappears from the table and from picking, in every year. Orders that used it still show it and can still be finished. **Vyradené záznamy** in the same menu brings it back. An address no order ever used can simply be deleted. Repeating an old order with such an address is refused until you pick another one.

Only the addresses of the buyer are offered. An address of another customer is refused.

### Still open

See #94 for old fields, dates and zero DPH, #42 for stock valuation, #96 for transport prices, #97 for bank matching and year change, #98 for references and #85 for advances and corrections. A visible discount and another currency are still wanted.

---

## Part 2 for an AI continuing the work

### A. File, setup and dependencies

The authority is the adjacent `sklad_a_predaj.kompress-profile.json`. This is a snapshot of the file and decisions on 27 December 2026. A trial shows what happened with that version and setup. It does not approve a change. Start with the file if this guide and the file ever disagree.

A structural comparison by name with `rok_2017_prod11.kompress-profile.json` gives 11 → 21 table definitions, 104 → 183 declared columns and 2 → 7 connections. All 11 original tables survive. Of the 104 original declared columns two are gone at the owner’s request: `Zakazka.Datum` is removed and `Tovar.Datum` became the live `Tovar.Datum_dodania`. Ten tables add 58 fields, existing tables gain 21 in total. Five existing column definitions change directly. Also compare aliases, validations, scripts, carry rules, stock constraints and connection contents. A comparison of column names alone misses them.

- Both use `kompress-profile-blueprint` version 5. The old file internally says `source_profile` = `rok_2017_prod3`. The new one says `sklad_a_predaj` and changes the description. The profile is active and uses EUR. Its short description mentions reservation only.
- The unchanged `modules` list is `sales`, `bank_reconciliation`, `pricing`, `accounting`, `documents_typst`, `financial_reports_basic`, `posting_templates`, `carry_exact`, `connect_tables`. Listing a module does not configure its data. `reports`, `module_tables` and `sales_rules` are empty. `documents_typst` holds one template `Faktúra`, see E2. Pricing v1 retains policy 1, `Odberateľ, potom množstvo`, customer then quantity, manual allowed including missing prices, manual reason required by that policy, half-up rounding. No sources, lists or bindings apply it to a line.
- Set up the shared `global` company directory, address book and Slovak `eFaktúra` preset first. The year creates 15 local tables. Another entry describes the existing shared `adresar` (`global` true, `create` false). `Sk_Osnova`, `Evidencia_faktur`, `Uhrada`, `Dodacia_adresa` and `Otvaracie_hodiny` are shared too. A database that already holds a year with a local `Sk_Osnova` refuses this file. The first import creates them, a second year and Copy profile reuse them. Exporting a year follows outgoing links only, so it leaves out `Otvaracie_hodiny`. Keep this file as the source. Do not enable another `company_directory` in the year. `einvoice_adresar` is a separate book in the preset. The two books can identify the same `company_directory` row. Do not equate their local row IDs.
- The inbox, original XML, outgoing drafts, sealed documents and their child tables are shared across years. All `received_*`, `einvoice_*` and `einvoices` references below are global. The year owns the mappings in `profile.table_connections`. Links from the year can point outward. There is no order link on a global invoice. The connector remembers the association. Stock and orders are local to the year. `Evidencia_faktur` and `Uhrada` are global, so every year sees the same balances. Global owners cannot host `link_back` or ledger postings, and `bank_reconciliation` refuses global tables, so bank matching cannot use `Uhrada` directly (#100). A profile that already has local tables with these names cannot import this file, use a fresh year. Save the list of open balances on 31 December, because later payments change it. Closing a year does not yet stop a payment dated in that year.

**Program dependencies recorded as open on 27 December 2026.** This is the historical status. Confirm the installed versions before relying on them.

| Change | Before and after |
|---|---|
| Kompress #95 | Extends `common/proto/connect_tables.proto` and generated bindings with `Group.through`, repeated `Column` field 8. The base contract with only `each` cannot express the incoming DPH path. |
| `Server #103` | Validates and walks those links, including review, ownership, changes, setup persistence and year copies. A received rate can reach its invoice through the VAT total. |
| `Desktop #103` | Offers nested rows in connection setup, shows the route, fills and preserves `through`. Nobody needs to type an intermediate link. |
| `Server #104` | Scopes XML link discovery to the current profile and shared tables. Without it, two years expose duplicate local names to the shared reader and even an empty second year can stop new incoming XML. Separate from nested rows. |
| `Server #106`, Kompress #101 | Adds `closed_period_date_column` to `lifecycle_policy` and refuses movements up to the end of the last closed period. **An older server refuses this file.** They edit an existing migration, so create the database after merging them. |
| `Server #108`, Kompress #103, `Desktop #105` | Adds `where` to a link column. An older server refuses it. |
| `Server #110`, `Server #111` | Goods sharing one DPH rate can be deleted, and adding goods no longer stops the server. |
| `Desktop #104` | Applies selected new-record rules to Duplicate. The seven clears are already in the file. An older client can still repeat old values. |

The earlier solution in `Server #102` added a shortcut to the preset. It was closed and superseded. Do not restore it. A generic path also works for other nested data and keeps the shared format independent of yearly accounting.

### B. Table and column inventory

Each subsection names all declared fields. `link(X)` means a row reference. A live value reads through a link. A copy retains a snapshot, with manual replacement only where allowed. Required and unique mean explicit column flags unless a validation is named. Amounts are EUR `money`. All money fields on the eight new tables, the added order total and the existing line totals use half-up rounding to cents. Section C gives the exact scripts, including unchanged formulas that feed the new behavior.

#### B1. Products and stock

- **`Sk_Osnova`** keeps its columns and is now `global`. A renamed product shows its new name in every year. `C.Tovaru` is `int`, `Tovar` is `text`. This is the product catalogue. Putting stock here would obscure which card can supply a line.
- **`Skladova_karta`** has `Datum` (date), `C.Tovaru` (link to `Sk_Osnova`), live `Tovar` from that product, unique `C.Karty` (text), `DPH %` (numeric sales rate), `Sarza` and `Balenie` (text), `Dodavatel` (link to `adresar`) and sale unit price `PC` (money). `Nakupna_cena` (money ledger) receives the purchase unit cost. `Hodnota` (money, half up) values physical stock at that cost. Alongside the existing numeric ledger `Pocet_MJ`, **new** `Rezervovane` and `Volne` are numeric quantity ledgers. All three are in `nonnegative_ledger_columns`. The separate free balance prevents two orders consuming the same chairs.
- **`Prijem`** belongs to `Karta` (required unique link to `Skladova_karta`). A card may await its first receipt. `Datum` (date), `V/P_cislo` (text) and `Riadok_faktury` (link to `received_lines`) identify the movement and optional evidence. `C.Tovaru` copies the card link, `Tovar` reads the product name live, `Sarza` copies the card batch with override. `Cena` (money without a cents rounding rule) posts to `Nakupna_cena`. `Spolu` (money, half up) extends unit cost. **Changed** `Pocet_MJ` (numeric) now credits both physical and free stock. Raise the quantity on this one receipt for more of the same stock. A second receipt would add its unit price to the first. **Changed** `Datum` is required and is the `closed_period_date_column`.
- **`Vydaj`** (**changed**, `Datum` is required and is the `closed_period_date_column`) adds **`Zakazka`** (optional `link(Zakazka)`) to identify an order while preserving manual issues. **Changed** `Pocet_MJ` (numeric) subtracts from physical and free stock via `Karta` (copied link to `Skladova_karta`). `Datum` is a date, `V/P_cislo` is manual text. `C.Tovaru`, `Tovar` and `Sarza` behave as on `Prijem`. `Cena` copies the card’s `PC` with override. The connection supplies the actual agreed unit sale price. `Spolu` (money, half up) is sales value. Read cost via `Karta`. A second cost field on the issue was explicitly refused.
- **`Rezervacia`** is new. `Zakazka` (`link(Zakazka)`), `Polozka` (`link(Tovar)`, unique) and `Karta` (`link(Skladova_karta)`) are required. The order groups holds, the line identifies one hold, the card receives both postings. `Tovar` and `Sarza` are live card values for picking. `Pocet_MJ` (numeric) adds to reserved and subtracts from free. No physical issue occurs here.
- **`Prevod_tovaru`** is unchanged. Required `Dodavatel` (`link(adresar)`), `Kod_dodavatela` (text) and `Jednotka` (text) are unique together. `Tovar` links to `Sk_Osnova` and `Kusov_v_baleni` is numeric. Remembering the unit avoids treating a piece as a box.

#### B2. Orders, dispatch and sales tax

- **`Zakazka`** keeps required `C.Zakazky` (text), `C.Faktury` (text), `Odberatel` (`link(adresar)`) and live `Firma` from `Odberatel.Firma`. Both numbers are indexed, neither is unique. `C.DL` (text) is confirmed as the delivery note number. `Obsah`, `Obj`, `ObjObj`, `Parita`, `Sofer`, `SPZ`, `c.OP` and `0 alebo 2` are retained text. Do not infer new semantics from their names. `1,05=sDPH` and `1,23=sDPH` remain manual numeric fields, unused by the calculations.
- **New on `Zakazka`** are six dates, in the order `Datum_vydaja`, `Datum_dodania`, `Datum_vystavenia`, `Datum_splatnosti`, then the two optional ones. `Datum_vystavenia` is the issue date of the `faktúra` and feeds the draft. `Datum_vydaja` is the day the goods left and dates the `Vydaj`. `Datum_potvrdenia` and `Datum_zabalenia` record optional milestones without extra letters. `Datum_dodania` captures actual delivery separately from ordering and dispatch. `Datum_splatnosti` supplies payment terms independently of the accounting period. `Spolu s DPH` (money, half up) shows a single amount for the order and register, even before a draft exists. **Changed** `Stav` goes from `enum_ledger(e, os, k, s, fs!)` to `enum_ledger(e, os, p, v, k, f, s, fs!)`. The seven new clears are in H.
- **New on `Zakazka` for delivery** is the optional live `Dodacia_adresa` (`link(Dodacia_adresa)`) with four copied values `Dodanie Ulica` ← `Ulica`, `Dodanie Mesto` ← `Mesto`, `Dodanie PSC` ← `PSC` and `Dodanie Stat` ← `Stat`. They cannot be typed. The four columns are necessary because a connection reads columns of its source record and cannot read through a link. A copied link instead of copied values was tried and refused, copying both left the link on the old version after a refresh.
- **`Tovar`** keeps its existing columns. The owner is required `C.Zakazky` (`link(Zakazka)`). **Changed** `Datum_dodania` replaces the typed `Datum` and reads the order live, so it cannot be typed on the line. **New** live `Datum_vydaja` does the same, because the issue connection reads columns of its source row. **New** `root_table` = `Zakazka` here and on `DPH_zakazky`, the printed page needs it to collect the rows. `C.Karty` is a required `link(Skladova_karta)`. `C.Tovaru`, `Tovar` and `Dodavatel` read live from that card. `Stav` and `Odberatel` read live from the order. The card supplies copied `JNC` from `Nakupna_cena`, `Sarza` from `Sarza` and `Ks v Kart` from `Balenie`, plus overridable copies `JPC` from `PC` and `DPH %` from the selling rate. `PocetMJ` is numeric. `NC` and `PC` are money, half up. **New script** for `PC` extends the agreed net price alongside the existing cost formula for `NC`. The data menu still shows the card date and physical `Pocet_MJ`, so consult `Volne` before promising stock.
- **`Fakturacia`** has one required unique `Zakazka` (`link(Zakazka)`), required `Datum` (date) and required `Stav` (text) posted to the order’s enum ledger with that date. **New** live `Datum_vydaja`, `Datum_dodania`, `Datum_vystavenia` and `Datum_splatnosti` read the order. **New** `Datumy_zakazky` (text, called `Dodane` before) enforces `Datum_vydaja` at `v`, `k` and `f` and the other three at `k` and `f`. The only allowed value is case-sensitive `ano`, empty forbidden. This existing validation helper is in `hidden_from_forms`. The rule against adding hidden helpers still applies. It never requires the optional dates.
- **`Preprava`** is new. Required `Zakazka` (`link(Zakazka)`) allows many shipments per order. Optional `Dopravca` (`link(adresar)`), `C.zasielky` (text and display value), `Datum_objednania` and `Datum_vyzdvihnutia` (dates) record courier, tracking, booking and collection. No script, price, shipment lines or trigger. The reverse count can lag. A single link on the order would show only one shipment. No primary shipment was selected.
- **`DPH_zakazky`** is new. Required `Zakazka` (`link(Zakazka)`) and `Sadzba` (numeric) define the grouping used by the connection. `Zaklad`, `DPH` and `Spolu` (money) compute the base, tax and gross for each rate. No overrides. There is no declared composite unique constraint on the grouping pair.
- **`DPH_polozka`** is new. Required unique `Polozka` (`link(Tovar)`) assigns one goods line to one required `DPH` (`link(DPH_zakazky)`). Live `PC` reads `Polozka.PC`. This visible relationship lets a rate sum exactly its own lines without a column for each possible percentage.

#### B3. Bills and settlement

- **`Prijata_faktura`** is new. Required `C.Faktury` (text) identifies the document, `Dodavatel` (`link(adresar)`) identifies the creditor. `Datum_vystavenia`, `Datum_dodania` and `Datum_splatnosti` (dates) separate issue, supply and payment. `Spolu s DPH` (money) sums tax rows. `Na uhradu` (money) defaults to gross but accepts the actual payable amount, which can differ. `eFaktura` (`link(received_invoices)`) preserves the source and can be empty for paper.
- **`DPH_prijata`** is new. Required `Prijata_faktura` (`link(Prijata_faktura)`) groups the rows. `Sadzba` (numeric) is optional. `Zaklad`, `DPH` and `Spolu` are money. The DPH calculation is a suggestion. The supplier’s amount wins and the total adds that actual amount. `Riadok_DPH` (`link(received_vat)`) identifies the original breakdown row. No balancing `Rozdiel` column was approved.
- **`Evidencia_faktur`** is new and global. The seven columns are `Faktura` (text for the number), `Firma` (`link(adresar)` for the counterparty), `Smer` (text for the direction), `Datum_splatnosti` (date for maturity), `Spolu` (money due before local payments), `Uhradene` (money paid) and `Zostava` (money remaining). No explicit link back to either yearly source. Only this table holds the paid and remaining totals.
- **`Uhrada`** is new and global. All three fields are required. `Datum` (date) records when money moved. `Faktura` (`link(Evidencia_faktur)`) points to the exact balance. `Suma` (money) is positive for payment in either direction and negative for a refund. No automatic direction change, account, bank reference, cash flag or duplicate check.

#### B4. Books and contacts

- **`Uc_Osnova`** is unchanged. `C.Uctu` is a required `account`, `Nazov` is text, `Strana` is `account_balance_side` (credit `D`, debit `MD`, either `MD/D`) and `APNV` is `account_statement_class`.
- **`Uctovnictvo`** keeps `accounting` (accounting, half up). Generated aliases are `C.Uctu` for account, `D` for credit, `MD` for debit, `C.Dokladu` for name and **`Datum_dodania`** for `tax_point_date`. The last alias used to be `Datum`. The required validation moved with this specifically approved change. **Added** `Datum_splatnosti` (optional date) lets a 20 December delivery due on 3 January stay in December. **Added** `Datum_vystavenia` (optional date), typed by hand like the others. `C.Faktury`, `Obsah`, `Stredisko`, `Identifikator` and `Poznamka` are text. `Firma` links to `adresar`. No connection posts the sale, receipt, issue or payment here. Enter dates separately in the books.
- **`adresar`** is unchanged. Required `Firma` links to `company_directory`. `KZ`, `vztah`, `Banka`, `Ucet`, `SkladM`, `Kontakt`, `tel.`, `SkladU` and `Fax.` are text. Live projections through `Firma` are `Ulica` ← `street`, `PSC` ← `postal_code`, `Mesto` ← `city`, `Stat` ← `country_code`, `ICO` ← `registration_number`, `Nazov` ← `name`, `DIC` ← `tax_id`, `IC DPH` ← `vat_id` and `Pravna forma` ← `legal_form`. The shared `Firma source` validation allows empty or `sk`, `international`, `manual`. The order’s display aliases also list `cz`. Leave the existing settings intact.
- **`Dodacia_adresa`** is new and `global`. Required `Firma` (`link(adresar)`), `Nazov`, `Ulica`, `Mesto`, `PSC`, `Stat`, `Kontakt` and `tel.` are text. Shown as firm, name and town. One customer can have many. A note for the driver was refused by the owner.
- **`Otvaracie_hodiny`** is new and `global`. Required `Firma` (`link(adresar)`), `Nazov` (text, what the hours belong to), optional `Dodacia_adresa` (`link(Dodacia_adresa)`), `Dni` (free text such as `pondelok až piatok`), `Od` and `Do` (time). For reading only, nothing depends on it. The owner leaves its shape open to later changes. `Nazov` was added after the trial and has not been imported yet.

### C. Exact calculations

The following Steel expressions are transcribed from the blueprint. Only the two rows marked overridable provide suggestions. The related sums use the named relationship as their last argument.

| Result | Script |
|---|---|
| `Prijem.Spolu` | `(money-mul (steel_get_column "Cena") (steel_get_column "Pocet_MJ"))` |
| `Vydaj.Spolu` | `(money-mul (steel_get_column "Cena") (steel_get_column "Pocet_MJ"))` |
| `Skladova_karta.Hodnota` | `(money-mul (steel_get_column "Nakupna_cena") (steel_get_column "Pocet_MJ"))` |
| `Zakazka.Spolu s DPH` | `(steel_related_aggregate "sum" "DPH_zakazky" "Spolu" "DPH_zakazky")` |
| `Tovar.NC` | `(money-mul (steel_get_column "JNC") (steel_get_column "PocetMJ"))` |
| `Tovar.PC` | `(money-mul (steel_get_column "JPC") (steel_get_column "PocetMJ"))` |
| `Fakturacia.Datumy_zakazky` | `(if (or (and (member (steel_get_column "Stav") (list "v" "k" "f")) (not (has-var? "Datum_vydaja"))) (and (member (steel_get_column "Stav") (list "k" "f")) (not (and (has-var? "Datum_dodania") (has-var? "Datum_vystavenia") (has-var? "Datum_splatnosti"))))) "nie" "ano")` |
| `DPH_zakazky.Zaklad` | `(steel_related_aggregate "sum" "DPH_polozka" "PC" "DPH_polozka")` |
| `DPH_zakazky.DPH` | `(money-mul (steel_get_column "Zaklad") (decimal-div (steel_get_column "Sadzba") 100))` |
| `DPH_zakazky.Spolu` | `(money-add (steel_get_column "Zaklad") (steel_get_column "DPH"))` |
| `Prijata_faktura.Spolu s DPH` | `(steel_related_aggregate "sum" "DPH_prijata" "Spolu" "DPH_prijata")` |
| `Prijata_faktura.Na uhradu` (overridable) | `(steel_get_column "Spolu s DPH")` |
| `DPH_prijata.DPH` (overridable) | `(if (has-var? "Sadzba") (money-mul (steel_get_column "Zaklad") (decimal-div (steel_get_column "Sadzba") 100)) (money-mul (steel_get_column "Zaklad") 0))` |
| `DPH_prijata.Spolu` | `(money-add (steel_get_column "Zaklad") (steel_get_column "DPH"))` |
| `Evidencia_faktur.Uhradene` | `(steel_related_aggregate "sum" "Uhrada" "Suma" "Uhrada")` |
| `Evidencia_faktur.Zostava` | `(if (has-var? "Spolu") (money-sub (steel_get_column "Spolu") (steel_get_column "Uhradene")) (money-mul (steel_get_column "Uhradene") -1))` |

For the chairs, `Tovar.PC` is 2 × 150.00 = 300.00. The single 23 % group gives `Zaklad` 300.00, `DPH` 69.00 and `Spolu` 369.00. Splitting the chairs into two lines still produces one tax group. Two lines of 0.02 at 23 % illustrate why grouping matters. The 0.04 base gives 0.01 DPH, whereas two separately rounded taxes would sum to 0.00. On incoming bills, 151.50 × 23 % is exactly 34.845 before rounding. Retain the supplied 34.84 even when the suggestion is 34.85. Sum actual tax amounts across bills.

### D. Following rows and stock movements

The six `follow` connections reconcile their generated rows on relevant saves. The seventh connection, `Príjem tovaru`, uses human review. See `common/proto/connect_tables.proto` and the server’s `connect_tables/review/taken.rs`. In a follow, the connector tracks the source and rows explicitly iterated with `each`. A linked or computed change that updates a watched source field can propagate too. Merely reading an arbitrary related value with `Child` does **not** subscribe to future edits there.

Mapped nonempty source values are protected on generated rows. Correct the source. When a condition stops matching, the connector normally removes its generated rows and reverses their postings. A protected or referenced row can prevent the entire change. An outer `Ask` or `Fixed` initializes a new row and is skipped on refresh. A `First` can resolve to a different branch. `Child` returns the one distinct matching value, empty when absent or conflicting. These distinctions explain the cancelled balance and payment behavior below.

#### D1. Three connections from `Tovar`

1. **`DPH zo Zákazky`**, every line in every state. Group `vat` finds or creates `own_vat` in `DPH_zakazky` by both `Zakazka` ← `C.Zakazky` and `Sadzba` ← `DPH %`. It writes those same values on creation. Main target `vat_item` creates `DPH_polozka.Polozka` ← current line and `DPH` ← that rate row. Changes to price or quantity flow through live `PC`. A changed rate regroups the line. The last line leaving a generated group removes the unused group. A missing rate failed in the trial because `Sadzba` is required. Cancellation leaves the order’s lines and their tax breakdown intact.
2. **`Rezervácia tovaru`**, only `Stav` = `p`. Group `reservation`, main `reserved`, writes one `Rezervacia` with `Polozka` ← current line, `Zakazka` ← `C.Zakazky`, `Karta` ← `C.Karty`, `Pocet_MJ` ← `PocetMJ`. Editing quantity changes the hold. Switching cards releases the old card and reserves on the new one. Deleting the line releases it. Leaving `p` removes the hold.
3. **`Výdaj tovaru`**, `Stav` in `v`, `k`, `fs`, `f`. Group `issue`, main `issued`, writes `Vydaj.Zakazka` ← `C.Zakazky`, `Karta` ← `C.Karty`, `Pocet_MJ` ← `PocetMJ`, `Cena` ← `JPC` and `Datum` ← `Datum_vydaja`. A later correction of the date on the order moves the issue too, unless either date is in a closed period. `V/P_cislo` starts empty. It survives line edits and `v` to `k`, but disappears with the row on return to `p` or `s`. Reissuing needs a new number. There is no `Polozka` column on `Vydaj`. The connector remembers line identity.

#### D2. Exact card balances by letter

For one card let **R** be receipt quantity, **I** all issued quantities including manual issues, **H** current holds. Then `Pocet_MJ` = R − I, `Rezervovane` = H and `Volne` = R − I − H. Corrections reverse the previous contributions. None of the three may become negative. The table gives absolute results for R = 10, one order of two, no other movements. It is not a sequence of eight postings.

| `Zakazka.Stav` | `Pocet_MJ` | `Rezervovane` | `Volne` | Generated stock rows | Electronic document | Register `Spolu` |
|---|---:|---:|---:|---|---|---|
| `e` | 10 | 0 | 10 | None | None | No row |
| `os` | 10 | 0 | 10 | None | None | No row |
| `p` | 10 | 2 | 8 | Hold | None | No row |
| `v` | 8 | 0 | 8 | Issue | None | No row |
| `k` | 8 | 0 | 8 | Issue | Draft | 369.00 |
| `f` | 8 | 0 | 8 | Issue | None | 369.00 |
| `s` | 10 | 0 | 10 | None | None | Empty on retained or new row |
| `fs` | 8 | 0 | 8 | Issue | Sealed | 369.00 |

At `p` → `v`, removing the hold returns two free and subtracts two reserved. The issue subtracts two physical and two free. Net change is −2, −2, 0. A direct `e` → `v` subtracts two physical and two free. Moving among issue states keeps the same withdrawal. Returning to `p` reverses the issue and holds again. `s` removes any active movement, including when a payment exists. The seal is final, so there is no `fs` → `s`. See G for reversals blocked by payments.

The letter list defines states. The connections assign effects. A posted letter never sends an invoice. No sequence of 23 mandatory transitions is encoded. Skipping `p` is possible. `v` affects **all** lines even with several `Preprava` rows. `k` and `f` both need `Datum_dodania`, `Datum_vystavenia` and `Datum_splatnosti`, and none can be cleared while the validation applies. `v`, `k` and `f` also need `Datum_vydaja`. The refusal only says `Validation failed for column 'Datumy_zakazky'`, not which date is missing. A zero-stock draft order at `e` does not guarantee a successful reservation or issue.

### E. Outgoing mapping and the seal

**`Faktúra zo Zákazky`** follows `Zakazka` only at `Stav` = `k`. It predates this file. Compared with prod11, `Delivery date` no longer uses the order date, `Due date` no longer asks on the draft, `Issue date` comes from the order, and `Delivery note`, `Taxable amount` and `Tax amount` are newly mapped. There is one draft per order with all its lines. Choosing `f` instead keeps stock and debt behavior but removes the unsealed draft. Switching back creates a fresh draft. Recheck manually supplied values.

#### E1. Group `document`

| Target | Value or selection |
|---|---|
| `buyer` | Find an existing `einvoice_adresar` by `Firma` = `Zakazka.Firma` through `Odberatel`. No creation rule. |
| `seller` | Suggest the last active `einvoice_adresar` choice, otherwise the only active choice if unambiguous. Check the first selection. |
| `einvoices.Number` | First nonempty of `C.Faktury` and `Ask(number)`. A number typed only on the draft does not fill the order or register. |
| `einvoices.Type code` | Fixed text `380`. |
| `einvoices.Issue date` | `Zakazka.Datum_vystavenia`. Always filled, because `k` requires it. Check again on the sending day. |
| `einvoices.Delivery date` | `Zakazka.Datum_dodania`. |
| `einvoices.Due date` | `Zakazka.Datum_splatnosti`. |
| `einvoices.Delivery note` | Optional `Zakazka.C.DL`. Corrections follow. Empty is allowed. |
| `einvoices.Delivery street`, `Delivery city`, `Delivery postal code`, `Delivery country` | Optional `Zakazka.Dodanie Ulica`, `Dodanie Mesto`, `Dodanie PSC`, `Dodanie Stat`. Empty ones write no delivery address and block nothing. |
| `einvoices.Seller`, `einvoices.Buyer` | Selected `seller` and matched `buyer` rows. |
| `einvoices.Currency code` | Fixed text `EUR`. |
| `einvoice_accounts.Invoice` | Main `invoice` row created in `einvoices`. |
| `einvoice_accounts.IBAN` | `Ask(iban)` suggested from the selected `seller` row’s `Ucet`. Verify it even if payment means are present. |
| `posting` | Find existing `Fakturacia` by `Zakazka` = this order. Only on seal, set `Stav` to fixed text `fs` and `Datum` to seal day. |

#### E2. Group `items`

For each `Tovar` linked by `C.Zakazky`, find or create `vat` and create the main `line`. The rate lookup is scoped to this invoice. The two `Child` lookups read the order’s tax rows through `DPH_zakazky.Zakazka`, filtered by `Sadzba` = current `Tovar.DPH %`.

| Target | Value |
|---|---|
| `einvoice_vat.Invoice`, `einvoice_vat.VAT rate` | `invoice` and `Tovar.DPH %`. Both are also match keys. |
| `einvoice_vat.VAT category` | First matching fixed text, `E` at zero, otherwise `S`. |
| `einvoice_vat.Exemption reason` | `Ask(reason)` only for zero. |
| `einvoice_vat.Taxable amount` | Matching `DPH_zakazky.Zaklad`. |
| `einvoice_vat.Tax amount` | Matching `DPH_zakazky.DPH`. |
| `einvoice_lines.Invoice` | `invoice`. |
| `einvoice_lines.Line ID` | `Ask(line_number)`, suggest next within this invoice via `einvoice_lines.Invoice`. |
| `einvoice_lines.Item` | `Tovar.Tovar`. |
| `einvoice_lines.Quantity` | `Tovar.PocetMJ`. |
| `einvoice_lines.Unit` | `Ask(unit)`, initially `H87` for pieces. Verify other units. |
| `einvoice_lines.Unit price` | `Tovar.JPC` before DPH. |
| `einvoice_lines.VAT row` | The shared `vat` row for this rate. |

There is no direct mapping of `Tovar.PC` to `Line amount` or of `Zakazka.Spolu s DPH` to `Tax inclusive total`. Preset scripts still compute line and header amounts, including `Tax exclusive total`, `Tax total` and `Payable amount`. Compare with the order. Never feed these calculated output totals back into the business tables.

**Missing mappings.** `Obj` → `Order reference`, `Buyer reference`, `C.Faktury` → `Payment ID` (`variabilný symbol`), `Datum_dodania` → `Tax point date`, `Prepaid amount`, `Rounding amount`, carrier, sales discount, freight charge and foreign currency are all absent. A hand-entered tax date will not move with delivery. No customer classification chooses `k` or `f`. The agreed use of `f` includes ordinary private buyers and foreign sales outside the electronic route. Check the actual transaction, including Slovak establishments and exemptions, against [the 1 January 2027 text of § 85o(1) to (3)](https://static.slov-lex.sk/pdf/SK/ZZ/2004/222/ZZ_2004_222_20270101.pdf). The tax office confirms it in its [questions and answers of 20 November 2026](https://www.financnasprava.sk/_img/pfsedit/Dokumenty_PFS/Zverejnovanie_dok/Aktualne/DPH/2026/2026.11.20_009_DPH_2026_IM_FAQ_eFakt.pdf): example 4 on page 7 for private people, example 16 on page 10 for customers abroad, example 62 on page 25 for the second phase expected on 1 July 2030. Revisit the scope before that date. Zero alone cannot distinguish exemption, reverse charge and export. The file groups solely by percentage. In particular it has no `AE` branch for `prenesenie daňovej povinnosti` (#94).

#### E3. Lifecycle of a following draft

- Save the source to change supplied fields. `items.each` makes adding, removing or changing `Tovar` rows relevant. The private trials found direct edits to the supplied number and due date blocked. `Check` prepares the current following draft without the ordinary standalone check lock. `Send` is a separate manual action and protects the submission while pending. Recheck changed data. Resolve uncertain outcomes before retrying.
- A rejection before acceptance leaves `k`. Correct and check again. A queued transfer is pending. For the tracked channel, production transfer states `SENT` and `FAILED` both settle as accepted in the program. A seal therefore does not prove delivery to the buyer. Check the delivery record. Sandbox settlement does not seal. These are implementation facts. No live provider outcome was verified for this blueprint.
- On production acceptance, the server seals and archives the invoice. The connector uses the seal date in the actor’s time zone, updates and protects the existing `Fakturacia` row and posts `fs`. The exclamation mark in `fs!` marks finality and is never part of the posted value. The sealed document survives departure from `k`. A failed posting can leave a pending retry even though acceptance is durable. Inspect submission and posting separately.
- The ledger gives a final state precedence over later dates. The connector reserves its seal value even if the picker lists it and even without a draft. Posting an enum state to a locked order can succeed without refreshing locked prices. Sealed or retired rows do not acquire a general edit permission. Invoiced inputs and goods are protected. Unrelated order notes and later payments can still change. There is no automatic seal for `f`.
- Keep corrections, `dobropis` and payments separate. A replacement sale after sealing needs a new order. A person decides whether goods are suitable for stock. A credit does not make a receipt. The program’s 381 and 384 drafts are separate from this 380 connection. Cross-document checks are incomplete (#85).

For the difference between a following draft and the general guidance in `server/docs/einvoicing_providers.md`, see `einvoicing/service.rs` (`Prepare` and `follows`), `einvoicing/storage.rs` (`settle_submission`), `einvoicing/postman/tracking.rs` and `connect_tables/review/taken.rs` under `server/src/modules`.

### E2. The printed `Faktúra`

One Typst template in `profile.documents_typst`, enabled with root `Zakazka` and 30 bindings. The buyer comes through `Odberatel` from `adresar`, the goods from `Tovar`, the DPH rows from `DPH_zakazky`, so the page never calculates tax itself. `Stav` selects the title. The variable symbol is `C.Faktury` when it has only digits, up to ten. The sender is fixed text in `#let our` at the top of the source, because no table says which firm is ours.

- `renderer_version` is `typst 0.15.1 (9dfd3a08)`, the version in the desktop’s development shell. **Vystaviť dokument** is refused with any other compiler. A Typst upgrade needs a new template version.
- After editing the source, recompute `source_sha256` in the template, in `enabled_templates` and in every binding.
- The template library is shared by all years. Importing this file into a database that already holds another version of `Faktúra` is refused.
- The program prepares a draft of the page on every save of an order. Making it only when somebody presses the button was agreed and needs a program change.
- Nothing closes an order at `f`. Issuing again after a change makes edition 2 under the same number.

### F. Incoming mapping from a supplier

**`Príjem tovaru`** reads shared `received_invoices` where `Type code` = `380`. Receiving and archiving the original XML in the shared inbox is separate from taking its values into a year. See `server/docs/receiving_invoices.md`. The latter is a reviewed operation. Preview saves nothing. Allow commits the reviewed set together. There is no continuing synchronization from the XML and no posting to the books.

Use `Delivery date` if present, otherwise `Tax point date`, then `Issue date`. This supplies both the year suggestion and the effective date below. A January arrival with December delivery can belong in December. `other_year` is advisory. A closed year can pass the suggestion to the next open one. A source already taken by another year cannot be taken twice. The original XML importer also guards against importing an existing invoice again. Neither protection makes a manually entered bill number unique.

#### F1. Group `firm`

Identify the supplier separately from updating its data. Each eligible match is an alternative. Ignore a match with an empty value. Conflicting matches need a human choice. The same three tests find the existing `adresar` row and look up its underlying `company_directory` row when populating `Firma`.

| Incoming value | Condition | `adresar` match | Directory lookup |
|---|---|---|---|
| `Seller electronic address` | `Seller electronic address scheme` = `0245` | `DIC` | `tax_id` |
| `Seller registration id` | `Seller country` = `SK` | `ICO` | `registration_number` |
| `received_seller_tax_ids.Tax ID` via `Invoice` | `Tax scheme` = `VAT` | `IC DPH` | `vat_id` |

The scheme and country checks prevent unrelated endpoint identifiers and foreign registration numbers matching local tax or registration numbers. Main target `firm` may create `adresar`. Write `Firma` ← directory lookup, `Ucet` ← child `received_accounts.IBAN` via `Invoice`, `tel.` ← `Seller telephone`. Multiple differing account values leave no unambiguous child value. No directory creation or direct rewriting of registered name and address is mapped.

Review existing values individually. Equal values need no change. Empty fields can be filled after approval. Differences are offered unticked. A tick accepts that specific replacement. A different phone number alone never justifies a second firm. New rows can be corrected before approval.

#### F2. Groups `document` and `received_vat`

These are the two additions to the original receiving connection. They preserve the bill and its tax breakdown even if every goods line is skipped.

| Year field | Source |
|---|---|
| `Prijata_faktura.eFaktura` | Main `received` row links back to the shared invoice. |
| `Prijata_faktura.C.Faktury` | `Number` |
| `Prijata_faktura.Dodavatel` | Selected `firm` |
| `Prijata_faktura.Datum_vystavenia` | `Issue date` |
| `Prijata_faktura.Datum_dodania` | First available effective date above |
| `Prijata_faktura.Datum_splatnosti` | `Due date` |
| `Prijata_faktura.Na uhradu` | `Payable amount`, overriding the default gross when supplied |
| `DPH_prijata.Riadok_DPH` | Main `received_rate` links back to this `received_vat` row. |
| `DPH_prijata.Prijata_faktura` | The `received` bill row |
| `DPH_prijata.Sadzba` | `received_vat.VAT rate` |
| `DPH_prijata.Zaklad` | `received_vat.Taxable amount` |
| `DPH_prijata.DPH` | `received_vat.Tax amount`, preserving the supplied amount |

The second group iterates **each breakdown row**, without merging equal rates. `each` is `received_vat.VAT total`. Its parent reaches the source via `through` = [`received_vat_totals.Invoice`]. The link back belongs to the leaf. There is no direct `received_vat.Invoice`. The invoice gross and DPH row totals are computed locally. An incoming VAT category is used in the goods review but has no dedicated column on `DPH_prijata`.

#### F3. Optional group `goods`

For each `received_lines.Invoice` under the source, link an earlier `Prijem`, create a receipt, or leave the line out. Review quantities already physically received before creating stock. Leaving out a courier charge skips stock only. A left-out row can be reopened. When linking an existing receipt, `Prijem.Karta` locates the card and `Skladova_karta.C.Tovaru` locates the product.

| Target | Source or question |
|---|---|
| `Sk_Osnova.C.Tovaru` | `Ask(item_number)`, suggest next number |
| `Sk_Osnova.Tovar` | `Ask(item_name)`, initially `received_lines.Item` |
| `Skladova_karta.C.Tovaru` | Selected `item` |
| `Skladova_karta.Dodavatel` | Selected `firm` |
| `Skladova_karta.DPH %` | `Ask(vat)` for resale, suggest `received_lines.VAT rate` only if `VAT category` = `S` |
| `Skladova_karta.C.Karty` | `Ask(card_number)`, suggest next number |
| `Skladova_karta.Datum` | Effective date |
| `Prijem.Riadok_faktury` | Main `receipt` links back to the source `received_lines` row |
| `Prijem.Karta` | Selected `card` |
| `Prijem.Pocet_MJ` | `Quantity` × `Ask(pieces)`, initially 1 piece per unit |
| `Prijem.Cena` | Reduced `Line amount` divided by that same converted quantity |
| `Prijem.Datum` | Effective date |

`Reduced` apportions `received_discounts.Amount` via `Invoice` by line value only for `Charge` = text `false` and the same `VAT category` and `VAT rate`. Shares add to the discount. For lines of 60.00 and 40.00, a matching 10.00 reduction leaves 54.00 and 36.00. Two boxes of three on the first line mean six pieces at 9.00. Apply the same `pieces` answer in both expressions. Preserve unit precision until `Prijem.Spolu`. There is no allocation of charges or second subtraction of line discounts.

`item.remember` stores `Prevod_tovaru.Dodavatel` ← `firm`, `Kod_dodavatela` ← first of `Seller item ID`, `Item`, and `Jednotka` ← `Unit` as the key. It recalls `Tovar` ← `item` and `Kusov_v_baleni` ← `pieces`. An empty item represents an omitted choice. These are suggestions. A person still approves the review.

There is no pair for sale price `PC`, `Sarza`, `Balenie` or `V/P_cislo`. Do not ask the receiving connection to invent them. There is no exchange conversion, supplier order comparison, payment import, automatic posting or credit-note adjustment. A supplier `dobropis` (381) can exist in the shared inbox without satisfying the 380 filter.

### G. Both register connections and payments

| `Evidencia_faktur` | `Evidencia vystavených faktúr` | `Evidencia prijatých faktúr` |
|---|---|---|
| Source | `Zakazka` where `Stav` is `k`, `fs`, `s` or `f` | Every `Prijata_faktura`, electronic or paper |
| Group and main target | `owed_to_us` → `issued_invoice` | `we_owe` → `received_invoice` |
| `Faktura` | `C.Faktury` | `C.Faktury` |
| `Firma` | `Odberatel` | `Dodavatel` |
| `Smer` | Fixed `dlžia nám` | Fixed `dlžíme my` |
| `Datum_splatnosti` | `Datum_splatnosti` | `Datum_splatnosti` |
| `Spolu` | `Spolu s DPH` only at `k`, `fs`, `f` | `Na uhradu` |

Both follow their source and can create one row. A price correction can change the total without dropping partial payments. The number is display text. A payment targets the register row, so matching by number alone is unsafe. `Uhrada` inserts, edits, transfers and deletions change the related sums. A paid row stays visible. A negative balance can be an overpayment or refund owed. A zero balance alone cannot prove bank reconciliation.

- At `k` ↔ `f` the same balance survives even with payments. At `fs` later payments still count without changing the sealed document.
- At `s` keep the register row and clear the previously supplied `Spolu` with `only_when`. A fixed zero failed because fixed fields initialize only on creation. With no `Spolu`, the formula returns minus the sum of payments. Even an order cancelled before invoicing gets a row with blank `Spolu`. Reactivation at `k` restores the gross. An earlier trial reporting blocked paid cancellation predates this fix.
- Moving to `v`, `p`, `e` or `os` leaves the register condition. Removing the generated balance is possible only when unreferenced. Existing `Uhrada` links can block that change even after offsetting refunds. A linked supplier balance has the same deletion constraint. Preserve the history.
- There is no ordinary sale balance before `k` or `f` to receive an advance. A standalone 388 does not create one. A `dobropis` for 24.60 against 123.00 still leaves 123.00 recorded. The blueprint has no adjustment connection.
- A private trial left 184.94 payable in outgoing XML after the register reached 0.00. A direct `Child` read of `Evidencia_faktur.Uhradene` refreshed only after an order change. Payments do not edit `Zakazka` and are outside `items.each`. A separate experiment propagated the amount through the order, but that would change the approved location of `Uhradene`. Neither mapping is in this file. Check prepaid amounts manually and keep already taxed advances distinct from simple payments.

### H. New records and Duplicate

`common/src/carry.rs` defines `this`, `child` and `parent` destinations. Only the first two occur here. `increment` raises the trailing number and preserves its width, for example `2027/009` → `2027/010`. `copy` takes the named source, `today` uses today’s date and `clear` suppresses even a default. No `sticky` rule is configured. These are editable initial values.

| Open a new record | Effective defaults from the blueprint |
|---|---|
| `Skladova_karta` → same table | Increment `C.Karty` from `C.Karty`. |
| Card → child `Prijem` through `Karta` | Copy card `Datum` to receipt `Datum`. |
| `Zakazka` → same table | Increment both `C.Zakazky` and `C.Faktury` from `C.Zakazky`. Clear `C.DL`, `Datum_dodania`, `Datum_vystavenia`, `Datum_potvrdenia`, `Datum_splatnosti` and `Datum_zabalenia`. |

For a normal new row the rule refers to the source record. This differs from a connection’s `suggest_next` (highest matching number plus one) and `Desktop #104`’s Duplicate (last record). None allocates a unique number on the order.

Duplicate first copies the editable order and owned `Tovar` lines, including manually agreed prices. It does not copy payments, stock movements, the status posting, shipments or the invoice. The copy starts at `e`. With `Desktop #104`, only writable same-table `increment`, `today` and `clear` rules override copied values. Keep filter locks, ignore child, `copy` and `sticky` rules here. Load the last record once for increments. With order 1508 open, last order 1720 and last invoice 9000, **both numbers become 1721**. If the last record has no usable number, the number field stays empty and a person types it. The copied number is never repeated. Empty values must travel explicitly through preview and confirmation or the server inherits the originals.

The server replaces the owner link. A copied line shows the date of the new order, because `Tovar.Datum_dodania` is live. Five of the six header clears were imported and read back on a private copy, `Datum_vystavenia` was added the same way later. The changed desktop behavior was covered by focused tests and code review. A full desktop save with these rules was not confirmed.

### I. Evidence, limitations and deferred decisions

The following observations came from separate private copies or code review. They are useful regression examples. They do not establish that the current file was exercised end to end.

| Area | Evidence and limits |
|---|---|
| Warehouse and drafts | Reservation edits, card swaps, removal, skipping directly to `v`, rejection of `k` without delivery and switching `k` ↔ `f` with payments were tried on a private copy. A mixed-rate order gave 125.00 + 28.75 and 29.70 + 1.49, gross 184.94 in the order and exported XML. Acceptance was simulated in payment trials. No live send or complete desktop walkthrough was confirmed. |
| Tax changes | Earlier edits agreed to the cent. Later private runs reported a stack overflow changing 5 % to zero on a paid draft and another when adding a second rate at `k` during experiments. Cause, build sensitivity and reproducibility on the unchanged profile remain unconfirmed. Treat these paths as unresolved. |
| Incoming bills | Supplier DPH amounts of 34.84 and 2.00 survived resaving despite suggestions of 34.85 and 2.01. Two goods lines went into stock. The first implementation used a shortcut. The subsequent nested path was also tried. |
| Delivery address | On a private copy the XML kept the buyer in Nitra and delivered to Stavba 5, 01001 Žilina, SK. After the row was rewritten, orders at `e`, `k` and simulated `fs` kept the old street, also after saving again. Refreshing changed `e` and `k` with the draft, a sealed one refused. Duplicate copies the address. A used address cannot be deleted, an unused one can. **Nothing checks that the address belongs to the buyer.** An address of another firm reached the XML, and changing the buyer left the old address. Offering only fitting rows is discussed separately. |
| Payments | With `s` and 500.00 paid, the revised rule gave blank `Spolu`, −500.00 remaining and 0.00 after refund. Duplicate payment inserts can both count. Neither a positive nor a zero balance proves the document was sent. |
| Books and bank | Two invoices produced zero journal lines. Accounts, periods and posting templates needed independent setup. A direct posting experiment failed when the account link was expected as text on write. `Uhrada` lacks the account link for matching. CAMT.053 matching required an altered copy. Locking a verified accounting link failed on `account_id`. Accounting is part of the design. How invoices enter the books remains open. |
| No plain `Datum` on the order or its lines | A whole order went `p`, `v`, `k` and its draft had the right three dates and 369.00. In `rok_2017_prod11` this column was sent as the delivery date. Moving the delivery date by a day at `k` changed the line and the draft, and left stock and the one `Vydaj` alone. |
| Year change | Copying a profile carried definitions and default rules, leaving rows, personal overrides and period setup behind. Configured `carry_exact` transferred accounting balances only. January payments could not point to December register rows. Reopening remaining amounts once, stock and outstanding holds separately worked in a trial. No automatic handover of stock exists yet. Since `Evidencia_faktur` and `Uhrada` are global, no handover of debts is needed. This file was imported into 2017 and 2018. An order of 369.00 with 120.00 paid in December showed 249.00 left in January, and paying it there gave 0.00 in both years. A closed accounting year refuses bookings, but still accepts a `Prijem`, `Vydaj` or `Uhrada` dated in it. |
| Three dates | Entering 22 and then 23 December on the order changed the draft each time. `k` was refused before each of the three dates was filled, `f` too, and clearing `Datum_splatnosti` at `k` was refused. |
| Shared `Sk_Osnova` | A product created while receiving in 2018 was there in 2017. Each year kept its own 10 pieces of it. The second bill of the same supplier recognised the product in the same year only, because `Prevod_tovaru` is still local. |
| Multiple years | The XML failure without `Server #104` affected new intake, XML settings and shared export. Already imported documents remained usable. Identity is local to each year, but drafts share the global search. Check numbers across years. The preset groups uniqueness by seller and number, while order and manual bill numbers have no such protection. A suggested next number can still collide. |
| Operations | Deleting an imported profile failed while ledger postings referenced its columns. Do not rely on deletion to reset a trial. Large draft creation was slow in unoptimized trials and a concurrent save once required retry. Bulk import does not itself generate following drafts. Unlock alone does not refresh them. Removing a connection releases its managed records. |
| Paperwork | Example confirmation and delivery note PDFs were tried on a private copy with added templates. The actual file contains none. An enabled mapped template prepares drafts on save. An inactive template alone does not give on-demand printing. A trial print draft outlived its deleted order. No change to printing was approved. |

**Keep these decisions closed unless the owner reopens them.** No production tied to an order, stock totals on `Sk_Osnova`, second receipt on a card, duplicate purchase price on `Vydaj`, monthly combined invoice, manual `fs`, separate cancellation switch, automatic sending or automatic stock return. Keep DPH per rate and the single order total. Never replace supplier amounts with locally rounded amounts. Keep the approved seven register columns and three payment columns. Keep control of approval at intake, including when a suggestion only fills an empty field. Do not reopen courier choice or ask for an inventory of current printouts. Consider each optional paper only at its own step.

**Deferred work.** Leave legacy column review, transport pricing and the comparison backlog parked. Do not turn trial fields into defaults. The old `Datum`, `os`, `Obj`, whether the invoice number is also the payment reference, historical gross pricing and domestic zero-rate cases need actual business evidence. `C.DL` and hand entry of `V/P_cislo` are settled. The price charged to the customer for freight remains separate from a courier’s supplier bill. Several shipments do not implement partial stock issues.

Advances are wanted. Amounts, timing and possible multiple payments remain open. No advance table, posting-template prefill, automatic credit handling, reminders, overdue checks, stocktake, supplier ordering, connected price lists or bank reconciliation workflow has been agreed here. Showing a sales discount and using another currency are still open. Adjusting `JPC` changes the net price without displaying a discount. Receiving discounts in F3 does not provide that feature on sales.

### J. How to continue

1. Read the adjacent file and this guide first. Preserve every prod11 table, field and meaning. Ask separately about exactly one removal or rename, even if a wider proposal was accepted. Do not repeat unresolved memory questions already parked in an issue.
2. Take one small decision at a time. Show one order with actual numbers, where the value goes, the effect of a correction and the alternative’s drawback. Get an explicit yes before writing the change. Discuss any program change separately before implementation. Approval of a result does not approve unrelated fields from a trial.
3. Resolve prices, DPH, totals and business dates in the business tables. Map results outward. Never derive an order amount from the outgoing module. Respect incoming evidence. Today the outgoing issue date is still a draft input and the preset still computes its own totals. Do not add hidden helper columns. Preserve manual dates, optional steps, manual incoming approval and a separate manual send.
4. After agreement, try only that change on a private copy first. Use an isolated database, fictitious firms, a matching shared preset and compatible program versions. Import under a fresh year name and read back the actual definitions. Never use live records, credentials, providers or delivery. Keep a clean copy for comparison.
5. Exercise the chair example, shortage, change of card, reversal, deletion and skipped steps. Compare all three stock balances, tax rows, register and draft after each relevant edit. Include paper and electronic bills, different supplier cents, partial payment, refund and paid cancellation. For a relevant change, also inspect local XML, two years, Duplicate and simulated sealing. Record exactly what was tried and which results came only from reading code.
6. Compare the candidate with the starting file by name and content. Prepare the full replacement before writing. Apply only the approved difference and update this README with the date, reason, rejected alternative, example, affected mapping and remaining limits in the same step. Keep unapproved research out. No second approval round is needed for an unchanged agreed step.


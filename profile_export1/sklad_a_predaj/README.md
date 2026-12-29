# Warehouse sales with `sklad_a_predaj`

This file sets up one accounting year. It tracks goods from receipt to sale and shows who owes whom. This guide covers decisions through 29 December 2026.

## The workflow

You write each sale once, on the order `Zakazka`. The program turns it into an invoice in the `eFaktúra` tables. There you pick how the invoice goes out. **The program only suggests. It never picks, sends or issues anything by itself.**

| Step | What you do | What the program does |
|---|---|---|
| 1. Order | Create `Zakazka` with a customer and add the goods in `Tovar`. | Counts DPH and the total. `Stav` is **Nová zákazka**. |
| 2. Confirm | Enter `Datum_potvrdenia`. | Reserves the goods. `Stav` is **Rezervovať**. |
| 3. Deliver | When goods leave, write a `Vydaj` with the order and card. Enter `Datum_dodania` on the order. Print the `dodací list` if you need one. | The issue consumes the order’s reservation. The delivery date sets **Vydať tovar** and leaves any remaining pieces reserved. |
| 4. Prepare the invoice | In `Zakazka`, pick your firm in `Dodavatel` beside `Odberatel`. Enter `C.Faktury`, `Datum_vystavenia` and `Datum_splatnosti` and save once. | Writes the invoice into the `eFaktúra` tables and records that the customer owes the total. `Stav` is **Fakturovať**. |
| 5. Pick | Open **eFaktúra → Na odoslanie**, choose the invoice and click **Vybrať spôsob vystavenia**. Pick `eFaktúra` or only PDF. | Says what it suggests and why. |
| 6. Send or issue | Click **Skontrolovať**, read what it found and confirm. | Issues the invoice, makes its PDF from `faktura.txt` and locks the invoice and the order. |
| 7. Payment | Enter it in `Uhrada`. | Lowers what the customer owes. |

**The two ways in step 6 end like this.** Everything else is the same for both.

| You picked | What you click | What happens | How the order ends |
|---|---|---|---|
| `eFaktúra` | **Odoslať** | iPoštár gets the invoice. The PDF is made as soon as iPoštár accepts it. | **Odoslaná eFaktúra** |
| Only PDF | **Vystaviť iba PDF** | The PDF is made at once. Nothing is sent. Give the PDF to the customer yourself. | **Vystavená papierová faktúra** |

- **What the program suggests.** `eFaktúra` for a Slovak customer with an IČO, IČ DPH or DIČ. Only PDF for a Slovak customer without any of these numbers and for a customer abroad. Nothing when the customer or their country is missing. Both ways stay open to you. **From 1 January 2027 Slovak companies must get an `eFaktúra`, so go against the suggestion only when you are sure.**
- **Until step 6 the invoice follows the order.** Change the goods, a date or the customer on `Zakazka` and save. The invoice and the debt change with it. After a change check the invoice again.
- **If iPoštár refuses the invoice**, no PDF is made and the invoice stays open. Correct the order and send again, or pick only PDF.
- **After step 6 nothing on the order, its goods or the invoice can change.** You can still enter payments. A mistake is corrected by another document.
- **If nobody does step 5**, the invoice waits in **Na odoslanie** and the customer has nothing in hand, although the debt is already recorded. Look there every day.

Only PDF works without a connected digital postman.

## Set it up once

1. **Start with a new database.** A new year in an old database still shares its address book and document settings with earlier years. Keep the old database for its records. Update the program first. An older version refuses this file. A database whose `adresar` still has the column `Prijima eFakturu` refuses it too.
2. **Set up the shared company directory and the Slovak `eFaktúra` preset.**
3. **Set up your firm in `einvoice_adresar`.** Use its existing row or add one. Select the company in `Firma`, set `Currency code` to EUR and enter your IBAN in `Ucet`. Fill in `Banka`, `Register entry`, `Kontakt` and `tel.`. Write the BIC after the bank name in `Banka`. Repeat for each firm that issues invoices.
4. **Import `sklad_a_predaj.kompress-profile.json`** under the new year’s name in **Nastavenia profilu → Prenos štruktúry → Vybrať JSON návrhu → Skontrolovať plán importu → Použiť skontrolovaný import**. The first import creates the shared `adresar` if it is missing. Use `adresar` for customers. You can pick your own firm directly from `einvoice_adresar`.
5. **Set the dates of the year.** Open **Účtovníctvo** and click **Nastaviť účtovné dátumy profilu**. Leave **12 mesiacov**, enter 1 January of the year under **Dátum začiatku** and click **Uložiť**. For the next year also choose the last one under **Predchádzajúci účtovný profil**. Without these dates the program cannot know that an invoice delivered in January 2027 does not belong to 2026, and enters it there.
6. **Attach the invoice text to the `eFaktúra` tables and `dodaci_list.txt` to `Zakazka`**, see [The printed forms](#the-printed-forms). Without the invoice text the program cannot make any PDF.

**A year set up from an older file** misses some things. A new year from this file has everything. In an older one open **Nastavenia tabuľky** and add the link columns by hand: `Riadok_faktury` to `received_lines` in `Vydaj`, `Prijata_eFaktura` to `received_invoices` in `Zakazka`, `Riadok_odoslanej_faktury` to `einvoice_lines` in `Prijem` and `Vydaj`, and `Odoslana_eFaktura` to `einvoices` in `Zakazka`. Without the first two a `dobropis` cannot be linked there. For `Prijem` and `Vydaj` also set `V/P_cislo, Tovar` as **Stĺpce identifikujúce riadok**, otherwise a receipt has no name in the lists. Duplicate copies the two new columns of an order in such a year, so empty them in the copy. The connection `Príjem tovaru` has to be replaced as well, ask your administrator.

### Updating an existing year with reservations

Existing years keep their saved connections. **Link earlier deliveries before changing the reservation rule.** Otherwise the next order save can reserve shipped goods again or fail when the card has no free stock.

1. Review unfinished orders, including those at `v` and `k`. If a delivery in a closed month needs an order link or another correction, finish that order under the old rules before switching. Pause new issues and invoice submissions during the change.
2. Remove the automatic **Výdaj tovaru** connection if present. Keep the existing issue records. Make sure `Vydaj.Zakazka` is a link to `Zakazka`. Leave **Rezervácia tovaru** unchanged for now.
3. For every earlier shipment on an unfinished order, set `Zakazka` on the existing `Vydaj` and verify its `Karta`. Never enter the shipment a second time. Resolve any linked issue with a missing card or a blank, zero or negative quantity. Keep unrelated free stock movements unlinked. Require `Karta` and `Pocet_MJ` on `Vydaj`.
4. Edit **Rezervácia tovaru** in place. Include `p`, `v`, `k`, `fs` and `fv` in the condition on `Stav`. Keep the mappings for the line, order and card. For `Rezervacia.Pocet_MJ` choose **Zostávajúce množstvo**. Match `Tovar.PocetMJ`, `C.Zakazky` and `C.Karty` to `Vydaj.Pocet_MJ`, `Zakazka` and `Karta`. Save the connection.
5. Saving the setup alone does not replay old movements. Save each goods line of each open order and verify the remaining reservation by order and card before issuing more goods or sending any invoice. If two pieces were ordered and both already shipped, the hold must be zero even when the card is empty.

## Using the year

### Two chairs from order to payment

There are ten chairs on a stock card. On `Zakazka`, enter the number and customer. Add one `Tovar` line for two chairs at 150.00 EUR each before DPH. At 23 % the order comes to **300.00 + 69.00 = 369.00 EUR**.

**Save the dates on `Zakazka`.** The program sets `Stav` for you. You can enter several dates at once. Even a future date takes effect as soon as you save. Saving never sends and never issues an invoice.

**Write `Vydaj` when goods leave.** Enter `Datum`, `V/P_cislo`, `Zakazka`, `Karta` and `Pocet_MJ`. You can issue against the confirmed order before entering `Datum_dodania`. The two dates are independent. Changing a date never creates a second issue.

**Choose the order that reserved this card.** The first chair you issue takes the card to nine in stock, one reserved and eight free. The second leaves eight in stock, all free. If you issue three together, two come from this reservation and one must be free. With no remaining reservation for the selected order and card, you cannot create or increase a linked issue, even when some stock is free. Leave `Zakazka` empty only for a movement from free stock, such as a return to a supplier.

| What you see | What you save on the order | What happens by itself |
|---|---|---|
| Nová zákazka `e` | No confirmation or delivery date. | All ten chairs remain free. |
| Rezervovať `p` | Enter `Datum_potvrdenia` before delivery. | Ten remain in stock, two reserved, eight free. |
| Vydať tovar `v` | Enter `Datum_dodania`. The issue or due date is still empty. | The reservation stays until you issue the chairs. After one `Vydaj` for both, eight remain, all free. No invoice exists and nobody owes anything yet. |
| Fakturovať `k` | On `Zakazka`, choose `Dodavatel` and enter `Datum_dodania`, `Datum_vystavenia`, `Datum_splatnosti` and `C.Faktury`. You can save them together. | The invoice in the `eFaktúra` tables follows the order, for every customer. The customer owes 369.00 EUR. Stock does not change. |
| Zrušiť zákazku `s` | Choose this by hand before closing, with the chairs back. | The invoice disappears from the `eFaktúra` tables and a reservation ends. If you already wrote `Vydaj`, delete it by hand, then all ten are free. The payment record stays. |
| Odoslaná eFaktúra `fs` | Send the invoice. The program alone sets this when iPoštár accepts it. | The order, goods, tax rows, invoicing entry and the invoice are locked. Eight chairs remain. You can still enter payments. |
| Vystavená papierová faktúra `fv` | Issue the invoice only as PDF. The program alone sets this together with the PDF. | Everything is locked in the same way. Eight chairs remain. You can still enter payments. |

**Corrections.** An invoice number cannot be empty or just spaces. Clearing a date before closing restores the state for the remaining dates. If a payment already refers to the invoice, the program refuses a change that would remove it. Check the invoice and payment named in the message.

**Exceptions.** On a saved order, use `Stav` in the form or list. You need permission to change `Fakturacia`. Otherwise you see the state as text. **Automaticky** means the dates decide. **Nastavené ručne** keeps a manual state, including cancellation, when dates change. Choose **Obnoviť automatický výpočet** to let the dates decide again.

**Orders from a CSV file.** Imported goods lines and issues follow the reservation rule. Import the goods before their issues and confirm the order first. The import page names the automatic steps it leaves out. If you may not see every table a step uses, it only says that some steps are left out. An imported order stays at `e`, even with all its dates. It has no row in `Fakturacia`, no reservation, no DPH rows and so no totals, no debt in `Evidencia_faktur` and no invoice. `Stav` cannot be chosen by hand yet either.

To get all of it, change something on every `Tovar` line and save it. Then do the same on every order. Saving only the order sets its state and reserves the goods, but the DPH and the amounts stay missing until every goods line is saved too. You can also type the orders in instead of importing them. Do not import `Fakturacia`, because the next save of the order is then refused. An imported `Prijata_faktura` has no debt until you change and save it too.

**Collect.** When 200.00 EUR arrives, record it in `Uhrada`. Under `dlžia nám` in `Evidencia_faktur`, `Zostava` falls to 169.00 EUR. The last 169.00 EUR brings it to 0.00 EUR. Check both payments against the bank statement.

**If the buyer pays 200.00 before closing and you cancel**, `s` leaves `Spolu` blank and `Zostava` at −200.00. Enter the refund as −200.00 in `Uhrada` to reach 0.00. After closing, issue a separate `dobropis` for a credit. Decide whether to restock through a new card and `Prijem`.

### The printed forms

The year starts without printed forms. There are three files.

| File | What it prints | Where it is attached | What issuing it does |
|---|---|---|---|
| `faktura.txt` | The invoice, sent or not | The `eFaktúra` tables, `einvoices` | Closes the invoice and its order in step 6 |
| `faktura_eu.txt` | The same with the sentence on paragraph 43 | The `eFaktúra` tables, `einvoices` | The same |
| `dodaci_list.txt` | `Dodací list` with driver, SPZ, OP number and two signatures, without prices | `Zakazka` | Closes nothing |

Use `faktura_eu.txt` only for goods supplied to a firm in another EU country when the paragraph 43 wording applies. Check the destination and wording yourself.

**Before the first use** replace the sample details of your firm in `dodaci_list.txt`, including `xxx`. The delivery note uses the details in that file. The two invoice files need no change. They take your firm, bank and IBAN from the invoice, and the invoice takes them from `einvoice_adresar`. Only `KS 0008` is fixed text. Keep the names in double braces. They are real tables and columns.

**Attach the invoice.** Select the new year first, the shared profile has no printed forms. Open **Dokumenty → Šablóny → Importovať šablónu → Importovať textový súbor** and choose `faktura.txt`. Open **4. PDF (voliteľné)** and set the page as in the table below. Enter `Faktúra` as **Názov šablóny**. **Použiť existujúce tabuľky** names `einvoices` with its accounts, lines, line properties and tax rows. Click **Pripojiť šablónu**. If the program says that it cannot use the shared table, click **Skúsiť znova**. If that does not help, look under **eFaktúra → Tabuľky faktúr** whether the invoice tables are set up, and ask for access to the XML mappings. Do not choose **Vytvoriť nové tabuľky**, the tables are there already. Repeat with `faktura_eu.txt` and the name `Faktúra do EÚ`. With both attached you pick one under **Šablóna PDF** in step 6, before **Skontrolovať**.

**Attach the `dodací list`.** Do the same with `dodaci_list.txt` and the name `Dodací list`. **Použiť existujúce tabuľky** names `Zakazka` with the goods from `Tovar`.

| 4. PDF (voliteľné) | Value for all three files |
|---|---|
| **Papier** | A4 |
| **Orientácia** | Na výšku |
| **Veľkosť textu (pt)** | 10 |
| **Okraje (mm)** | **Horný** 11, **Dolný** 11, **Ľavý** 20, **Pravý** 20 |

The page is saved with the form. It stays when you import a changed text, copy the year, or export and import the blueprint. **Do not set a closing rule on `dodaci_list.txt`.** The two invoice forms offer none. The program closes the invoice and its order by itself when the invoice is issued.

**Print the `dodací list`.** Fill in `C.DL`, `Sofer`, `SPZ` and `c.OP` on the order. Open **Dokumenty** there, choose **Dodací list** and click **Vystaviť dokument**. You can do this before or after the invoice. The driver signs under `Podpis vodica` and the person who takes the goods under `Podpis`.

**Print the invoice again.** Open **eFaktúra → Na odoslanie**. A sent invoice is under **Doručenia**, one issued only as PDF under **Vystavené iba ako PDF**. Click **Otvoriť vystavené PDF**, then **Tlač** or **Uložiť PDF**. Check long names and page breaks before giving it to the customer.

### Where the 23 steps are recorded

| Step | Where to look | Step | Where to look |
|---|---|---|---|
| 1 Order received | New `Zakazka` with its customer | 13 Ready for dispatch | `C.DL`, then print the `dodací list` |
| 2 Draft | `e` and `Tovar` | 14 Dispatched | Write `Vydaj` on the day the goods leave. |
| 3 Under review | Check lines at `e` | 15 Courier collection | `Datum_vyzdvihnutia` in `Preprava`, no form |
| 4 Confirmed | `Datum_potvrdenia` reserves the goods | 16 In transit | Track with the courier |
| 5 Reserved | `p` | 17 Out for delivery | Courier only |
| 6 Ready to pick | `Rezervacia`, no printed list | 18 Delivered | Enter `Datum_dodania` |
| 7 Picking | Remain at `p` | 19 Invoiced | Send at `k`, which ends at `fs`, or issue only the PDF, which ends at `fv` |
| 8 Picked | No separate mark | 20 Awaiting payment | Positive `Zostava` |
| 9 Packing | Use the same lines | 21 Paid | `Uhrada` and bank record |
| 10 Packed | Optional `Datum_zabalenia`, no list | 22 Reconciled | Compare with books by hand |
| 11 Transport ordered | `Datum_objednania` in optional `Preprava` | 23 Completed | Check delivery, invoicing and settlement. No extra letter. |
| 12 Shipment registered | `Preprava.C.zasielky`, label from courier | | |

### Receiving goods and paying suppliers

Open the supplier’s `faktúra` under **eFaktúra → Prijaté**, tick it off and approve it, see [Tick off a received invoice](#tick-off-a-received-invoice). Skip carriage for stock and check pack sizes. Enter paper bills and DPH by hand. At 23 %, our calculation on 151.50 gives 34.85. Keep the supplier’s 34.84. We owe **186.34 EUR** under `dlžíme my`. Enter 186.34 when you pay.

### Where to enter things

| Table | Your part and what fills itself |
|---|---|
| `adresar` | Choose a firm and add contact details. |
| `einvoice_adresar` | Set up your own firm and its bank details here before invoicing. The program finds or adds the buyer by company. |
| `Dodacia_adresa` | One row for each place where a customer takes goods. Pick it on `Zakazka` and the street, town, postal code and country fill themselves. Enter `Stat` as a code such as `SK`. Leave the order empty to deliver to the firm itself. |
| `Otvaracie_hodiny` | Optional. Say what it is in `Nazov`, for example an office, or pick the delivery address. Then days, from and to. A lunch break is a second row. |
| `Sk_Osnova` | Give a product its number and name once. Every year uses the same list. |
| `Skladova_karta` | Choose the product and fill in `DPH %`. Enter 0 for a zero sales rate. Enter `Sarza` and, if known, `Expiracia`. Stock, reservations, free units and value follow movements. |
| `Prijem` | Enter or accept the date, quantity and unit cost. It adds stock and calculates value. |
| `Prevod_tovaru` | Enter how many pieces the supplier’s box or another unit holds. The program adds the rows by itself and remembers the product. |
| `Zakazka` | Choose the customer in `Odberatel` and your firm in `Dodavatel`. Enter the order number and dates. You can fill in the seller and invoice number when you complete the invoice dates. Enter the customer’s order number in `Obj`. The state, totals and `VS` fill themselves. |
| `Tovar` | Pick a card and quantity. Check the suggested price and DPH. The line adds up. |
| `Fakturacia` | One row per order appears automatically. Change the seller, dates and invoice number on `Zakazka`. Use the state list only for exceptions. |
| `Rezervacia` | Pick the remaining quantity by order, batch and expiry. Skip rows with zero pieces. A correction on the card changes this list. The order line keeps its copy. |
| `Vydaj` | Write it by hand when goods leave, one row for each card and order. Enter `Datum`, `V/P_cislo`, `Zakazka`, `Karta` and `Pocet_MJ`. The card supplies the product, batch and sale price. Type over `Cena` if you agreed another price. |
| `Preprava` | Enter one row per shipment. The order shows the count. |
| `DPH_polozka` | Each goods line joins its DPH rate automatically. |
| `DPH_zakazky` | Read one base, DPH and total per rate. Duplicating the order, or restoring an older version with its lines, calculates them again from the goods. |
| `Prijata_faktura` | Check supplier, dates and amount due. The DPH rows give the total. |
| `DPH_prijata` | Keep the supplier’s amounts. Paper entries get a suggested DPH. |
| `Evidencia_faktur` | Read both directions, totals, payments and balances together. One list for all years. |
| `Uhrada` | Enter date, invoice and amount for each payment or refund. Also shared by all years. |
| `Uc_Osnova` | Set up the accounts and their classes. |
| `Uctovnictvo` | Enter the books separately, with the same three dates. `Datum_dodania` selects the period. |

### Before you send

- An `eFaktúra` needs the customer’s order number or their reference ([Peppol R003](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-peppol/PEPPOL-EN16931-R003/)). Enter the order number in `Obj` on the order. If the customer gave you none, enter their reference in `Buyer reference` on the invoice. Check seller, account, dates and amount due. If the customer already paid something, the invoice still asks for the whole amount.
- A zero rate needs a reason. Enter it in `Exemption reason` on the tax row of the invoice, also for only PDF.
- For an ordinary domestic sale covered from 1 January 2027, issue within 15 days of delivery. Delivery on 10 February gives 25 February. Track this yourself. The order has no countdown. The separate invoice check can show a deadline. See [VAT Act § 85o(2), (3) and (6)(a)](https://static.slov-lex.sk/pdf/SK/ZZ/2004/222/ZZ_2004_222_20270101.pdf).
- A `dobropis` leaves the recorded debt unchanged. There is no order confirmation yet.

### Why these choices were made

| Date in 2026 | Decision | What would go wrong otherwise |
|---|---|---|
| 24 Dec | One final `faktúra` per order. Send by hand, close on the final result. | A queued message is still pending. Later edits would change the record of what went out. |
| 25 Dec | Separate years share invoices and addresses within one business. Review incoming changes. | A January bill can belong to December. A changed phone number must never create a second supplier. |
| 26 Dec | Sell finished stock only. Count it on the card. | Planned production and pooled batches could promise unavailable goods. |
| 26 Dec | One letter controls the whole order. Drafts follow edits. | A separate cancel switch or a refresh button could leave an old draft ready to send. |
| 27 Dec | One receipt per card. Issue at dispatch. Read cost on the card. | Adding two unit costs distorts value. Waiting for invoicing leaves departed stock for sale. |
| 27 Dec | Separate delivery and due dates. Calculate sales DPH once per rate, keep supplier figures. | January payment terms could move a December sale. Rounding each line can change cents. |
| 27 Dec | Keep both debts together and every payment separate. Send before payment if needed. | Deleting a paid cancellation hides the refund. Waiting for money may delay the buyer’s bill. |
| 27 Dec | Keep one order per bill. | Combining orders would lose their separate histories. |
| 27 Dec | `Datum_vystavenia` on `Zakazka` and `Uctovnictvo`. The `eFaktúra` takes it from the order. | The issue date would exist only on the `eFaktúra`, and the books would not show it. |
| 27 Dec | The plain `Datum` on `Zakazka` is removed. Each `Tovar` line shows `Datum_dodania` of its order. | Nobody could tell which date it means. The three named dates say it, and a line cannot differ from its order. |
| 27 Dec | Require delivery, issue and due dates at `k`. | An invoice needs all three dates. |
| 27 Dec | No rows are moved over from the 2017 file. The new file starts empty. | Old columns with an unclear meaning would have to be guessed for every old row. |
| 27 Dec | `Sk_Osnova` is shared by all years. | Every year would need the same goods typed again, and the new-year button could not tell which goods a card holds. |
| 27 Dec | Payments may be dated in a closed year. The few orders still open on 31 December are entered again in the new year by hand. | Refusing a payment that really arrived helps nobody. Moving a handful of orders is not worth a new function. |
| 27 Dec | Optional dates and shipments. Keep transport pricing for later. | One box number cannot cover several shipments. Missing paperwork must never stop dispatch. |
| 27 Dec | `Evidencia_faktur` and `Uhrada` are shared by all years, like `adresar`. | A December bill paid in January would have to be typed again as a new debt, and the two copies could differ. |
| 27 Dec | Delivery addresses are an own table under the customer, shared by all years. The order keeps a copy. | Typing the address on each order repeats work and mistakes. A live address would rewrite where old goods went. |
| 27 Dec | Closed books also close the stock. After January is closed, no `Prijem` or `Vydaj` dated in January or earlier can be added, changed or removed. A closed year refuses every one. | Stock could change under a balance that is already closed. |
| 27 Dec | `Prijem` and `Vydaj` always need a date. Only `Vydaj.Datum` records the day the goods left. | Goods can leave on 30 January and be entered on 2 February. |
| 27 Dec | A link offers only rows that fit. `Dodacia_adresa` of the buyer, `Rezervacia` lines of its own order, `Otvaracie_hodiny` of the same firm. | An order could be sent to the address of another customer. |
| 27 Dec | Three papers: `dodací list`, `faktúra` and `potvrdenie objednávky`. Each only when somebody presses the button. The last one is not ready. | A paper made by itself for every order is mostly waste. Saving a changed date must never issue an invoice. |
| 27 Dec | One `eFaktúra` belongs to one `Prijata_faktura`. A second bill with the same `eFaktura` is refused. Paper bills leave it empty. | The same bill entered twice would double what we owe. |
| 27 Dec | Use plain text for the printed forms. | The old layout required editing a file outside the program. |
| 27 Dec | Restore the form with 77 characters per line. Give domestic and EU sales separate buttons. Print the actual due date, rates and EUR. | The text template cannot decide when to include the paragraph 43 wording. |
| 27 Dec | Keep the text of the invoice in `faktura.txt` and `faktura_eu.txt`, outside this file. | The layout is long and has nothing to do with the logic of the tables. |
| 27 Dec | Prefix the order number with the year for `VS`. Show net and DPH totals on the order. Copy expiry with the batch. | The order number is always filled in. The totals are visible without opening the tax rows. A later card change must leave the order line intact. |
| 27 Dec | Require the sales rate on every stock card. | An empty rate used to stop the order later at `Sadzba`. |
| 27 Dec | Drop `os` from new years. | No rule needs it. |
| 27 Dec | With the desktop update, Duplicate resets numbers and dates. Keep old fields pending review. | Copying an old number risks billing twice. Guessing a field’s meaning can lose history. |
| 28 Dec | Set the state from saved dates. Show words for exceptions and require the invoice number. | A separate manual step can leave stock behind or create an invoice without a number. |
| 28 Dec | One invoice in one place. Every invoice is written into the `eFaktúra` tables, also one that is never sent, and the printed page reads only these tables. | The invoice would be filled in twice, once for sending and once for paper. The two could differ. |
| 28 Dec | A person picks `eFaktúra` or only PDF on the invoice. The program only suggests and says why. | A wrong entry in the address book would send the sale the wrong way, and nobody would look at it. |
| 28 Dec | A PDF is made both ways, from the same text. | The customer would get a different page depending on the way. |
| 28 Dec | The driver, SPZ and OP number are on the `dodací list` only. | The `eFaktúra` tables have no place for them, and an invoice does not need them. |
| 28 Dec | Two separate ends, **Odoslaná eFaktúra** and **Vystavená papierová faktúra**. | One shared word would say that a paper invoice was sent. Later nobody could tell which way an order went. |
| 28 Dec | The program adds each customer to `einvoice_adresar`. | Every invoice needs its customer there. Somebody would have to enter each customer twice. |
| 28 Dec | Close the order on electronic acceptance or on issuing the invoice only as PDF. Count each DPH rate again on Duplicate. | A final sale must stay unchanged. A copied sale must count every rate once. |
| 29 Dec | Enter `Vydaj` by hand. Select the order to use its reservation. | Goods can leave in several shipments. Only the matching order and card can supply reserved pieces. |
| 29 Dec | `Prijem`, `Vydaj` and `Zakazka` each have a column for a received and for a sent `eFaktúra`. Goods point to one line, an order to the whole invoice. All are optional. | Goods returned to a supplier leave through `Vydaj` and belong to a received `dobropis`. Goods returned by a customer come in through `Prijem` and belong to a sent one. A `dobropis` is its own order, so an order never needs two. |
| 29 Dec | The program creates the company of a new supplier from the received `eFaktúra`. When somebody of that name is there already and no number tells whether it is the same one, a person decides. | Every bill of a new supplier would wait until somebody enters the company by hand. One supplier entered twice would split what we owe. |
| 29 Dec | The program creates only what is certain. Boxes without known pieces, dates outside the year, an invoice received twice and goods that may be there already wait for a person. | A wrong count of pieces gives wrong stock and a wrong price, and nobody would look for it. |
| 29 Dec | A received `eFaktúra` is a checklist. A link made by hand counts like one made by the program, and only a person approves. | Whoever enters bills by hand would have to do the work twice. A `dobropis` or a rare kind of bill could never be finished. |

### Which `eFaktúra` belongs to it

| Table | Received `eFaktúra` | Sent `eFaktúra` |
|---|---|---|
| `Prijem` | `Riadok_faktury`, goods you buy | `Riadok_odoslanej_faktury`, goods a customer returns |
| `Vydaj` | `Riadok_faktury`, goods you return to a supplier | `Riadok_odoslanej_faktury`, goods you sell |
| `Zakazka` | `Prijata_eFaktura` | `Odoslana_eFaktura`, the invoice of this order |
| `Prijata_faktura` | `eFaktura`, the whole bill | |
| `DPH_prijata` | `Riadok_DPH`, one DPH row of the bill | |

Pick them from the list by hand, or link and create the records from the page of the received invoice. When the program creates records by itself, it fills in only `Prijata_faktura.eFaktura`, `DPH_prijata.Riadok_DPH` and `Prijem.Riadok_faktury`. A link is a note, it changes no stock, price or debt. Leave it empty when there is no `eFaktúra`.

**Clear the link before you cancel.** While an order or goods point to an invoice that is not sent yet, the program refuses to remove that invoice or its line. Empty the column first, then cancel the order or remove the goods line.

**Pick `Odoslana_eFaktura` before sending.** Sending locks the order. Duplicate leaves both columns of the order empty.

### Tick off a received invoice

Choose the year, open **eFaktúra → Prijaté** and click **Otvoriť** beside the invoice. You see the invoice and beside it a list of what is on it: the whole invoice, each DPH rate and each line. One of them is ticked when a record points to it through a column like those above. It does not matter who made the link. You type nothing on this page. Records are changed only on their own page.

| Button | What it does |
|---|---|
| **Pripojiť** | Links a record you already have. |
| **Vytvoriť** | Opens a new record and fills in what the invoice says. In `Vydaj` and `Zakazka` it fills in only the link to the invoice. Add the rest and save. You come back to the invoice. |
| **Netreba** | For something that gets no record, such as electricity. It counts as done. **Predsa treba** takes it back. |
| **Vytvoriť všetko, čo chýba** | **Switched off for now**, so the button is not there. Create the records one by one with **Vytvoriť**. When it is on, it creates the supplier, the bill, the DPH rows and the goods of a `faktúra` (380) in one step, but only what is certain. Everything else stays open and says why. |
| **Schváliť**, **Odmietnuť** | Your decision. The program never decides, also when everything is ticked. |

- **Nobody has to use this page.** Enter the record as usual and pick the invoice, the DPH row or the line in its column. It is ticked here too.
- **A `dobropis` turns the direction round.** Goods you return to a supplier leave through `Vydaj`. The program does not guess the direction and creates nothing for a `dobropis`. You decide which table the record belongs to, and a link from any of them counts. **Vytvoriť** fills in the number, the supplier, the dates, the rate and the price of one piece. Enter the counts and amounts yourself, with the right sign.
- **A difference only informs you.** The page says for example `faktúra 2 ks, Prijem 1 ks`. Several receipts of one line are added up.
- **Nothing has to be linked.** You can approve an invoice with open lines too.

**What waits for you, and why.** While **Vytvoriť všetko, čo chýba** is switched off, everything waits for you, and the page still names what to look at. When it is on, the program leaves open whatever it would have to guess. Do that part with **Pripojiť** or **Vytvoriť**, or answer all questions of the invoice on one page, see [F](#f-incoming-bills). Then click **Vytvoriť všetko, čo chýba** again for the rest.

| What waits | Why | What you do |
|---|---|---|
| A line in boxes, or goods you already have in kilograms, metres or litres | Nobody has said yet how many pieces one unit holds. New goods in kilograms, metres or litres do not wait. They are created with the count and price of the invoice. | Create the receipt with the right number of pieces. To have it remembered for the next time, see [F3](#f3-goods-only-if-you-want-them-in-stock). |
| Everything, because of the date | The date of the delivery belongs to another year, or to no year you have. | Choose that year or set it up first. This works only when the dates of the year are set, see [Set it up once](#set-it-up-once). If the invoice really belongs here, link or create one record by hand. After that the program creates the rest here. |
| Everything, because the invoice came twice | Another invoice of the same supplier has the same number. Both have the label **možný duplikát**. | Compare the two and reject the wrong one. The program then creates the right one. If the wrong one already has records here, delete them first, otherwise the bill would be there twice. If both are right, enter both yourself. |
| The invoice, because of the supplier | You already have a company of that name, but no number tells whether it is the same one. Or only one of its numbers fits. | Create the bill with **Vytvoriť** and pick the supplier there, or add a new one. |
| The invoice, because the bill may be there already | `Prijata_faktura` has a bill of this supplier with the same number and an empty `eFaktura`. Spaces, signs, capital letters and leading zeros make no difference. A bill with another number does not matter. | The page names that bill. Link it if it is the same one. Otherwise create a new one with **Vytvoriť**. |
| A line, because the goods may be there already | `Prijem` has the same goods from this supplier with the same number of pieces and an empty `Riadok_faktury`. Or `Sk_Osnova` has a product of the same name that nobody has used for this supplier yet. | The page names that receipt or product. Link the receipt, or create a new one with the right product. |
| All lines with a date in a closed month or year | Stock in a closed period cannot change. Any other refusal of a table concerns only its own line. | Open the period, or create the receipt with a later date. |
| A line with a minus, or counted in hours, days or months | It can be a discount, a return or work. | Decide where it belongs, or choose **Netreba**. |
| Everything, because you rejected the invoice | Nothing is created from a rejected invoice. | If you rejected it by mistake, approve it first. |
| Everything, because the amounts contradict each other | For example 400.50 with DPH and 999.99 to pay, without an advance or rounding that explains it. | Ask the supplier. Reject the invoice, or enter the bill by hand with the right amount. |
| The bank account of a new supplier | iPoštár warns that the account has changed. It gets into `adresar` only after a person confirmed it. | Everything else is created, only `Ucet` stays empty. Check the account with the supplier and confirm it when you approve. Then enter `Ucet` yourself, it is not filled in later. |
| Goods of a supplier from abroad | The program does not take the DPH rate of another country for your sales. | Create the stock card with your `DPH %` and then the receipt. Or answer **Sadzba DPH pri predaji** in **Kontrola**. |
| A line or the invoice with a missing value | For example a bill in another currency, a new supplier without a country or a line without an ordinary DPH rate. | Enter the value on the record. |

The DPH rows and the goods need the bill, because the bill says who the supplier is. While the bill waits, they wait too. Enter `Dodavatel` when you write the bill by hand.

**DPH rows you wrote by hand.** If the linked bill already has a DPH row with the same rate and an empty `Riadok_DPH`, the program does not add a second one, even when the amounts differ by a cent. The page names that row. Link it.

**Approve or reject.** Approving saves your decision with your name and the time. It pays nothing and writes nothing into your tables. If something is still open, the program asks once more. The supplier hears of it only if you tick it, and that promise to pay cannot be taken back. If the supplier has a new bank account, call them on a number you already know and tick **Potvrdzujem, že nový účet je overený**. When you reject, choose the reason. The supplier is told unless you take the tick off. You decide only with these two buttons, and the supplier is told only from here. You can also tell them later with **Oznámiť dodávateľovi**. If a linked record is deleted after the approval, the invoice stays approved and says **zmenené od schválenia**.

**The list** shows under **Nedokončené** what has something open and under **Na schválenie** what is done and waits for your decision. The others are **Schválené**, **Odmietnuté**, **Problémy** and **Všetky**.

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

See #94 for old fields, dates and zero DPH, #42 for stock valuation, #96 for transport prices, #97 for bank matching and year change, #98 for `Obj` and `ObjObj` and #85 for advances and corrections. A visible discount and another currency are still wanted.

---

## Reference for setting up the year

### A. Shared tables and year setup

Use `sklad_a_predaj.kompress-profile.json` for each year. It defines 15 tables for the year and six shared tables. The seven connections are described below. If this guide and the file ever disagree, the file counts.
- The file uses version 5 of the profile format. The currency is EUR.
- The `modules` list is `sales`, `bank_reconciliation`, `pricing`, `accounting`, `documents_text`, `financial_reports_basic`, `posting_templates`, `carry_exact`, `connect_tables`. They switch functions on. Accounts, price lists and bank matching still have to be set up. `documents_text` is on and holds no form, see E4. One price rule comes with the file, `Odberateľ, potom množstvo`, the customer first and then the quantity. It allows a price entered by hand and asks for a reason. No price list uses it yet.
- Set up the shared company directory and the Slovak `eFaktúra` preset once. The years reuse `adresar`, `Sk_Osnova`, `Evidencia_faktur`, `Uhrada`, `Dodacia_adresa` and `Otvaracie_hodiny`. Keep the file for later years because a year export can omit `Otvaracie_hodiny`. Leave `company_directory` in the shared area. The preset brings its own address book `einvoice_adresar`. Match a firm by the company it links to, not by the address book row number.
- The inbox, the original electronic invoices, your own invoices and closed documents are shared across years. All `received_*`, `einvoice_*` and `einvoices` tables below are shared too. The connections belong to the year. The program remembers which order an invoice came from. It does not fill in `Zakazka.Odoslana_eFaktura`. Stock and orders belong to one year. `Evidencia_faktur` and `Uhrada` are shared, so every year sees the same balances. Bank matching cannot use `Uhrada` yet (#100). Save the list of open balances on 31 December, because later payments change it. Closing a year does not yet stop a payment dated in that year.

### B. Table and column inventory

A link points to a row. A live value follows later changes. A copied value keeps what was there when you chose the row. Amounts are in EUR and rounded to cents where a line says so. `link(X)` means that the column points to a row of table X. Section C lists the calculations.

#### B1. Products and stock

- **`Sk_Osnova`** is shared by all years. A renamed product shows its new name in every year. `C.Tovaru` is `int`, `Tovar` is `text`. This is the product catalogue. Putting stock here would obscure which card can supply a line.
- **`Skladova_karta`** has `Datum` (date), `C.Tovaru` (link to `Sk_Osnova`), live `Tovar` from that product, unique `C.Karty` (text), required `DPH %` (numeric sales rate), `Sarza` (text), optional `Expiracia` (date), `Balenie` (text), `Dodavatel` (link to `adresar`) and sale unit price `PC` (money). `Nakupna_cena` (money) takes the purchase unit cost from the receipt. `Hodnota` (money, rounded to cents) values physical stock at that cost. `Pocet_MJ`, `Rezervovane` and `Volne` count pieces in stock, reserved and free. The movements fill them and none may go below zero. The separate free balance prevents two orders consuming the same chairs. Card links show the card, product, batch and expiry. This also distinguishes cards on `Prijem` and `Vydaj` without storing another date on either movement.
- **`Prijem`** belongs to `Karta` (required unique link to `Skladova_karta`). A card may await its first receipt. `Datum` (date), `V/P_cislo` (text) and `Riadok_faktury` (link to `received_lines`) identify the movement and optional evidence. `Riadok_odoslanej_faktury` (link to `einvoice_lines`) is for goods a customer returns. `C.Tovaru` copies the card link, `Tovar` reads the product name live, `Sarza` copies the card batch with override. `Cena` (money, not rounded to cents) becomes `Nakupna_cena` on the card. `Spolu` (money, rounded to cents) is the cost of the whole receipt. `Pocet_MJ` (numeric) adds to both physical and free stock. Raise the quantity on this one receipt for more of the same stock. A second receipt would add its unit price to the first. `Datum` is required. A receipt dated in a closed month cannot be changed.
- **`Vydaj`** requires `Datum`, `Karta` and `Pocet_MJ`. An issue dated in a closed month cannot be changed. The optional `Zakazka` link selects the order whose reservation to use. `Riadok_faktury` (link to `received_lines`) and `Riadok_odoslanej_faktury` (link to `einvoice_lines`) are optional. `Pocet_MJ` (numeric) subtracts from physical and free stock via `Karta` (copied link to `Skladova_karta`). `V/P_cislo` is text entered by hand. `C.Tovaru`, `Tovar` and `Sarza` behave as on `Prijem`. `Cena` copies the card’s `PC` with override. `Spolu` (money, rounded to cents) is the sales value. Read the cost on the card.
- **`Rezervacia`** requires `Zakazka` (`link(Zakazka)`), `Polozka` (`link(Tovar)`, unique) and `Karta` (`link(Skladova_karta)`). There is one hold for each active goods line. Its quantity is the part still waiting to be issued. `Tovar`, `Sarza` and `Expiracia` are live card values for picking. `Pocet_MJ` (numeric) adds to reserved and subtracts from free. No physical issue occurs here.
- **`Prevod_tovaru`** requires `Dodavatel` (`link(adresar)`), `Kod_dodavatela` (text) and `Jednotka` (text). The three are unique together. `Tovar` links to `Sk_Osnova` and `Kusov_v_baleni` is numeric. Remembering the unit avoids treating a piece as a box.

#### B2. Orders, dispatch and sales tax

- **`Zakazka`** requires `C.Zakazky` (text). `C.Faktury` (text) and `Dodavatel` (`link(einvoice_adresar)`) are required when invoicing. The hidden `Ucet_dodavatela` reads `Ucet` from the selected seller. `Odberatel` links to `adresar`. `Firma` follows `Odberatel.Firma`. The program accepts the same number twice, so check both numbers. `VS` (text) is calculated from the year of `Datum_dodania` and `C.Zakazky`, and stays empty until delivery. Use digits only in `C.Zakazky` and leave the year out. `C.DL` (text) is confirmed as the delivery note number. `Obj` (text) is the customer’s order number, it goes to the invoice. `Obsah`, `ObjObj`, `Parita`, `Sofer`, `SPZ`, `c.OP` and `0 alebo 2` are plain text. `1,05=sDPH` and `1,23=sDPH` are numbers entered by hand, no calculation uses them. `Prijata_eFaktura` (link to `received_invoices`) and `Odoslana_eFaktura` (link to `einvoices`) are optional and picked by hand.
- **`Zakazka` has five dates**, in the order `Datum_dodania`, `Datum_vystavenia`, `Datum_splatnosti`, `Datum_potvrdenia` and `Datum_zabalenia`. `Datum_vystavenia` is the issue date of the `faktúra`. `Datum_potvrdenia` reserves the goods. `Datum_zabalenia` records packing without changing the state. `Datum_dodania` records delivery. Any unissued pieces stay reserved until a matching `Vydaj` moves the stock or the order is cancelled. `Datum_splatnosti` supplies payment terms independently of the accounting period. `Spolu bez DPH`, `Spolu DPH` and `Spolu s DPH` are EUR amounts rounded to cents. They sum the bases, taxes and gross amounts in every state. Only the gross feeds the register. `Stav` holds one of `e`, `p`, `v`, `k`, `s`, `fs` and `fv`. After `fs` or `fv` it cannot change any more.
- **For delivery `Zakazka` has** the optional `Dodacia_adresa` (`link(Dodacia_adresa)`) with five copied values `Dodanie Nazov` ← `Nazov`, `Dodanie Ulica` ← `Ulica`, `Dodanie Mesto` ← `Mesto`, `Dodanie PSC` ← `PSC` and `Dodanie Stat` ← `Stat`. They cannot be typed. The invoice and the `dodací list` take the address from these copies, so an old order keeps its place.
- **`Tovar`** belongs to an order through the required `C.Zakazky` (`link(Zakazka)`). `Datum_dodania` reads the order live, so it cannot be typed on the line. `C.Karty` is a required `link(Skladova_karta)`. `C.Tovaru`, `Tovar` and `Dodavatel` read live from that card. `Stav` and `Odberatel` read live from the order. The card supplies copied `JNC` from `Nakupna_cena`, `Sarza` and `Expiracia` from the same named fields, `Cislo_karty` from `C.Karty` and `Ks v Kart` from `Balenie`, plus overridable copies `JPC` from `PC` and `DPH %` from the selling rate. `PocetMJ` is numeric. `Expiracia_text` is the expiry as text, because the invoice stores it as text. It is not on the form, and neither is `Cislo_karty`. `NC` is the cost of the line and `PC` its price before DPH, both rounded to cents. When picking a card you see its date and the physical `Pocet_MJ`, so check `Volne` before promising stock.
- **`Fakturacia`** gets one row per order through the unique `Zakazka` link. `Datum` starts at today. `Stav` is calculated and shown on the order. The four dates `Datum_potvrdenia`, `Datum_dodania`, `Datum_vystavenia`, `Datum_splatnosti` and the number `C.Faktury` follow the order. They are read only here, even when blank. A hidden, read-only `Dodavatel` follows the seller on `Zakazka` for the same check. `Datumy_zakazky` checks that the invoice has a seller, all three dates and a number with at least one character other than a space. Closing sets the final date and locks the entry.
- **`Preprava`** requires `Zakazka` (`link(Zakazka)`), which allows many shipments per order. Optional `Dopravca` (`link(adresar)`), `C.zasielky` (text and display value), `Datum_objednania` and `Datum_vyzdvihnutia` (dates) record courier, tracking, booking and collection. It has no price and no goods lines, and it changes nothing on the order. The count on the order can lag.
- **`DPH_zakazky`** requires `Zakazka` (`link(Zakazka)`) and `Sadzba` (numeric). There is one row for each rate on an order. `Zaklad`, `DPH` and `Spolu` (money) compute the base, tax and gross for each rate. The rows belong to the order. After closing you cannot add, edit or remove them.
- **`DPH_polozka`** assigns one goods line, the required unique `Polozka` (`link(Tovar)`), to one required `DPH` (`link(DPH_zakazky)`). Live `PC` reads `Polozka.PC`. This lets a rate sum exactly its own lines without a column for each possible percentage.

#### B3. Bills and settlement

- **`Prijata_faktura`** requires `C.Faktury` (text), the number of the bill. `Dodavatel` (`link(adresar)`) is the firm we owe. `Datum_vystavenia`, `Datum_dodania` and `Datum_splatnosti` (dates) separate issue, supply and payment. `Spolu s DPH` (money) sums tax rows. `Na uhradu` (money) defaults to gross but accepts the actual payable amount, which can differ. `eFaktura` (unique `link(received_invoices)`) points to the electronic original and stays empty for paper. Deleting the bill frees its `eFaktúra`.
- **`DPH_prijata`** requires `Prijata_faktura` (`link(Prijata_faktura)`). `Sadzba` (numeric) is optional. `Zaklad`, `DPH` and `Spolu` are money. The DPH calculation is a suggestion. The supplier’s amount wins and the total adds that actual amount. `Riadok_DPH` (`link(received_vat)`) points to the original row on the electronic bill.
- **`Evidencia_faktur`** is shared by all years. The seven columns are `Faktura` (text for the number), `Firma` (`link(adresar)` for the counterparty), `Smer` (text for the direction), `Datum_splatnosti` (date for maturity), `Spolu` (money due before local payments), `Uhradene` (money paid) and `Zostava` (money remaining). Only this table holds the paid and remaining totals.
- **`Uhrada`** is shared by all years. All three fields are required. `Datum` (date) records when money moved. `Faktura` (`link(Evidencia_faktur)`) points to the exact balance. `Suma` (money) is positive for payment in either direction and negative for a refund. It holds no account, bank reference or cash mark, and the program does not notice a payment entered twice.

#### B4. Books and contacts

- **`Uc_Osnova`** requires the account number `C.Uctu`. `Nazov` is text, `Strana` is `D`, `MD` or `MD/D` and `APNV` is the class of the account in the statements.
- **`Uctovnictvo`** has the account `C.Uctu`, the sides `D` and `MD`, the number `C.Dokladu` and the required `Datum_dodania`, which selects the period. The optional `Datum_splatnosti` lets a 20 December delivery due on 3 January stay in December. `Datum_vystavenia` is optional and typed by hand like the others. `C.Faktury`, `Obsah`, `Stredisko`, `Identifikator` and `Poznamka` are text. `Firma` links to `adresar`. Nothing fills the books by itself. Enter every sale, receipt, issue and payment here separately.
- **`adresar`** requires `Firma` (`link(company_directory)`). `KZ`, `vztah`, `Banka`, `Ucet`, `SkladM`, `Kontakt`, `tel.`, `SkladU` and `Fax.` are text. From the chosen `Firma` it shows `Ulica` ← `street`, `PSC` ← `postal_code`, `Mesto` ← `city`, `Stat` ← `country_code`, `ICO` ← `registration_number`, `Nazov` ← `name`, `DIC` ← `tax_id`, `IC DPH` ← `vat_id` and `Pravna forma` ← `legal_form`. `Firma source` may be empty, `sk`, `international` or `manual`.
- **`Dodacia_adresa`** is shared by all years and requires `Firma` (`link(adresar)`). `Nazov`, `Ulica`, `Mesto`, `PSC`, `Stat`, `Kontakt` and `tel.` are text. Lists show firm, name and town. One customer can have many.
- **`Otvaracie_hodiny`** is shared by all years and requires `Firma` (`link(adresar)`). The rest is `Nazov` (text, what the hours belong to), optional `Dodacia_adresa` (`link(Dodacia_adresa)`), `Dni` (free text such as `pondelok až piatok`), `Od` and `Do` (time). For reading only, nothing depends on it.

### C. Exact calculations

These are the formulas in the file. A result marked overridable can be corrected by hand.

| Result | Formula |
|---|---|
| `Prijem.Spolu` | `(money-mul (steel_get_column "Cena") (steel_get_column "Pocet_MJ"))` |
| `Vydaj.Spolu` | `(money-mul (steel_get_column "Cena") (steel_get_column "Pocet_MJ"))` |
| `Skladova_karta.Hodnota` | `(money-mul (steel_get_column "Nakupna_cena") (steel_get_column "Pocet_MJ"))` |
| `Zakazka.Spolu bez DPH` | `(steel_related_aggregate "sum" "DPH_zakazky" "Zaklad" "DPH_zakazky")` |
| `Zakazka.Spolu DPH` | `(steel_related_aggregate "sum" "DPH_zakazky" "DPH" "DPH_zakazky")` |
| `Zakazka.Spolu s DPH` | `(steel_related_aggregate "sum" "DPH_zakazky" "Spolu" "DPH_zakazky")` |
| `Zakazka.VS` | `(if (has-var? "Datum_dodania") (string-append (substring (steel_get_column "Datum_dodania") 0 4) (steel_get_column "C.Zakazky")) "")` |
| `Tovar.Expiracia_text` | `(if (has-var? "Expiracia") (steel_get_column "Expiracia") "")` |
| `Tovar.NC` | `(money-mul (steel_get_column "JNC") (steel_get_column "PocetMJ"))` |
| `Tovar.PC` | `(money-mul (steel_get_column "JPC") (steel_get_column "PocetMJ"))` |
| `Fakturacia.Stav` (overridable) | `(if (has-var? "Datum_dodania") (if (and (has-var? "Datum_vystavenia") (has-var? "Datum_splatnosti")) "k" "v") (if (has-var? "Datum_potvrdenia") "p" "e"))` |
| `Fakturacia.Datumy_zakazky` | `(if (member (steel_get_column "Stav") (list "k" "fs" "fv")) (if (has-var? "Datum_dodania") (if (has-var? "Datum_vystavenia") (if (has-var? "Datum_splatnosti") (if (has-var? "C.Faktury") (if (string=? (trim (steel_get_column "C.Faktury")) "") "Chýba C.Faktury" (if (has-var? "Dodavatel") "ano" "Chýba Dodavatel")) "Chýba C.Faktury") "Chýba Datum_splatnosti") "Chýba Datum_vystavenia") "Chýba Datum_dodania") "ano")` |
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

Six connections follow changes when you save. The seventh, `Príjem tovaru`, writes nothing until you click.

**Stav podľa dátumov** keeps the order’s dates, invoice number and seller together on the same `Fakturacia` row. Clearing any of these inputs also clears it there. The program calculates `Stav` after saving the inputs. A manual exception remains until you choose **Obnoviť automatický výpočet**.

Correct an automatically filled value on its source. If a rule stops applying, the program normally removes the rows it created and releases the goods it reserved. It refuses the whole save if a payment or a lock prevents that removal.

#### D1. Two connections from `Tovar`

1. **`DPH zo Zákazky`** works on every goods line in every state. It finds the row in `DPH_zakazky` with the same order and rate, or makes one, and joins the line to it in `DPH_polozka`. Changes to price or quantity flow through. A changed rate moves the line to the row of the new rate. When the last line leaves a row that the program made, the row disappears. Each line needs a rate. Cancelling keeps the lines and their tax rows.
2. **`Rezervácia tovaru`** follows the goods lines at `p`, `v`, `k`, `fs` and `fv`. It matches `Tovar.C.Zakazky` and `Tovar.C.Karty` to `Vydaj.Zakazka` and `Vydaj.Karta` by record ID. Lines on the same order and card share the issued quantity in ascending line ID order. For lines of two and three pieces, an issue of four leaves zero on the first and one on the second. Correcting or deleting an issue recalculates the remaining quantities in the same save.

Blank, zero and negative `Tovar.PocetMJ` quantities reserve zero pieces. They do not consume any part of an issue or offset positive lines. A linked `Vydaj.Pocet_MJ` must be positive.

**No connection writes `Vydaj`.** No state of the order moves the physical stock.

#### D2. Exact card balances by letter

For one card let **R** be receipt quantity, **I** all quantities in `Vydaj`, **H** current holds. Then `Pocet_MJ` = R − I, `Rezervovane` = H and `Volne` = R − I − H. Corrections reverse the previous contributions. None of the three may become negative. The table gives absolute results for R = 10 and one order of two, before `Vydaj` is written. Each row is a separate example. A linked issue of two reduces both `Pocet_MJ` and `Rezervovane` by two. The smaller hold offsets the issue’s deduction from `Volne`.

| `Zakazka.Stav` | `Pocet_MJ` | `Rezervovane` | `Volne` | Stock row made by the program | Invoice in the `eFaktúra` tables | `Spolu` in `Evidencia_faktur` |
|---|---:|---:|---:|---|---|---|
| `e` | 10 | 0 | 10 | None | None | No row |
| `p` | 10 | 2 | 8 | Hold | None | No row |
| `v` | 10 | 2 | 8 | Hold | None | No row |
| `k` | 10 | 2 | 8 | Hold | Open | 369.00 |
| `s` | 10 | 0 | 10 | None | None | Row without an amount |
| `fs` | 10 | 2 | 8 | Hold | Sent and locked | 369.00 |
| `fv` | 10 | 2 | 8 | Hold | Issued as PDF and locked | 369.00 |

Returning to `e` or cancelling at `s` releases only the remaining hold. A saved `Vydaj` stays in stock history. Returning to an active state reserves the outstanding quantity again if enough pieces are free. `fs` and `fv` are final. You can still issue the remaining goods against the same order and card. See G for steps back that a payment blocks.

**Names in the state list.** `Zakazka`, `Tovar` and `Fakturacia` show the words in the first table. The program stores the letters. Only the program can set **Odoslaná eFaktúra** and **Vystavená papierová faktúra**. A person who can read only the order still sees the words. On `Tovar` a person who cannot read the order sees the letter.

You may skip confirmation. Going straight to delivery or invoicing reserves any outstanding pieces. At `k` the three invoice dates, `C.Faktury` and `Dodavatel` are required. Clearing a date in automatic mode can step the order back before closing. If another row already refers to the balance, see G. An order saved at `e` does not guarantee available stock.

### E. Outgoing invoices and closing

**`Faktúra zo Zákazky`** works at `k`, for every customer. It keeps one invoice per order with all its lines in the shared `eFaktúra` tables. Stepping back to `v` or cancelling removes the invoice. Returning to `k` makes a fresh one, so enter again what you typed on it by hand.

#### E1. The invoice

**Choose the seller on the order.** In `Zakazka.Dodavatel`, select your firm from `einvoice_adresar`. The list includes customers too. You can save the seller, invoice number and dates together. Leave `Stav` on automatic. The program fills in `Fakturacia` for you.

If the seller field is still on the `Fakturacia` form, your year uses the older setup. Updating the blueprint files leaves existing profiles unchanged. The new setup needs the order columns and both connections, `Stav podľa dátumov` and `Faktúra zo Zákazky`.

**To change the seller on a draft**, select another firm on `Zakazka` and save. Set `Currency code` to EUR on each seller’s address first. A blank or different currency can prevent the change. Check the seller, VAT number, electronic address, payee and every bank account before issuing or sending. Manual corrections and extra accounts can still belong to the previous seller. Once the invoice is issued or sent, the seller is locked.

If you need to recreate an unpaid, unissued draft, save any details you entered by hand first. Clear the due date on the order and save. This removes the draft and the debt. Change `Zakazka.Dodavatel`, restore the due date and check the new invoice.

| Target | Value or selection |
|---|---|
| Buyer | The row in `einvoice_adresar` with the same firm as `Odberatel`. If there is none, the program adds it. A row it added goes away with the last order that uses it, also with a contact or e-mail you typed there. A row you entered yourself stays. |
| Seller | The exact `einvoice_adresar` row you select in `Zakazka.Dodavatel`. The connection uses the link directly and creates no seller row. |
| `einvoices.Number` | `C.Faktury` on the order. Fill it in by the time you save the last date. |
| `einvoices.Type code` | Fixed text `380`. |
| `einvoices.Issue date` | `Zakazka.Datum_vystavenia`. Always filled, because `k` requires it. Check again on the day you send or issue. |
| `einvoices.Delivery date`, `einvoices.Tax point date` | `Zakazka.Datum_dodania`. |
| `einvoices.Order reference` | Optional `Zakazka.Obj`. When it is empty, you can type the reference on the invoice. |
| `einvoices.Due date` | `Zakazka.Datum_splatnosti`. |
| `einvoices.Delivery note` | Optional `Zakazka.C.DL`. Corrections follow. Empty is allowed. |
| `einvoices.Delivery name`, `Delivery street`, `Delivery city`, `Delivery postal code`, `Delivery country` | Optional `Zakazka.Dodanie Nazov`, `Dodanie Ulica`, `Dodanie Mesto`, `Dodanie PSC`, `Dodanie Stat`. Empty ones write no delivery address and block nothing. |
| `einvoices.Seller`, `einvoices.Buyer` | The two rows above. |
| `einvoices.Currency code` | Fixed text `EUR`. |
| `einvoice_accounts.IBAN` | The connected account reads `Zakazka.Ucet_dodavatela` and is read-only, even when blank. Set `Ucet` on the seller’s `einvoice_adresar` row before choosing the seller. Choosing a seller without an account clears the IBAN. Check any extra accounts separately. |
| `einvoice_accounts.Payment ID` | `Zakazka.VS`, the `variabilný symbol`. |
| `Fakturacia` of this order | Once iPoštár accepts the invoice, `Stav` becomes `fs`. When it is issued only as PDF, `Stav` becomes `fv`. `Datum` is the day it happened. The order is locked too. |

#### E2. Lines and tax rows

Each goods line of the order makes one line of the invoice. Lines with the same rate share one tax row. The base and tax of that row come from `DPH_zakazky` with the same rate.

| Target | Value |
|---|---|
| `einvoice_vat.VAT rate` | `Tovar.DPH %`. |
| `einvoice_vat.VAT category` | `E` at zero, otherwise `S`. |
| `einvoice_vat.Exemption reason` | You enter it on the invoice, only for zero. |
| `einvoice_vat.Taxable amount` | `DPH_zakazky.Zaklad` of the same rate. |
| `einvoice_vat.Tax amount` | `DPH_zakazky.DPH` of the same rate. |
| `einvoice_lines.Line ID` | Suggests the next number on this invoice. |
| `einvoice_lines.Item` | `Tovar.Tovar`. |
| `einvoice_lines.Seller item ID` | `Tovar.Cislo_karty`, printed as `KOD`. |
| `einvoice_lines.Quantity` | `Tovar.PocetMJ`. |
| `einvoice_lines.Unit` | Starts as `H87` for pieces. Check other units. |
| `einvoice_lines.Unit price` | `Tovar.JPC` before DPH. |
| `einvoice_lines.VAT row` | The tax row of this rate. |
| `einvoice_line_properties` | Three rows for each line, `Šarža` from `Tovar.Sarza`, `Expirácia` from `Tovar.Expiracia` and `Ks v kartóne` from `Tovar.Ks v Kart`. Without a value the row stays blank and is left out of the `eFaktúra`. |

The totals of the invoice are calculated on the invoice itself, including `Tax exclusive total`, `Tax total` and `Payable amount`. Compare them with the order. Never copy them back into the order.

**Not filled in.** `Buyer reference`, `Prepaid amount`, `Rounding amount`, carrier, sales discount, freight charge and foreign currency are all absent. `ObjObj` is not copied, because nobody knows what it means (#98). The driver, SPZ and OP number stay on the order. The suggestion looks only at the country and the numbers of the customer. It cannot see where the goods were supplied, a Slovak establishment of a foreign firm or an exemption. Check the actual sale against [the 1 January 2027 text of § 85o(1) to (3)](https://static.slov-lex.sk/pdf/SK/ZZ/2004/222/ZZ_2004_222_20270101.pdf). The tax office confirms it in its [questions and answers of 20 November 2026](https://www.financnasprava.sk/_img/pfsedit/Dokumenty_PFS/Zverejnovanie_dok/Aktualne/DPH/2026/2026.11.20_009_DPH_2026_IM_FAQ_eFakt.pdf): example 4 on page 7 for private people, example 16 on page 10 for customers abroad, example 62 on page 25 for the second phase expected on 1 July 2030. Revisit the scope before that date. A zero rate alone cannot tell an exemption, an export and `prenesenie daňovej povinnosti` apart. The last one is not covered yet (#94).

#### E3. From the open invoice to a closed order

- Change the order, the goods or the dates and save. The invoice follows. Values that come from the order cannot be edited on the invoice. **Skontrolovať** checks it as it is now. Sending or issuing is a separate step by hand. After a change check again. Clear up an uncertain result before sending again.
- A refused invoice leaves the order at `k`. Correct it and check again. While an invoice is on its way or its result is uncertain, only PDF is not possible. The order also closes when iPoštár accepted the invoice but could not hand it over. A closed order therefore does not prove delivery to the buyer. Check the delivery record. A test sending does not close the order and makes no PDF.
- On acceptance the program closes and archives the invoice, writes `fs` with that day into `Fakturacia` and locks it. If writing `fs` fails, the invoice still counts as accepted and the program tries again. If only the PDF fails, find the invoice under **Doručenia** and click **Vystaviť PDF**. Click **Skontrolovať** there, look at the page and click **Vystaviť PDF**.
- Before only PDF the program checks what the law asks of an invoice: number, date of issue, name and address of both sides, your IČ DPH when DPH is charged, at least one line with a name, quantity and price, the tax rows and a reason for a zero rate. Then the PDF, the lock on the invoice and `fv` are saved together. If one of them fails, nothing is issued.
- An invoice issued only as PDF cannot be sent any more, and a sent one cannot be issued only as PDF.
- Keep corrections, `dobropis` and payments separate. A replacement sale after closing needs a new order. Decide yourself whether returned goods go back to stock. A `dobropis` (381) and a corrected invoice (384) are written separately from the order (#85).

Check the actual delivery status before retrying a submission.

### E4. The printed forms

`faktura.txt` and `faktura_eu.txt` read only the `eFaktúra` tables. They never read the order. `dodaci_list.txt` reads only the order, its customer and its goods. No table is added and nothing is picked by hand. The blueprint contains none of the three, so import them for each year as described above. A copied or exported year keeps its attached forms.

- **Invoice, your firm.** Name, address, IČO, IČ DPH, the entry in the register, telephone and contact are the ones saved on the invoice. DIČ and `Banka` are read from your row in `einvoice_adresar`. The contact is printed as `Vyhotovil`. IBAN and `VS` come from the account of the invoice. Leave only one account on it, otherwise both are printed behind each other.
- **Invoice, customer.** Both blocks show the customer saved on the invoice. The country is printed only by `faktura_eu.txt`.
- **Invoice, goods.** Each product has its own line with the rate. The next line shows `KOD`, unit price, quantity, batch, expiry and pieces per carton. The last three come from the line properties in the order they were made. If you write an invoice by hand, enter them in this order too. `faktura.txt` prints `Exemption reason` behind a zero rate.
- **Invoice, totals.** The page prints each tax row, then the net and DPH totals. `K uhrade` is `Payable amount`, even after a payment.
- **Invoice, last sentence.** It says that the `eFaktúra` counts if the invoice was sent as one, and that the page is then a readable copy. It is true for both ways, so one text serves both.
- **`Dodací list`.** `Objednavka` joins `ObjObj` and `Obj` with a slash. `Sofer` fills both driver and recipient, change `Prevzal` by hand on the paper if somebody else takes the goods. The country of the customer and of the delivery address are printed, which helps to prove a delivery to another EU country.
- Labels use ASCII. Values keep any accents. Expect dates like `2027-01-22`, amounts like `150.00` and countries like `CZ`. Empty values leave spaces. Widths are minimums. A line has 77 characters. Allow 69 characters for a product and 32 for the right address block. A4 portrait uses 10 pt. A blank source line starts a new output line.
- The PDF uses the page set in **4. PDF (voliteľné)**. Without that step the margins are 25 mm at the top and left, 20 mm at the bottom and 15 mm on the right.

**Rules for editing the text.** A name with a dot needs quotes, for example `Zakazka."C.DL"`. `:12` after a name is the smallest width. `{{ #items }}` to `{{ /items }}` repeats for each line, `{{ #properties }}` inside it for each property of that line, `{{ #rates }}` for each tax row and `{{ #accounts }}` for each account. The text has no conditions and no calculations. To use a changed file, select the form in **Dokumenty → Šablóny**, then choose **Upraviť → Importovať textový súbor → Aktualizovať šablónu**. It stays attached and keeps its page. A list can move to another table only after **Odpojiť šablónu**. A column that a form uses can be renamed, but it cannot be removed before **Odpojiť šablónu**. In a changed text use the new name.

### F. Incoming bills

**`Príjem tovaru`** reads shared `received_invoices` where `Type code` = `380`. Receiving the invoice and taking its values into a year are two steps. Nothing is written into a year until you click. Later changes do not flow in by themselves and nothing is written into the books. There are two ways.

| Where | What it does |
|---|---|
| **Vytvoriť všetko, čo chýba** on the page of the invoice | Switched off for now. When it is on, it writes what is certain and asks nothing. The rest waits, see [Tick off a received invoice](#tick-off-a-received-invoice). Records that are there already are only linked, never changed. |
| **Prepojené tabuľky → Kontrola** | Shows every value and every question of one invoice. **Povoliť** writes all of it together, or nothing while an answer is missing. Use it to enter the pieces in a box, to pick another product or to compare the supplier. What you leave out here counts as **Netreba**. |

Use `Delivery date` if present, otherwise `Tax point date`, then `Issue date`. This date tells the year and is the date used below. A January arrival with December delivery belongs in December. For a closed year the program names the next open one. If the date does not fit the chosen year, the program creates nothing by itself, but you can still enter the invoice here. It never takes an invoice that another year already has. The same invoice can arrive twice, then both wait for you. A second `Prijata_faktura` with the same `eFaktura` is refused, also when entered by hand. None of these makes a manually entered bill number unique.

#### F1. The supplier

Any one of these values finds the supplier in `adresar` and the company in the company directory. An empty value is ignored. If two values point to different firms, or one fits and another one is different, you choose.

| Incoming value | Condition | `adresar` match | Directory lookup |
|---|---|---|---|
| `Seller electronic address` | `Seller electronic address scheme` = `0245` | `DIC` | `tax_id` |
| `Seller registration id` | `Seller country` = `SK` | `ICO` | `registration_number` |
| `received_seller_tax_ids.Tax ID` | `Tax scheme` = `VAT` | `IC DPH` | `vat_id` |

The conditions keep foreign numbers from matching Slovak ones. If the bill is already in `Prijata_faktura`, its `Dodavatel` is the supplier and the numbers are not compared.

If no number finds the company, the program looks at the name. Capital letters, accents, spaces and the legal form make no difference. A name alone never links anything.

| What the company directory or `adresar` has | What happens |
|---|---|
| Nobody of that name | The program creates the company. If the bill has none of the three numbers, the page says so before you click. |
| Somebody of that name with another number of the same kind | It is another company. The program creates the new one. |
| Somebody of that name, and no number tells whether it is the same one | You decide. Create the bill with **Vytvoriť** and pick the supplier. |

A new company gets its name, country, address, `registration_number`, `vat_id` and `tax_id` from the bill. The new row in `adresar` points to it in `Firma` and takes `Ucet` from the bill, `tel.` from `Seller telephone` and `Kontakt` from `Seller contact`. If the bill has several different accounts, enter `Ucet` yourself. It also stays empty when iPoštár warns about the account and no person has confirmed it yet.

If the company you know has no number in the directory, every bill of it waits again. Add the number there and the next bill with this number finds it. This works only for a company entered by hand. A company from the register is never changed.

**Kontrola** does not look at the name, so look yourself before you create a supplier there. An empty field of a supplier entered by hand is filled from the bill. A difference is offered unticked, and a tick accepts that one replacement. A different phone number alone never makes a second firm.

#### F2. The bill and its tax rows

The bill and its tax rows are kept even if every goods line is skipped. The program creates the bill first. If you mark the whole invoice with **Netreba** or link it only to another table such as `Zakazka`, create the DPH rows and the goods by hand.

| Year field | Source |
|---|---|
| `Prijata_faktura.eFaktura` | Points to the received invoice. |
| `Prijata_faktura.C.Faktury` | `Number` |
| `Prijata_faktura.Dodavatel` | The supplier from F1 |
| `Prijata_faktura.Datum_vystavenia` | `Issue date` |
| `Prijata_faktura.Datum_dodania` | The date described above |
| `Prijata_faktura.Datum_splatnosti` | `Due date` |
| `Prijata_faktura.Na uhradu` | `Payable amount`, overriding the default gross when supplied |
| `DPH_prijata.Riadok_DPH` | Points to the row of the received invoice |
| `DPH_prijata.Prijata_faktura` | This bill |
| `DPH_prijata.Sadzba` | `received_vat.VAT rate` |
| `DPH_prijata.Zaklad` | `received_vat.Taxable amount` |
| `DPH_prijata.DPH` | `received_vat.Tax amount`, preserving the supplied amount |

Each tax row of the bill makes its own row, also when two have the same rate. The total of the bill is calculated here. The tax category of a line decides the DPH rate of a new card, `DPH_prijata` has no column for it.

#### F3. Goods, only if you want them in stock

For each line of the received invoice, link an earlier `Prijem`, create a receipt, or mark the line with **Netreba**. Look whether you already entered the goods before you create stock. Marking a courier charge skips stock only and can be taken back. For an existing receipt the program finds its card and product. A new card sells with the DPH rate of the line, so change `DPH %` on the card if you sell with another one. The rate is taken over only from a Slovak supplier. Goods from abroad wait for your rate, because another country has other rates.

| Target | Source or question |
|---|---|
| `Sk_Osnova.C.Tovaru` | The next number |
| `Sk_Osnova.Tovar` | `received_lines.Item` |
| `Skladova_karta.C.Tovaru` | The product above |
| `Skladova_karta.Dodavatel` | The supplier from F1 |
| `Skladova_karta.DPH %` | Required, the rate for resale. For `Seller country` = `SK` and `VAT category` = `S` it is `received_lines.VAT rate`. Otherwise the line waits for your rate. |
| `Skladova_karta.C.Karty` | The next number |
| `Skladova_karta.Datum` | The date described above |
| `Prijem.Riadok_faktury` | Points to the line of the received invoice |
| `Prijem.Karta` | The card above |
| `Prijem.Pocet_MJ` | `Quantity` times the pieces in one unit. A line counted in pieces needs no answer. |
| `Prijem.Cena` | `Line amount` after discounts, divided by the same number of pieces |
| `Prijem.Datum` | The date described above |

A discount on the whole bill is split between the lines with the same tax category and rate by their value. For lines of 60.00 and 40.00, a 10.00 discount leaves 54.00 and 36.00. Two boxes of three on the first line mean six pieces at 9.00. The price of one piece is not rounded, only `Prijem.Spolu` is. Extra charges are not split and a discount already on a line is not taken off twice.

`Prevod_tovaru` remembers the supplier, the supplier’s code (`Seller item ID`, otherwise `Item`) and the unit. Next time the program takes the product and the pieces from there without asking.

**Pieces in one unit.** Say it once and the program knows it for every later bill of this supplier. In **Kontrola** answer **Kusov v balení**. The field is empty, and only a number you type is remembered. Or fill in `Kusov_v_baleni` in `Prevod_tovaru`. A new row there needs `Dodavatel`, the supplier’s code in `Kod_dodavatela`, the unit as it stands in `received_lines.Unit`, for example `XBX` for a box, and the product in `Tovar`. For metres that you also count in metres enter 1. A receipt you create by hand is not remembered. Check the rows that are already in `Prevod_tovaru`, because an older version could save a 1 there that nobody typed.

**New goods.** Goods that nobody has used for this supplier yet become a new product in `Sk_Osnova`. The page says so before you click. If you have the product under another name, create that line by hand with your product, or pick it in **Kontrola**, which also remembers it. If the name is exactly the same, the line waits by itself.

Enter the sale price `PC`, `Sarza`, `Expiracia`, `Balenie` and `V/P_cislo` by hand. The program does not convert currencies, so enter a bill in another currency by hand in EUR. It does not compare the bill with your order or enter the payment. A supplier `dobropis` (381) stays in the shared inbox and is not taken over here. Enter and link it by hand.

### G. Debts and payments

| `Evidencia_faktur` | `Evidencia vystavených faktúr` | `Evidencia prijatých faktúr` |
|---|---|---|
| Comes from | `Zakazka` where `Stav` is `k`, `fs`, `fv` or `s` | Every `Prijata_faktura`, electronic or paper |
| `Faktura` | `C.Faktury` | `C.Faktury` |
| `Firma` | `Odberatel` | `Dodavatel` |
| `Smer` | Fixed `dlžia nám` | Fixed `dlžíme my` |
| `Datum_splatnosti` | `Datum_splatnosti` | `Datum_splatnosti` |
| `Spolu` | `Spolu s DPH` only at `k`, `fs`, `fv` | `Na uhradu` |

Each invoice makes one row. A price correction can change the total without dropping partial payments. A payment belongs to the row, not to the number, so check the firm too. Every added, changed or deleted `Uhrada` changes the sums. A paid row stays visible. A negative balance can be an overpayment or refund owed. A zero balance does not replace a check against the bank statement.

- At `fs` and `fv` later payments still count without changing the closed invoice.
- At `s` the row stays and its `Spolu` is cleared, so `Zostava` shows minus the sum of payments. Even an order cancelled before invoicing gets a row with an empty `Spolu`. Going back to `k` restores the amount.
- Moving back to `v`, `p` or `e` removes the row. A payment in `Uhrada` blocks that, even after a refund. The message names the invoice and the payment with the details you may read. A bill from a supplier with a payment cannot be deleted either.
- Before `k` there is no row, so an advance cannot be recorded against the order. A separate advance invoice (388) does not make one. A `dobropis` for 24.60 against 123.00 still leaves 123.00 recorded.
- A payment does not change the invoice. After an advance it still asks for the whole amount. Check amounts already paid by hand and keep advances with their own tax document apart from simple payments.

### H. New records and Duplicate

A new record starts with some values already filled in. A number goes up by one and keeps its width, for example `2027/009` → `2027/010`. You can change every one of them.

| Open a new record | What is filled in |
|---|---|
| Next `Skladova_karta` | `C.Karty` goes up by one. |
| `Prijem` opened from a card | `Datum` of the card. |
| Next `Zakazka` | `C.Zakazky` and `C.Faktury` both become the previous `C.Zakazky` plus one. These stay empty: `C.DL`, `Datum_dodania`, `Datum_vystavenia`, `Datum_potvrdenia`, `Datum_splatnosti`, `Datum_zabalenia`, `Prijata_eFaktura` and `Odoslana_eFaktura`. `VS` follows the new number once the delivery date is there. |

A new order counts from the record it was opened from, **Duplikovať** from the last order. The program does not reserve a number, so two people can get the same one.

**Duplikovať** copies the order and its `Tovar` lines, including manually agreed prices. Each DPH rate is there once and calculated from the copied lines. Changing the quantity or removing a line on the copy affects only the copy. Payments, stock movements, the `Fakturacia` row, shipments and the invoice are left behind. The copy starts at `e`. With order 1508 open, last order 1720 and last invoice 9000, **both numbers become 1721**. If the last record has no usable number, type the number yourself.

**Obnoviť z verzie** with **Obnoviť aj položky** asks only about the `Tovar` lines that were added or deleted since. The DPH rates follow the lines you choose, each rate once. A rate that you typed into `DPH_zakazky` yourself is asked about too.

**Deleting an order** also lists only what you can delete first, such as its `Tovar` lines. A DPH rate disappears with the last line that uses it.

A copied line shows the date of the new order because `Tovar.Datum_dodania` follows the order.

### I. Examples and limits

The first three rows come from a full run of this file in a new database on 28 December 2026. No `eFaktúra` was really sent, the acceptance was written into the test database. The other rows come from trials with earlier versions.

| Area | What was tried and its limits |
|---|---|
| The whole workflow | A Slovak company, a private person and a Czech company each bought two chairs. Stock went 10, 10 with 2 reserved, then 8. Before the number and all three dates there was no invoice and no debt. After them there was one invoice and 369.00 EUR owed. Payments of 200.00 and 169.00 brought it to 0.00. Dates, goods, a second rate, the customer and the number were changed on the order, and the invoice and debt followed each time. |
| The printed forms | An order for 432.00 EUR with two rates, 300.00 + 69.00 and 60.00 + 3.00, and a Czech order for 300.00 EUR at 0 %. Every line of `faktura.txt`, `faktura_eu.txt` and `dodaci_list.txt` that the program printed was compared with a page written by hand. |
| Only PDF | The invoices of the Slovak company, the private person and the Czech company were each issued only as PDF, without a connected postman. Each order ended as **Vystavená papierová faktúra** and kept its debt. It was refused after the order had changed in the meantime, for an invoice that was already sent, without a customer and at 0 % without a reason. |
| Warehouse and invoices | Changed reservations, another card, skipping directly to `v` and a refused `k` without delivery. An order with two rates gave 125.00 + 28.75 and 29.70 + 1.49, together 184.94 on the order and on the `eFaktúra`. |
| Tax changes | Edits agreed to the cent. In early trials the program stopped when a rate changed to zero on a paid order and when a second rate was added at `k`. A later version of the program corrected how goods are saved. Check both once in your trial year. |
| Incoming bills | Supplier DPH amounts of 34.84 and 2.00 stayed after saving again, despite suggestions of 34.85 and 2.01. Two goods lines went into stock. A new Slovak and a new Austrian supplier came into the directory and `adresar` from their bills. The page that ticks off an invoice was tried on 29 December on a copy with 78 received invoices. Amounts, dates, DPH, debts and suppliers were right. |
| Delivery address | The `eFaktúra` kept the buyer in Nitra and delivered to Stavba 5, 01001 Žilina, SK. After the address was rewritten, orders at `e`, `k` and `fs` kept the old street. Refreshing changed `e` and `k` with the invoice and was refused on a closed order. Duplicate copies the address. A used address cannot be deleted, an unused one can. |
| Payments | With `s` and 500.00 paid, `Spolu` was empty, −500.00 remained and the refund brought it to 0.00. A payment entered twice counts twice. No balance proves that the invoice was sent. |
| Books and bank | Two invoices made no entry in the books. Accounts, periods and entry templates have to be set up separately. How invoices enter the books remains open. Bank statements cannot be matched with `Uhrada` yet. |
| Dates on the order | A whole order went `p`, `v`, `k` and its invoice had the right three dates and 369.00. Moving the delivery date by a day at `k` changed the line and the invoice, and left the stock alone. |
| Year change | Copying the year carries definitions and default rules. Reopen remaining stock by hand with its sales rate, batch and expiry. Balances stay in the shared register. A December bill of 369.00 EUR with 120.00 EUR paid leaves 249.00 EUR for January. Paying it there gives 0.00 EUR in both years. Closing a period blocks receipts and issues in that period. Payments can still be recorded. |
| Missing dates | An unpaid order with all three dates and a number reaches `k`. Clearing the due date returns it to `v` and removes the invoice and the debt. A cancelled order stays cancelled when a date moves. |
| Shared `Sk_Osnova` | A product created while receiving in 2018 was there in 2017. Each year kept its own 10 pieces of it. The second bill of the same supplier recognised the product in the same year only, because `Prevod_tovaru` is still local. |
| Several years | Each year has its own orders, the invoices are searched together. Nothing stops the same order or bill number in two years, so check numbers across years. The `eFaktúra` refuses the same seller and number twice. |
| Large jobs | Do not count on deleting an imported year to start again, use a new database. Imported orders stay without state, stock, DPH, debt and invoice until every order and goods line is saved again. See **Orders from a CSV file** above. Unlocking an order does not refresh its invoice, saving it does. Removing a connection leaves the rows it made as ordinary rows. |

**Settled, and changed only when you ask for it.** No production tied to an order, no stock totals on `Sk_Osnova`, no second receipt on a card, no second purchase price on `Vydaj`, no monthly combined invoice, no `fs` by hand, no separate cancellation switch, no automatic sending and no automatic return to stock. DPH stays per rate with three totals on the order. The supplier’s amounts are never replaced with our own rounding. Only you approve an incoming bill. The program creates only what is certain, and what it finds it links without changing it.

**Left for later.** Old columns with an unclear meaning, transport prices and a zero rate on a domestic sale wait for real examples. The price charged to the customer for freight stays separate from the courier’s bill. Several shipments of one order are several rows in `Vydaj`.

Advances are wanted, but the amounts and timing are not decided. There are no reminders, overdue checks, stocktake, orders to suppliers or price lists yet. A visible discount on a sale and another currency are open too. Changing `JPC` lowers the net price without showing a discount.

### J. Before using a new year

In a disposable copy, run these checks for each blueprint before issuing anything.

- **Last reserved piece.** Receive one piece and reserve it for order A. An issue without an order must fail. Issue it for A. All three balances must reach zero. Delete the issue and check that the reservation returns.
- **Wrong order.** Add a free piece to the same card. An issue for order B with no hold must still fail. An issue without an order can take only the free piece.
- **Split delivery.** On a card with six pieces, reserve two and three on separate lines of one order. Issue four together. Check that one remains reserved and one free. Edit the issue to two, then delete it. The hold should return to three, then five. Change the delivery date and check that no issue appears.
- **Invoice with a partial delivery.** On a card with five pieces, order two and three on separate lines. Enter the invoice dates and check that five are reserved at `k`. Issue four. Close the order with **Vystaviť iba PDF**. At `fv`, one piece must still be reserved. Issue it for the same order and verify that all three balances reach zero.
- **Missing seller.** Save a `Zakazka` with a buyer, invoice number and delivery date. Leave `Dodavatel` empty. Adding the issue and due dates should be refused and the message should point to `Zakazka`.
- **One save.** Prepare your firm in `einvoice_adresar` with EUR and an IBAN. Leave it out of `adresar`. On the same order, choose it in `Dodavatel` and save the missing dates together. Check that the draft links the exact seller row and the correct buyer. Verify the seller’s name, town, country, VAT number, electronic address and IBAN. No edit in `Fakturacia` should be needed.
- **Existing seller.** On a second order select the same seller. Check that both drafts use the same seller row. If two rows have the same `Firma`, verify that the draft uses the row you selected and its IBAN.
- **Change the seller.** On the first completed order, change `Zakazka.Dodavatel` to another EUR firm and back. After each save, check the seller and IBAN on the same draft. Try a firm without an account and check that the IBAN clears. The buyer, invoice lines, debt and second draft should stay unchanged. Clearing `Dodavatel` while still at `k` should be refused.

1. Enter a sample order and check the number, company and dates. Confirm that the total in the order list matches the lines.
2. Check reservation, `Vydaj`, a date correction and cancellation against the stock card. Duplicate a mixed rate order and check each tax amount once.
3. Issue one trial invoice only as PDF. Compare it with the order, check your own firm, bank and IBAN on it and confirm that the order ends as **Vystavená papierová faktúra**. Check that you can no longer change `Zakazka.Dodavatel`. Print one `dodací list`. Do this in a copy of the database, because an issued invoice stays. Never send a trial invoice to a customer.
4. Record a partial payment and compare the number, company and balance in `Evidencia_faktur`. Check both years when paying a December invoice in January.
5. Keep the yearly file and the three texts together. The year in the variable symbol follows the delivery date, nothing has to be changed for a new year.

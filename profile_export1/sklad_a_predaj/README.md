# Warehouse sales with `sklad_a_predaj`

The two supplied files set up one accounting year. The profile tracks goods from receipt to sale and shows who owes whom. This guide covers decisions through 31 December 2026.

## The workflow

You write each sale once, on the order `Zakazka`. The program prepares an invoice in the `eFaktúra` tables. **You review and issue it, deliver it yourself and record that you sent it.**

| Step | What you do | What the program does |
|---|---|---|
| 1. Order | Create `Zakazka` with a customer, your firm in `Dodavatel` and its `Typ_dokladu`, `380` for an ordinary invoice. `Mena` starts as the currency of your firm. Add the goods in `Tovar`. `Kategoria_DPH` comes from the card, change it where the sale differs. | Counts DPH and the total and writes a draft invoice into the `eFaktúra` tables. `Stav` is **Nová zákazka**. Nobody owes anything yet. |
| 2. Delivery date | Enter `Datum_dodania` on the order. | Makes the button **Vydať tovar** available. `Stav` and stock stay unchanged. |
| 3. Dispatch | When goods leave, click **Vydať tovar** on the order. Print the `dodací list` if needed. | Writes one `Vydaj` for each goods line and deducts the stock. `Stav` is **Vydané zo skladu** and the customer owes the total. |
| 4. Complete the invoice | In `Zakazka`, check your firm in `Dodavatel`. Enter `C.Faktury`, `Datum_vystavenia` and `Datum_splatnosti`. You can do this any time before step 6. | Fills in the draft. `Stav` does not change. |
| 5. Review | Open **eFaktúra → Odchádzajúce faktúry**, choose the invoice and select **Šablóna PDF** if several are available. | Shows the available PDF and XML for preview or download. The invoice stays open. |
| 6. Issue | Check the issue date, click **Označiť ako vystavenú** and confirm the reviewed invoice. | Locks the invoice and the order and archives the available files. Nothing is sent. |
| 7. Payment | Add a row in `Uhrady` from the invoice and enter `Suma`. | Lowers what the customer owes. |

- **Until step 6 the invoice follows the order.** Change the goods, dates, number, seller or customer on `Zakazka` and save. **What the draft copies is locked on it, also while it is empty.** The form names the table it comes from, so change it there. A corrected address in `adresar` or `Dodacia_adresa` shows on every open draft at once. Review again after any change.
- **Dispatch before step 6.** Click **Vydať tovar** first. If you issue straight from **Nová zákazka**, the amount never reaches `Evidencia_vydanych_faktur`. The program does not stop you yet, see [#236](https://git.farmeris.sk/filipriec/Kompress/issues/236).
- **At step 6** confirm any missing files explicitly. You can issue with PDF and XML, either one, or just the invoice data. Local validation errors require a separate confirmation.
- **After step 6 nothing on the order, its goods or the invoice can change.** You can still enter payments. A mistake is corrected by another document.
- **After sending it yourself**, choose **Označiť ako odoslanú**. This records who marked the issued invoice as sent and when. A recorded payment or a manual mark cannot prove delivery.

## Set it up once

1. **Check the shared address book.** A new year shares its address book and document settings with earlier years in the same database. If `adresar` still has the column `Prijima eFakturu`, the blueprint will be refused. In that case, start with a new database and keep the old one for its records. Update the program first so you can select both files.
2. **Set up the shared company directory and the `sk-efaktura-peppol-bis3-sklad-a-predaj` preset.** Choose the Sklad a predaj variant so the order and invoice use the same `adresar`. For automatic reuse, `adresar`, `einvoices` and `received_invoices` must match the installed eFaktúra preset. A preset installed before 31 December 2026 still keeps the seller and buyer as copies, so it no longer matches. Neither does one without `Seller tax id`, nor one whose `adresar` still has `Fax.` or lacks `Nazov_uctu` and `BIC`. Start with a new database in that case.
3. **Set up your firm in `adresar`.** Use its existing row or add one. Select the company in `Firma`, set `Currency code` to EUR and enter your IBAN in `Ucet`. Every new order of this firm starts in that currency. For a Slovak firm, check its suggested DIČ as `Electronic address` with scheme `0245` and `Registration ID scheme` `0158` for its IČO. Fill in `Register entry`, `Kontakt`, `tel.` and `Email`. Enter the name of the account in `Nazov_uctu` and its `BIC` if the invoice should carry them. Both are optional and nothing fills them in. `Banka` is only for your own records. The XML has no place for the name of a bank, so no invoice prints it. Repeat for each firm that issues invoices.
4. **Import both files together** under the new year’s name. In **Nastavenia profilu → Prenos štruktúry → Vybrať JSON návrhu**, select `sklad_a_predaj2.kompress-profile.json`. Choose **Pridať JSON prepojení** and select `sklad_a_predaj2.kompress-connections.json`. Choose **Skontrolovať plán importu → Použiť skontrolovaný import**. Importing the blueprint alone skips all seven rules. Select both customers and sellers from `adresar`.
5. **Set the dates of the year.** Open **Účtovníctvo** and click **Nastaviť účtovné dátumy profilu**. Leave **12 mesiacov**, enter 1 January of the year under **Dátum začiatku** and click **Uložiť**. For the next year also choose the last one under **Predchádzajúci účtovný profil**. Without these dates the program cannot know that an invoice delivered in January 2027 does not belong to 2026, and enters it there.
6. **Attach the invoice text to the `eFaktúra` tables and `dodaci_list.txt` to `Zakazka`**, see [The printed forms](#the-printed-forms). Generating a PDF needs an attached invoice template. You can also attach it later for a copy from locked data.

**Optional invoice links.** The blueprint includes `Prijem.Riadok_faktury`. To use the extra links described below, add them in **Nastavenia tabuľky**. Link `Vydaj.Riadok_faktury` to `received_lines`, `Zakazka.Prijata_eFaktura` to `received_invoices`, `Zakazka.Odoslana_eFaktura` to `einvoices` and `Riadok_odoslanej_faktury` on both `Prijem` and `Vydaj` to `einvoice_lines`. Set both new order links to clear when duplicating the order. The outgoing invoice connection works without these optional columns.

**Existing years keep their saved tables and connections.** These changes apply to new years set up from this blueprint. Copying an older year also copies its rules. Before removing formulas from shared invoice tables, update `Faktúra zo Zákazky` in every year that still creates drafts. Use the mappings in E1 and E2 and check the amounts on open drafts.

## Using the year

### Two chairs from order to payment

There are ten chairs on a stock card. On `Zakazka`, enter the number and customer, pick your firm in `Dodavatel` and `Typ_dokladu` `380`. `Mena` shows EUR. Add one `Tovar` line for two chairs at 150.00 EUR each before DPH. `Kategoria_DPH` `S` comes from the card. At 23 % the order comes to **300.00 + 69.00 = 369.00 EUR**.

**Save the dates on `Zakazka`.** Dates never change `Stav`. You can enter several at once. Saving never sends and never issues an invoice.

**Click `Vydať tovar` when goods leave.** The order must be at `e` and have `Datum_dodania`. The program writes one `Vydaj` for each goods line, dated `Datum_dodania`, or refuses all of them when a card is short. For a split delivery write each `Vydaj` by hand with `Datum`, `Karta`, `Pocet_MJ` and its `Zakazka`. When they add up exactly to the order, the button deducts nothing more and only moves the order to `os`. Until they do, it is refused.

**Check the card before promising stock.** The order leaves all ten chairs on the card. Issue one chair and the balance falls to nine. Issue the second and it falls to eight. Several orders can ask for the same chairs. The program refuses an issue that would take the card below zero.

| What you see | What you save on the order | What happens by itself |
|---|---|---|
| Nová zákazka `e` | Save the order, with or without dates. | A draft in the `eFaktúra` tables follows the order, for every customer. Its register row has no amount, so nobody owes anything yet. Stock does not change. |
| Vydané zo skladu `os` | Enter `Datum_dodania` and click **Vydať tovar**. | Eight chairs remain on the card. The draft still follows the order. The customer owes 369.00 EUR. |
| Zrušiť zákazku `s` | Choose this by hand before closing. | An unpaid draft and its register entry disappear. A recorded payment blocks removal. Any `Vydaj` stays in place. Record any stock correction separately. |
| Odoslaná eFaktúra `fs` | Earlier invoices accepted by the provider retain this state. | The order, goods, tax rows, invoicing entry and the invoice are locked. Eight chairs remain. You can still enter payments. |
| Vystavená papierová faktúra `fv` | Fill in `Dodavatel`, `C.Faktury` and all three dates, then mark the invoice as issued. This existing state name covers manual issuance with any combination of files. | Everything is locked in the same way. Eight chairs remain. You can still enter payments. |

**Corrections.** An invoice number cannot be empty or just spaces. Clearing a date never moves the order back. `Datum_dodania` cannot be cleared at `os`. If a payment already refers to the invoice, the program refuses a change that would remove it. Check the invoice and payment named in the message.

**Exceptions.** On a saved order, use `Stav` in the form or list. You need permission to change `Fakturacia`. Otherwise you see the state as text. **Automaticky** means `e`. **Nastavené ručne** keeps the state from the button or a cancellation. After cancelling, **Obnoviť automatický výpočet** returns the order to `e`. `os` can be set only by the button.

**Orders from a CSV file.** The import page names the automatic steps it leaves out. If you may not see every table a step uses, it only says that some steps are left out. An imported order stays at `e`. It has no row in `Fakturacia`, no DPH rows and so no totals, no debt in `Evidencia_vydanych_faktur` and no invoice. `Stav` cannot be chosen by hand yet either.

To get all of it, change something on every `Tovar` line and save it. Then do the same on every order. Saving only the order creates its draft, but the DPH and the amounts stay missing until every goods line is saved too. You can also type the orders in instead of importing them. Do not import `Fakturacia`, because the next save of the order is then refused. An imported `Prijata_faktura` needs a link to the original eFaktúra and a save to enter the register.

**Collect.** Open the invoice in `Evidencia_vydanych_faktur` and add a row in `Uhrady`. Check the date and enter 200.00 EUR in `Suma`. The invoice’s `Zostava` falls to 169.00 EUR. The last 169.00 EUR brings it to 0.00 EUR. Check both payments against the bank statement.

**If the buyer pays before closing**, a payment blocks cancellation of the draft. A negative payment records a refund and keeps the original payment history. After closing, issue a separate `dobropis` for a credit. Decide whether to restock through a new card and `Prijem`.

### An order in another currency

**`Zakazka.Mena` starts as `Currency code` of the firm in `Dodavatel`, which is EUR.** To sell in CZK, pick the firm, change `Mena` to CZK and save before you add the goods. A duplicated order keeps its currency. Without a firm, enter `Mena` yourself, because an order cannot be saved without it.

- **The order, its goods, DPH and the invoice are in `Mena`.** The card price is in EUR, so it is suggested only on an order in EUR. On another order `JPC` is empty and you type it in the currency of the order. `JPC_karty` still shows the price from the card. The program converts nothing.
- **Stock stays in EUR.** That is everything on `Skladova_karta`, `Prijem` and `Vydaj`, and `JNC` and `NC` on `Tovar`. **Vydať tovar** on an order in another currency leaves `Vydaj.Cena` empty.
- **The registers and `Uhrady` count only EUR.** An invoice in another currency has a row in `Evidencia_vydanych_faktur` without an amount. Follow its payment outside this profile.
- **`Mena` cannot change once a line in `Tovar` has a price**, also after you delete that line. Create a new order instead. If `Uhradena suma` is filled in, enter it again together with the new currency.
- **A change of `Dodavatel` sets `Mena` to the currency of the new firm.** On an order in EUR nothing changes when the new firm has EUR too. On an order in another currency choose the firm before you add the goods. The program refuses to clear `Dodavatel` alone, because the order would lose its currency.
- **An invoice with DPH also needs it in EUR.** Enter `VAT currency code` `EUR` and the amount in `VAT in EUR` on the draft.

### The printed forms

The year starts without printed forms. There are three invoice layouts and a separate delivery note.

| File | What it prints | Where it is attached | What closes the record |
|---|---|---|---|
| `faktura.txt` | Invoice with a separate dates section | The `eFaktúra` tables, `einvoices` | Confirming issue in eFaktúra in step 6 |
| `faktura_eu.txt` | Same invoice fields with dates beside the seller | `einvoices` | The same |
| `faktura_eu2.txt` | Same fields plus space to record dispatch and receipt by hand | `einvoices` | The same |
| `dodaci_list.txt` | `Dodací list` without prices, with space to write the SPZ, driver, recipient and OP number by hand and two signatures | `Zakazka` | Closes nothing |

All three invoice layouts use the data mapped to the XML. Choosing a layout leaves the tax treatment and destination unchanged. Enter any applicable exemption code or wording on the tax row of the order in `DPH_zakazky`. Check both previews before issuing.

**Before the first use** replace the sample details of your firm in `dodaci_list.txt`, including `xxx`. The delivery note uses the details in that file. Leave the invoice files’ placeholders in double braces. They refer to the invoice tables and columns.

**Attach the invoice.** Select the new year first, the shared profile has no printed forms. Open **Dokumenty → Šablóny → Importovať šablónu → Importovať textový súbor** and choose `faktura.txt`. Open **4. PDF (voliteľné)** and set the page as in the table below. Enter `Faktúra` as **Názov šablóny**. **Použiť existujúce tabuľky** names `einvoices` with its accounts, lines, line properties and tax rows. Click **Pripojiť šablónu**. If the program says that it cannot use the shared table, click **Skúsiť znova**. If that does not help, look under **eFaktúra → Tabuľky faktúr** whether the invoice tables are set up, and ask for access to the XML mappings. Do not choose **Vytvoriť nové tabuľky**, the tables are there already.

Repeat for `faktura_eu.txt` and `faktura_eu2.txt` if needed. Give them different names, such as `Faktúra do EÚ` and `Faktúra s dodacím listom`. Select one under **Šablóna PDF** in step 5. Existing years keep the imported text until you [update the attached template](#e4-the-printed-forms).

**Attach the `dodací list`.** Do the same with `dodaci_list.txt` and the name `Dodací list`. **Použiť existujúce tabuľky** names `Zakazka` with the goods from `Tovar`.

| 4. PDF (voliteľné) | Value for all four files |
|---|---|
| **Papier** | A4 |
| **Orientácia** | Na výšku |
| **Veľkosť textu (pt)** | 10 |
| **Okraje (mm)** | **Horný** 11, **Dolný** 11, **Ľavý** 20, **Pravý** 20 |

The page is saved with the form. It stays when you import a changed text, copy the year, or export and import the blueprint. **Do not set a closing rule on `dodaci_list.txt`.** Making a PDF in Documents leaves the invoice and its order open. Mark the invoice as issued in eFaktúra to close both.

**Print the `dodací list`.** Fill in `C.DL` on the order. Open **Dokumenty** there, choose **Dodací list** and click **Vystaviť dokument**. You can do this before or after the invoice. Write the SPZ, the driver, the person who takes the goods and the OP number on the paper by hand. The driver signs under `Podpis vodica` and the person who takes the goods under `Podpis`.

**Print the invoice again.** Open **eFaktúra → Odchádzajúce faktúry** and choose **Stiahnuť PDF**. An archived PDF stays exactly as issued. When the original is missing, the program can make a copy from the locked data with an available template. The screen identifies it as a copy. Earlier PDF issues and delivery records are under **História doručenia a staršie PDF**. Check long names and page breaks before giving the printout to the customer.

### Where the order and shipment steps are recorded

| Step | Where to look | Step | Where to look |
|---|---|---|---|
| 1 Order received | New `Zakazka` with its customer | 12 Dispatched | Click **Vydať tovar** to reach `os`. |
| 2 Draft | `e` and `Tovar` | 13 Courier collection | `Datum_vyzdvihnutia` in `Preprava`, no form |
| 3 Under review | Check lines at `e` | 14 In transit | Track with the courier |
| 4 Ready to pick | Check quantities on the stock cards | 15 Out for delivery | Courier only |
| 5 Picking | Use the `Tovar` lines | 16 Delivered | Enter `Datum_dodania` |
| 6 Picked | No separate mark | 17 Invoiced | Mark the invoice as issued at `os` to reach `fv`. Record sending separately. |
| 7 Packing | Use the same lines | 18 Awaiting payment | Positive `Zostava` |
| 8 Packed | No separate mark | 19 Paid | `Uhrady` and bank record |
| 9 Transport ordered | `Datum_objednania` in optional `Preprava` | 20 Reconciled | Compare with books by hand |
| 10 Shipment registered | `Preprava.C.zasielky`, label from courier | 21 Completed | Check delivery, invoicing and settlement. No extra letter. |
| 11 Ready for dispatch | `C.DL`, then print the `dodací list` | | |

### Receiving goods and paying suppliers

Open the supplier’s `faktúra` under **eFaktúra → Prijaté**, tick it off and approve it, see [Tick off a received invoice](#tick-off-a-received-invoice). Skip carriage for stock and check pack sizes. Enter paper bills and DPH by hand. At 23 %, our calculation on 151.50 gives 34.85. Keep the supplier’s 34.84. For a linked invoice, open `Evidencia_prijatych_faktur` and add a payment of **186.34 EUR** when you pay. Paper bills without an eFaktúra stay in `Prijata_faktura` only.

### Where to enter things

| Table | Your part and what fills itself |
|---|---|
| `adresar` | Select the companies for buyers and sellers here. Enter your firm’s contact details and bank account before invoicing. `Nazov_uctu` and `BIC` of your firm go to the invoice too. |
| `Dodacia_adresa` | One row for each place where a customer takes goods. Pick it on `Zakazka` and the street, town, postal code and country fill themselves. Enter `Stat` as a code such as `SK`. A correction here reaches every open order and its draft, see [Delivery to another place](#delivery-to-another-place). Leave the order empty to deliver to the firm itself. |
| `Otvaracie_hodiny` | Optional. Say what it is in `Nazov`, for example an office, or pick the delivery address. Then days, from and to. A lunch break is a second row. |
| `Sk_Osnova` | Give a product its number and name once. Every year uses the same list. Enter `EAN`, `Colny_kod` and `Krajina_povodu` if you know them, they go to the `eFaktúra`. `SUKL_kod` is only for you. |
| `Skladova_karta` | Choose the product and pick `DPH %` (`0`, `5`, `19`, or `23`). `Kategoria_DPH` starts as `S`, so pick another code for goods at `0`. Enter `Sarza`, pick the unit of one piece in `Jednotka` and enter `Expiracia` if you know it. `Balenie` is the contents of one pack as text, such as `2 ks`, or stays blank. Change `Krajina_povodu` when this batch comes from another country. Stock and value follow movements. |
| `Prijem` | Enter or accept the date, quantity and unit cost. It adds stock and calculates value. |
| `Prevod_tovaru` | The program remembers your product choice for each supplier, item code, unit and pack size. |
| `Zakazka` | Choose the customer in `Odberatel` and your firm in `Dodavatel`, which fills in `Mena`. Enter the order number, `Typ_dokladu` and dates. An order cannot be saved without `Typ_dokladu` and `Mena`. You need only `Datum_dodania` to dispatch. The invoice number and both invoice dates can wait until you issue the invoice. Enter the customer’s order number in `Obj`. `Referencia_odberatela`, `Poznamka`, `Platobne_podmienky` and `Povodna_faktura` are optional and go to the invoice. The state, totals and `VS` fill themselves. |
| `Tovar` | Pick a card and quantity. Check the suggested price, DPH, `Kategoria_DPH` and unit. The line adds up. On an order in another currency type `JPC` yourself. |
| `Fakturacia` | One row per order appears automatically. Change the seller, dates and invoice number on `Zakazka`. Use the state list only for exceptions. |
| `Vydaj` | **Vydať tovar** on the order fills it in. For a split delivery write it by hand, one row for each card and order. Enter `Datum`, `Karta` and `Pocet_MJ`. `V/P_cislo` and `Zakazka` are optional. The card supplies the product, batch and sale price. Type over `Cena` if you agreed another price. |
| `Preprava` | Enter one row per shipment. The order shows the count. |
| `DPH_polozka` | Each goods line joins its DPH rate and category automatically. |
| `DPH_zakazky` | Read one base, DPH and total per rate and category. For `E`, `AE`, `K`, `G` and `O` say why there is no DPH, in `Kod_oslobodenia`, `Dovod_oslobodenia` or both. A hyphen in `Kategoria_DPH` means that some lines still have none. Duplicating the order, or restoring an older version with its lines, calculates them again from the goods. |
| `Povodna_faktura_zakazky` | Nothing to enter. It holds the invoice you picked in `Zakazka.Povodna_faktura`. |
| `Prijata_faktura` | Check supplier, dates and amount due. The DPH rows give the total. |
| `DPH_prijata` | Keep the supplier’s amounts. Paper entries get a suggested DPH. |
| `Evidencia_vydanych_faktur` | What each buyer owes us in EUR. A draft has no amount here until its goods are dispatched. |
| `Evidencia_prijatych_faktur` | What we owe each supplier. |
| `Uhrady` | Open it from either register to record a payment or refund. All three tables are shared across years. |
| `Uc_Osnova` | Set up the accounts and their classes. |
| `Uctovnictvo` | Enter the books separately, with the same three dates. `Datum_dodania` selects the period. |

### Before you send

- An `eFaktúra` needs the customer’s order number or their reference ([Peppol R003](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-peppol/PEPPOL-EN16931-R003/)). Enter the order number in `Obj` on the order. If the customer gave you none, enter their reference in `Referencia_odberatela`. Check seller, account, dates and amount due. If the customer already paid something, enter it in `Uhradena suma` on the order and the invoice asks only for the rest.
- Check that every goods line has `Kategoria_DPH` and `Jednotka` and the order has `Sposob_uhrady`. What is missing on the order stays empty on the invoice.
- Open `DPH_zakazky` of the order and enter `Kod_oslobodenia` or `Dovod_oslobodenia` on each row with `E`, `AE`, `K`, `G` or `O`. **No form and no XML adds the words of the law by itself.** For `AE` the law wants `prenesenie daňovej povinnosti`. For an exempt sale it wants the paragraph or `dodanie je oslobodené od dane`. See [VAT Act § 74(1)(h) and (k)](https://static.slov-lex.sk/pdf/SK/ZZ/2004/222/ZZ_2004_222_20270101.pdf).
- For a document that the buyer writes (`389`, `527`, `261`) enter `vyhotovenie faktúry odberateľom` in `Poznamka`. The law wants it in § 74(1)(j).
- For a `dobropis`, a `ťarchopis` or a corrected invoice pick the original invoice in `Povodna_faktura`.
- For an ordinary domestic sale covered from 1 January 2027, issue within 15 days of delivery. Delivery on 10 February gives 25 February. Track this yourself. See [VAT Act § 85o(2), (3) and (6)(a)](https://static.slov-lex.sk/pdf/SK/ZZ/2004/222/ZZ_2004_222_20270101.pdf).
- A `dobropis` leaves the recorded debt unchanged. Its own row in `Evidencia_vydanych_faktur` has no amount. There is no order confirmation yet.

### Why these choices were made

| Date in 2026 | Decision | What would go wrong otherwise |
|---|---|---|
| 24 Dec | One final `faktúra` per order. Send by hand, close on the final result. | A queued message is still pending. Later edits would change the record of what went out. |
| 25 Dec | Separate years share invoices and addresses within one business. Review incoming changes. | A January bill can belong to December. A changed phone number must never create a second supplier. |
| 26 Dec | Sell finished stock only. Count it on the card. | Planned production and pooled batches could promise unavailable goods. |
| 26 Dec | One letter controls the whole order. Drafts follow edits. | A separate cancel switch or a refresh button could leave an old draft ready to send. |
| 27 Dec | One receipt per card. Issue at dispatch. Read cost on the card. | Adding two unit costs distorts value. Waiting for invoicing leaves departed stock for sale. |
| 27 Dec | Separate delivery and due dates. Calculate sales DPH once per rate, keep supplier figures. | January payment terms could move a December sale. Rounding each line can change cents. |
| 27 Dec | Keep separate registers for buyers and suppliers and one row per payment. Send before payment if needed. | Deleting a paid cancellation hides the refund. Waiting for money may delay the buyer’s bill. |
| 27 Dec | Keep one order per bill. | Combining orders would lose their separate histories. |
| 27 Dec | `Datum_vystavenia` on `Zakazka` and `Uctovnictvo`. The `eFaktúra` takes it from the order. | The issue date would exist only on the `eFaktúra`, and the books would not show it. |
| 27 Dec | The plain `Datum` on `Zakazka` is removed. Each `Tovar` line shows `Datum_dodania` of its order. | Nobody could tell which date it means. The three named dates say it, and a line cannot differ from its order. |
| 27 Dec | Require delivery, issue and due dates at `k`. | An invoice needs all three dates. |
| 27 Dec | No rows are moved over from the 2017 file. The new file starts empty. | Old columns with an unclear meaning would have to be guessed for every old row. |
| 27 Dec | `Sk_Osnova` is shared by all years. | Every year would need the same goods typed again, and the new-year button could not tell which goods a card holds. |
| 27 Dec | Payments may be dated in a closed year. The few orders still open on 31 December are entered again in the new year by hand. | Refusing a payment that really arrived helps nobody. Moving a handful of orders is not worth a new function. |
| 27 Dec | Optional dates and shipments. Keep transport pricing for later. | One box number cannot cover several shipments. Missing paperwork must never stop dispatch. |
| 27 Dec | Both registers and `Uhrady` are shared by all years, like `adresar`. | A December bill paid in January would have to be typed again as a new debt, and the two copies could differ. |
| 27 Dec | Delivery addresses are an own table under the customer, shared by all years. The order keeps a copy. | Typing the address on each order repeats work and mistakes. A live address would rewrite where old goods went. |
| 27 Dec | Closed books also close the stock. After January is closed, no `Prijem` or `Vydaj` dated in January or earlier can be added, changed or removed. A closed year refuses every one. | Stock could change under a balance that is already closed. |
| 27 Dec | `Prijem` and `Vydaj` always need a date. Only `Vydaj.Datum` records the day the goods left. | Goods can leave on 30 January and be entered on 2 February. |
| 27 Dec | A link offers only rows that fit. `Dodacia_adresa` of the buyer and `Otvaracie_hodiny` of the same firm. | An order could be sent to the address of another customer. |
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
| 29 Dec | Keep orders and stock separate. Enter `Vydaj` when goods leave. | An order can leave in several shipments. Only the quantities that have left should reduce stock. |
| 29 Dec | `Prijem`, `Vydaj` and `Zakazka` each have a column for a received and for a sent `eFaktúra`. Goods point to one line, an order to the whole invoice. All are optional. | Goods returned to a supplier leave through `Vydaj` and belong to a received `dobropis`. Goods returned by a customer come in through `Prijem` and belong to a sent one. A `dobropis` is its own order, so an order never needs two. |
| 29 Dec | The program creates the company of a new supplier from the received `eFaktúra`. When somebody of that name is there already and no number tells whether it is the same one, a person decides. | Every bill of a new supplier would wait until somebody enters the company by hand. One supplier entered twice would split what we owe. |
| 29 Dec | The program creates only what is certain. Boxes without known pieces, dates outside the year, an invoice received twice and goods that may be there already wait for a person. | A wrong count of pieces gives wrong stock and a wrong price, and nobody would look for it. |
| 29 Dec | A received `eFaktúra` is a checklist. A link made by hand counts like one made by the program, and only a person approves. | Whoever enters bills by hand would have to do the work twice. A `dobropis` or a rare kind of bill could never be finished. |
| 31 Dec | Actions move the order, dates do not. `v` and `k` are gone and `os` is back. The draft starts at `e`. | Waiting for billing dates would delay dispatch and printing from a new order. |
| 31 Dec | Dispatch needs only `Datum_dodania`. Issuing or sending needs all three dates, the number and the seller. This replaces the rules for `k`. | Goods could not leave until somebody chose the payment terms. |
| 31 Dec | A draft is owed only from `os`. | Orders still in the warehouse would look like unpaid invoices. |
| 31 Dec | `Expiracia` is text. The papers and the `eFaktúra` show it as typed. | A date column could not hold an expiry such as `05/2028`. |
| 31 Dec | The draft only copies the order and `adresar` until the invoice is issued. What it copies is locked on it, also while it is empty. This replaces the issue date typed on the invoice. | A value typed on the draft or an old address would differ from the order and nobody would notice. |
| 31 Dec | An open order and its draft show the delivery address as it is in `Dodacia_adresa`. Issuing the invoice locks both with the address of that moment. This replaces the copy from 27 December. | A corrected street would stay wrong on open orders and invoices until somebody refreshed each one. |
| 31 Dec | A missing unit, payment method, electronic address or issue date stays missing. An invoice without an issue date cannot be issued. | The customer would get a value that nobody entered. |
| 31 Dec | A new or duplicated order has no `C.Faktury`. A person enters it. This replaces the order number plus one. | Orders and invoices are numbered separately. A made up number could skip or repeat an invoice. |
| 31 Dec | Each order has its own `Mena`, which starts as the currency of the seller. Stock and both registers stay in EUR. | Every amount was fixed in EUR, so the first sale in another currency would need a new year file. Stock is valued in EUR. |
| 31 Dec | The Typst templates print only columns that the XML carries too. They follow no link to `adresar` and guess no date, number, document type, payment method or BIC. | The paper would say something that is not in the XML. |
| 31 Dec | `EAN` is entered once on `Sk_Osnova`. Open orders and drafts show it live and an issued invoice keeps it. `SUKL_kod` stays on `Sk_Osnova` alone. | A wrong EAN would have to be corrected on every card, order and draft. |
| 31 Dec | The Typst forms add no sentence of their own. Reasons, notes and payment texts are printed as the XML has them. | The paper would say something that is not in the XML. |
| 31 Dec | The reason for a zero rate is entered on `DPH_zakazky`, once for each rate and category of an order. This replaces the wording typed on the draft. | It would be lost with every new draft, and an order with two categories needs two reasons. |
| 31 Dec | Every new field for the invoice is optional and starts empty. | The customer would get a value that nobody entered. |
| 31 Dec | `Jednotka` is picked from the codes of the `eFaktúra`. Every code is explained in **Nápoveda**. A pallet is `XPX`. `XPA` is a small packet. | A typed `ks` is no code, so the `eFaktúra` would be refused. |
| 31 Dec | The order has no columns for the driver, SPZ and OP number. They are written by hand on the `dodací list`. | The columns were not used. |
| 31 Dec | The contents of a pack are text in `Balenie`, which goes to the `eFaktúra` under the same name. The Typst templates print every property of an item as `Name: Value`. This replaces `Ks v kartóne` and the column `MJ/KART`. | A pack is not always a carton. `KS/2 ks` looked like a unit, and any other property was missing on the paper. |
| 31 Dec | The Typst invoice prints every value of the XML that is filled in. The `predfaktúra` leaves out the VAT and the `dodací list` the prices and payments. A blank value leaves no label. | The paper and the `eFaktúra` would say different things. |

### Which `eFaktúra` belongs to it

The table includes the [optional invoice links](#set-it-up-once). A fresh import has no invoice link columns on `Zakazka` or `Vydaj` and only the received line link on `Prijem`.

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
| Goods of a supplier from abroad | Check the suggested rate against your resale rate. | Create the stock card with your `DPH %` and then the receipt. Or answer **Sadzba DPH pri predaji** in **Kontrola**. |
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
| You correct its row to Stavba 6 | every open order and its draft invoice show Stavba 6 at once, issued ones keep Stavba 5 |
| The customer moves to Nová 20 | add a second row for the new place and pick it on the orders that should go there |

**Correct a mistake in the same row, but add a row for a new place.** An order is open until its invoice is issued, also when its goods have already left. Rewriting the row would change that order too.

When a warehouse closes for good, open its row and choose **Vyradiť** in the record actions. The address disappears from the table and from picking, in every year. Orders that used it still show it and can still be finished. **Vyradené záznamy** in the same menu brings it back. An address no order ever used can simply be deleted. Repeating an old order with such an address is refused until you pick another one.

Only the addresses of the buyer are offered. An address of another customer is refused.

### Still open

See #94 for old fields, dates and zero DPH, #42 for stock valuation, #96 for transport prices, #97 for bank matching and year change, #98 for `Obj` and `ObjObj` and #85 for advances and corrections. A visible discount, exchange rates and debts in another currency are still wanted.

---

## Reference for setting up the year

### A. Shared tables and year setup

Use `sklad_a_predaj2.kompress-profile.json` for each year. It defines 15 tables for the year and seven shared tables. The seven connections described below are in `sklad_a_predaj2.kompress-connections.json`. If this guide and the files ever disagree, the files count.
- The blueprint uses version 5 of the profile format. The accounting currency is EUR. Each order has its own `Mena`.
- The `modules` list is `sales`, `bank_reconciliation`, `pricing`, `accounting`, `documents_text`, `financial_reports_basic`, `posting_templates`, `carry_exact`, `connect_tables`. They switch functions on. Accounts, price lists and bank matching still have to be set up. `documents_text` is on and holds no form, see E4. One price rule comes with the file, `Odberateľ, potom množstvo`, the customer first and then the quantity. It allows a price entered by hand and asks for a reason. No price list uses it yet.
- Set up the shared company directory and the Slovak `eFaktúra` preset once. The years reuse `adresar`, `Sk_Osnova`, `Evidencia_vydanych_faktur`, `Evidencia_prijatych_faktur`, `Uhrady`, `Dodacia_adresa` and `Otvaracie_hodiny`. Keep both files for later years because a year export can omit `Otvaracie_hodiny`. Leave `company_directory` in the shared area. The warehouse invoice preset shares `adresar` with the sales profile.
- The inbox, the original electronic invoices, your own invoices and closed documents are shared across years. All `received_*`, `einvoice_*` and `einvoices` tables below are shared too. The connections belong to the year. The program remembers which order an invoice came from. It does not fill in `Zakazka.Odoslana_eFaktura`. Stock and orders belong to one year. Both registers and `Uhrady` are shared, so every year sees the same balances. Bank matching cannot use `Uhrady` yet (#100). Save the list of open balances on 31 December, because later payments change it. Closing a year does not yet stop a payment dated in that year.

### B. Table and column inventory

A link points to a row. A live value follows later changes. A copied value keeps what was there when you chose the row. Amounts are in EUR, except where a line says that they are in `Zakazka.Mena`. They are rounded to cents where a line says so. `link(X)` means that the column points to a row of table X. Section C lists the calculations.

#### B1. Products and stock

- **`Sk_Osnova`** is shared by all years. A renamed product shows its new name in every year. `C.Tovaru` is `int`, `Tovar` is `text`. Optional `EAN` (text) is the EAN or GTIN of the piece you sell. The program accepts 8 to 14 digits. A valid number has 8, 12, 13 or 14 of them, but neither the exact length nor the check digit is checked. Receiving goods does not fill it in. Optional `Colny_kod` (text) is the customs code of the product in the Combined Nomenclature of the EU, exactly 8 digits. Optional `Krajina_povodu` (text) is the country where it was made, two capital letters such as `SK`. The program checks the form of both, not whether the code exists. Optional `SUKL_kod` (text) is your own note with the ŠÚKL code. No other table, invoice, XML or printed form reads it. This is the product catalogue. Putting stock here would obscure which card can supply a line.
- **`Skladova_karta`** has `Datum` (date), `C.Tovaru` (link to `Sk_Osnova`), live `Tovar`, `EAN` and `Colny_kod` from that product, `Krajina_povodu` as an overridable copy, unique `C.Karty` (text), required `DPH %` (numeric sales rate limited to `0`, `5`, `19`, or `23`), optional `Kategoria_DPH` (text, one of `S`, `E`, `AE`, `K`, `G`, `O` and `Z`, starts as `S` with override), `Sarza` (text), optional `Expiracia` (text), optional `Balenie` (text, the contents of one pack such as `2 ks` or `12 ks`), optional `Jednotka` (text, the unit code of one piece such as `H87`, one of the codes in [E1](#e1-the-invoice)), `Dodavatel` (link to `adresar`) and sale unit price `PC` (money). `Nakupna_cena` (money) takes the purchase unit cost from the receipt. `Hodnota` (money, rounded to cents) values physical stock at that cost. `Pocet_MJ` counts pieces in stock and cannot go below zero. Card links show the card, product, batch and expiry. This also distinguishes cards on `Prijem` and `Vydaj` without storing the expiry on either movement.
- **`Prijem`** belongs to `Karta` (required unique link to `Skladova_karta`). A card may await its first receipt. `Datum` (date), `V/P_cislo` (text) and `Riadok_faktury` (link to `received_lines`) identify the movement and optional evidence. `Riadok_odoslanej_faktury` (link to `einvoice_lines`) is for goods a customer returns. `C.Tovaru` copies the card link, `Tovar` reads the product name live, `Sarza` copies the card batch with override. `Cena` (money, not rounded to cents) becomes `Nakupna_cena` on the card. `Spolu` (money, rounded to cents) is the cost of the whole receipt. `Pocet_MJ` (numeric) adds to stock. Raise the quantity on this one receipt for more of the same stock. A second receipt would add its unit price to the first. `Datum` is required. A receipt dated in a closed month cannot be changed.
- **`Vydaj`** requires `Datum`, `Karta` and `Pocet_MJ`. An issue dated in a closed month cannot be changed. The optional `Zakazka` link identifies the order for the shipment. `Riadok_faktury` (link to `received_lines`) and `Riadok_odoslanej_faktury` (link to `einvoice_lines`) are optional. `Pocet_MJ` (numeric) subtracts from stock via `Karta` (copied link to `Skladova_karta`). `V/P_cislo` is text entered by hand. `C.Tovaru`, `Tovar` and `Sarza` behave as on `Prijem`. `Cena` copies the card’s `PC` with override. The button takes `JPC` from an order in EUR and leaves `Cena` empty on any other. `Spolu` (money, rounded to cents) is the sales value. Read the cost on the card.
- **`Prevod_tovaru`** requires `Dodavatel` (`link(adresar)`), `Kod_dodavatela` (text) and `Jednotka` (text). The fourth part of the match is `Kusov_v_baleni` (optional whole number). `Tovar` links to `Sk_Osnova`.

#### B2. Orders, dispatch and sales tax

- **`Zakazka`** requires `C.Zakazky` (text). `C.Faktury` (text) and `Dodavatel` (`link(adresar)`) are required when invoicing. The hidden `Ucet_dodavatela`, `Nazov_uctu_dodavatela` and `BIC_dodavatela` read `Ucet`, `Nazov_uctu` and `BIC` from the selected seller. `Odberatel` links to `adresar`. The program accepts the same number twice, so check both numbers. `VS` (text) is calculated from the year of `Datum_dodania` and `C.Zakazky`, and stays empty until delivery. Use digits only in `C.Zakazky` and leave the year out. `C.DL` (text) is confirmed as the delivery note number. `Obj` (text) is the customer’s order number and `ObjObj` (text) our own one, both go to the invoice. `Prijata_eFaktura` (link to `received_invoices`) and `Odoslana_eFaktura` (link to `einvoices`) are optional and picked by hand.
- **`Zakazka.Mena`** (currency) is required and holds an ISO code. It starts as `Currency code` of the row in `Dodavatel` and can be changed. All five amounts of the order are in it. The form shows `Dodavatel` and `Mena` right above the first of them.
- **For the invoice `Zakazka` also has** the required `Typ_dokladu` (text) with the same twelve codes as `einvoices.Type code`, optional `Sposob_uhrady` (text) with eleven payment codes and optional `Datum_danovej_povinnosti` (date). Optional too are `Referencia_odberatela` (text), the customer’s own reference such as a department, `Poznamka` (text), `Platobne_podmienky` (text) and `Povodna_faktura` (`link(einvoices)`), the invoice that this one corrects or that covered its advance. [E1](#e1-the-invoice) lists the codes. None of them is suggested. `Uhradena suma` (money) is what the customer already paid. `Na uhradu` (money) is the gross less that payment, or the whole gross when nothing was paid. It carries the amount to pay to the invoice and to the register.
- **`Zakazka` has three dates.** `Datum_dodania` records delivery. `Datum_vystavenia` supplies the issue date of the invoice. `Datum_splatnosti` supplies payment terms independently of the accounting period. `Spolu bez DPH`, `Spolu DPH` and `Spolu s DPH` are amounts in `Mena` rounded to cents. They sum the bases, taxes and gross amounts in every state. The gross less `Uhradena suma` feeds the register as `Na uhradu`. `Stav` holds one of `e`, `os`, `s`, `fs` and `fv`. After `fs` or `fv` it cannot change any more.
- **For delivery `Zakazka` has** the optional `Dodacia_adresa` (`link(Dodacia_adresa)`) with five live values `Dodanie Nazov` ← `Nazov`, `Dodanie Ulica` ← `Ulica`, `Dodanie Mesto` ← `Mesto`, `Dodanie PSC` ← `PSC` and `Dodanie Stat` ← `Stat`. They cannot be typed. The invoice and the `dodací list` take the address from these values. After `fs` or `fv` the order keeps the address it was closed with.
- **`Tovar`** belongs to an order through the required `C.Zakazky` (`link(Zakazka)`). `Datum_dodania` reads the order live, so it cannot be typed on the line. `C.Karty` is a required `link(Skladova_karta)`. `C.Tovaru`, `Tovar`, `EAN`, `Colny_kod`, `Krajina_povodu` and `Dodavatel` read live from that card. `Stav` and `Odberatel` read live from the order. The card supplies copied `JNC` from `Nakupna_cena`, `Sarza`, `Expiracia` and `Balenie` from the same named fields, `Cislo_karty` from `C.Karty` and `JPC_karty` from `PC`, plus an overridable copy `DPH %` from the selling rate. `JPC` (money, not rounded to cents) is the sale unit price in `Zakazka.Mena`. It takes `JPC_karty` on an order in EUR, is empty on any other and can be typed over. `PocetMJ` is numeric. `Cislo_karty` is not on the form. `NC` is the cost of the line in EUR and `PC` its price before DPH in `Zakazka.Mena`, both rounded to cents. When picking a card you see its date and the current `Pocet_MJ`. Other open orders can refer to the same pieces.
- **For the invoice `Tovar` also has** `Kategoria_DPH` and `Jednotka`, overridable copies of the same named fields on the card. `Kategoria_DPH` accepts `S`, `E`, `AE`, `K`, `G`, `O` and `Z` and may be empty. The hidden `Skupina_DPH` holds the category or a hyphen while it is empty. It only groups the lines in `DPH_zakazky`.
- **`Fakturacia`** gets one row per order through the unique `Zakazka` link. `Datum` starts at today. `Stav` starts at `e` and is shown on the order. The three dates `Datum_dodania`, `Datum_vystavenia`, `Datum_splatnosti` and the number `C.Faktury` follow the order. They are read only here, even when blank. A hidden, read-only `Dodavatel` follows the seller on `Zakazka` for the same check. `Datumy_zakazky` requires `Datum_dodania` at `os`. At `fs` and `fv` it requires a seller, all three dates and a number with at least one character other than a space. Closing sets the final date and locks the entry.
- **`Preprava`** requires `Zakazka` (`link(Zakazka)`), which allows many shipments per order. Optional `Dopravca` (`link(adresar)`), `C.zasielky` (text and display value), `Datum_objednania` and `Datum_vyzdvihnutia` (dates) record courier, tracking, booking and collection. It has no price and no goods lines, and it changes nothing on the order. The count on the order can lag.
- **`DPH_zakazky`** requires `Zakazka` (`link(Zakazka)`) and `Sadzba` (numeric). `Kategoria_DPH` (text) comes from `Tovar.Skupina_DPH`. There is one row for each rate and category on an order. `Zaklad`, `DPH` and `Spolu` (money in `Zakazka.Mena`) compute the base, tax and gross for each row. Optional `Kod_oslobodenia` (text, one of the 62 `VATEX-EU` codes) and `Dovod_oslobodenia` (text) say why there is no DPH. You enter both by hand. They stay when the quantity, price or number of lines changes. They disappear with the row when its last line leaves it. The rows belong to the order. After closing you cannot add, edit or remove them.
- **`Povodna_faktura_zakazky`** has one row for an order with `Povodna_faktura` and none for any other. The required unique `Zakazka` (`link(Zakazka)`) and the required `Faktura` (`link(einvoices)`) are filled in and locked by a connection. It exists so that an invoice without an original gets no empty row in `einvoice_references`, where `Purpose` is required.
- **`DPH_polozka`** assigns one goods line, the required unique `Polozka` (`link(Tovar)`), to one required `DPH` (`link(DPH_zakazky)`). Live `PC` reads `Polozka.PC`. This lets a rate sum exactly its own lines without a column for each possible percentage.

#### B3. Bills and settlement

- **`Prijata_faktura`** requires `C.Faktury` (text), the number of the bill. `Dodavatel` (`link(adresar)`) is the firm we owe. `Datum_vystavenia`, `Datum_dodania` and `Datum_splatnosti` (dates) separate issue, supply and payment. `Spolu s DPH` (money) sums tax rows. `Na uhradu` (money) defaults to gross but accepts the actual payable amount, which can differ. `eFaktura` (unique `link(received_invoices)`) points to the electronic original and stays empty for paper. Deleting the bill frees its `eFaktúra`.
- **`DPH_prijata`** requires `Prijata_faktura` (`link(Prijata_faktura)`). `Sadzba` (numeric) is optional. `Zaklad`, `DPH` and `Spolu` are money. The DPH calculation is a suggestion. The supplier’s amount wins and the total adds that actual amount. `Riadok_DPH` (`link(received_vat)`) points to the original row on the electronic bill.
- **`Evidencia_vydanych_faktur`** links each `Faktura` to one unique `einvoices` record. `Odberatel` and `Nazov_odberatela` follow its buyer. `Stav` shows whether the invoice is still a draft.
- **`Evidencia_prijatych_faktur`** links each `Faktura` to one unique `received_invoices` record. `Nazov_dodavatela` follows its seller name. The chosen `Dodavatel` comes from `Prijata_faktura`.
- **`Uhrady`** holds payments and refunds for both registers. Creating an invoice leaves this table unchanged. See section G for how each balance changes.

#### B4. Books and contacts

- **`Uc_Osnova`** requires the account number `C.Uctu`. `Nazov` is text, `Strana` is `D`, `MD` or `MD/D` and `APNV` is the class of the account in the statements.
- **`Uctovnictvo`** has the account `C.Uctu`, the sides `D` and `MD`, the number `C.Dokladu` and the required `Datum_dodania`, which selects the period. The optional `Datum_splatnosti` lets a 20 December delivery due on 3 January stay in December. `Datum_vystavenia` is optional and typed by hand like the others. `C.Faktury`, `Obsah`, `Stredisko`, `Identifikator` and `Poznamka` are text. `Firma` links to `adresar`. Nothing fills the books by itself. Enter every sale, receipt, issue and payment here separately.
- **`adresar`** requires `Firma` (`link(company_directory)`). `KZ`, `vztah`, `Banka`, `Ucet`, `Nazov_uctu`, `BIC`, `SkladM`, `Kontakt`, `tel.` and `SkladU` are text. `Nazov_uctu` is the holder of the account in `Ucet` and `BIC` identifies its bank, both optional. From the chosen `Firma` it shows `Ulica` ← `street`, `PSC` ← `postal_code`, `Mesto` ← `city`, `Stat` ← `country_code`, `ICO` ← `registration_number`, `Nazov` ← `name`, `DIC` ← `tax_id`, `IC DPH` ← `vat_id` and `Pravna forma` ← `legal_form`. `Firma source` may be empty, `sk`, `international` or `manual`.
- **`Dodacia_adresa`** is shared by all years and requires `Firma` (`link(adresar)`). `Nazov`, `Ulica`, `Mesto`, `PSC`, `Stat`, `Kontakt` and `tel.` are text. Lists show firm, name and town. One customer can have many.
- **`Otvaracie_hodiny`** is shared by all years and requires `Firma` (`link(adresar)`). The rest is `Nazov` (text, what the hours belong to), optional `Dodacia_adresa` (`link(Dodacia_adresa)`), `Dni` (free text such as `pondelok až piatok`), `Od` and `Do` (time). For reading only, nothing depends on it.

### C. Exact calculations

These are the formulas in the file. A result marked overridable can be corrected by hand.

| Result | Formula |
|---|---|
| `Prijem.Spolu` | `(money-mul (steel_get_column "Cena") (steel_get_column "Pocet_MJ"))` |
| `Vydaj.Spolu` | `(money-mul (steel_get_column "Cena") (steel_get_column "Pocet_MJ"))` |
| `Skladova_karta.Hodnota` | `(money-mul (steel_get_column "Nakupna_cena") (steel_get_column "Pocet_MJ"))` |
| `Skladova_karta.Kategoria_DPH` (overridable) | `(begin "S")` |
| `Zakazka.Spolu bez DPH` | `(steel_related_aggregate "sum" "DPH_zakazky" "Zaklad" "DPH_zakazky")` |
| `Zakazka.Spolu DPH` | `(steel_related_aggregate "sum" "DPH_zakazky" "DPH" "DPH_zakazky")` |
| `Zakazka.Spolu s DPH` | `(steel_related_aggregate "sum" "DPH_zakazky" "Spolu" "DPH_zakazky")` |
| `Zakazka.Na uhradu` | `(if (has-var? "Uhradena suma") (money-sub (steel_get_column "Spolu s DPH") (steel_get_column "Uhradena suma")) (steel_get_column "Spolu s DPH"))` |
| `Zakazka.VS` | `(if (has-var? "Datum_dodania") (string-append (substring (steel_get_column "Datum_dodania") 0 4) (steel_get_column "C.Zakazky")) "")` |
| `Tovar.NC` | `(money-mul (steel_get_column "JNC") (steel_get_column "PocetMJ"))` |
| `Tovar.JPC` (overridable) | `(if (equal? (steel_get_column "C.Zakazky" "Mena") "EUR") (steel_get_column "JPC_karty") void)` |
| `Tovar.PC` | `(money-mul (steel_get_column "JPC") (steel_get_column "PocetMJ"))` |
| `Tovar.Skupina_DPH` | `(if (has-var? "Kategoria_DPH") (steel_get_column "Kategoria_DPH") "-")` |
| `Fakturacia.Stav` (overridable) | `(begin "e")` |
| `Fakturacia.Datumy_zakazky` | `(if (string=? (steel_get_column "Stav") "os") (if (has-var? "Datum_dodania") "ano" "Chýba Datum_dodania") (if (member (steel_get_column "Stav") (list "fs" "fv")) (if (has-var? "Datum_dodania") (if (has-var? "Datum_vystavenia") (if (has-var? "Datum_splatnosti") (if (has-var? "C.Faktury") (if (string=? (trim (steel_get_column "C.Faktury")) "") "Chýba C.Faktury" (if (has-var? "Dodavatel") "ano" "Chýba Dodavatel")) "Chýba C.Faktury") "Chýba Datum_splatnosti") "Chýba Datum_vystavenia") "Chýba Datum_dodania") "ano"))` |
| `DPH_zakazky.Zaklad` | `(steel_related_aggregate "sum" "DPH_polozka" "PC" "DPH_polozka")` |
| `DPH_zakazky.DPH` | `(money-mul (steel_get_column "Zaklad") (decimal-div (steel_get_column "Sadzba") 100))` |
| `DPH_zakazky.Spolu` | `(money-add (steel_get_column "Zaklad") (steel_get_column "DPH"))` |
| `Prijata_faktura.Spolu s DPH` | `(steel_related_aggregate "sum" "DPH_prijata" "Spolu" "DPH_prijata")` |
| `Prijata_faktura.Na uhradu` (overridable) | `(steel_get_column "Spolu s DPH")` |
| `DPH_prijata.DPH` (overridable) | `(if (has-var? "Sadzba") (money-mul (steel_get_column "Zaklad") (decimal-div (steel_get_column "Sadzba") 100)) (money-mul (steel_get_column "Zaklad") 0))` |
| `DPH_prijata.Spolu` | `(money-add (steel_get_column "Zaklad") (steel_get_column "DPH"))` |
| `Zostava` in both invoice registers | `(if (has-var? "Uhradene") (money-sub (steel_get_column "Spolu") (steel_get_column "Uhradene")) (steel_get_column "Spolu"))` |

For the chairs, `Tovar.PC` is 2 × 150.00 = 300.00. The single 23 % group gives `Zaklad` 300.00, `DPH` 69.00 and `Spolu` 369.00. Splitting the chairs into two lines still produces one tax group. Two lines of 0.02 at 23 % illustrate why grouping matters. The 0.04 base gives 0.01 DPH, whereas two separately rounded taxes would sum to 0.00. On incoming bills, 151.50 × 23 % is exactly 34.845 before rounding. Retain the supplied 34.84 even when the suggestion is 34.85. Sum actual tax amounts across bills.

### D. Following rows and stock movements

Five connections follow changes when you save. `Príjem tovaru` and `Výdaj tovaru` write nothing until you click.

**Stav podľa dátumov** keeps the order’s dates, invoice number and seller together on the same `Fakturacia` row. Clearing any of these inputs also clears it there. The dates do not change `Stav`. They are checked when the goods are dispatched and when the invoice is issued or sent.

**Pôvodná faktúra zo Zákazky** works on an order with `Povodna_faktura`. It keeps that invoice in `Povodna_faktura_zakazky`, and `Faktúra zo Zákazky` makes one row in `einvoice_references` from it. Clearing `Povodna_faktura` removes both rows.

Correct an automatically filled value on its source. If a rule stops applying, the program normally removes the rows it created. It refuses the whole save if a payment or a lock prevents that removal.

#### D1. Tax on goods lines

**`DPH zo Zákazky`** works on every goods line in every state. It finds the row in `DPH_zakazky` with the same order, rate and category, or makes one, and joins the line to it in `DPH_polozka`. Lines of one rate without a category share one row, so the order total is right before anybody picks it. Changes to price or quantity flow through. A changed rate or category moves the line to its new row. When the last line leaves a row that the program made, the row disappears with its `Kod_oslobodenia` and `Dovod_oslobodenia`. Each line needs a rate. Cancelling keeps the lines and their tax rows.

**`Výdaj tovaru`** is the button **Vydať tovar**. It works at `e` once `Datum_dodania` is filled in, writes `Vydaj` and sets `os`. Saving an order never moves the physical stock.

#### D2. Card balance and order states

For each card, `Pocet_MJ` equals receipts in `Prijem` minus issues in `Vydaj`. Corrections reverse the previous contributions. The balance cannot go below zero. Saving, cancelling or closing an order leaves that balance and all recorded issues unchanged.

For the two chairs, the invoice and debt depend on the order state.

| `Zakazka.Stav` | Invoice in the `eFaktúra` tables | `Spolu` in `Evidencia_vydanych_faktur` |
|---|---|---|
| `e` | Open draft | Empty, `Zostava` is empty too |
| `os` | Open after dispatch | 369.00 |
| `s` | None | No row. A payment blocks cancellation. |
| `fs` | Sent and locked | 369.00 when dispatched first |
| `fv` | Manually issued and locked | 369.00 when dispatched first |

`fs` and `fv` are final. An order closed straight from `e` keeps an empty `Spolu`, because nothing follows a locked invoice. See G for steps back that a payment blocks.

**Names in the state list.** `Zakazka`, `Tovar` and `Fakturacia` show the words in the first table. The program stores the letters. Only the program can set **Odoslaná eFaktúra** and **Vystavená papierová faktúra**. A person who can read only the order still sees the words. On `Tovar` a person who cannot read the order sees the letter.

You can enter all three dates together. `os` requires only `Datum_dodania`. `fs` and `fv` require all three dates, `C.Faktury` and `Dodavatel`. If another row already refers to the balance, see G.

### E. Outgoing invoices and closing

**`Faktúra zo Zákazky`** works at `e` and `os`, for every customer. It keeps one invoice per order with all its lines in the shared `eFaktúra` tables. Cancelling removes the invoice. Returning to `e` makes a fresh one, so enter again what you typed on it by hand. That can only be a column the connection leaves alone, such as `Payment means text`, or one it only suggests, such as `Price base quantity`.

#### E1. The invoice

**Choose the seller on the order.** In `Zakazka.Dodavatel`, select your firm from `adresar`. The list includes customers too. You can save the seller, invoice number and dates together. The program fills in `Fakturacia` for you.

Check the buyer’s electronic address and registration scheme on the draft. The shared `adresar` suggests the electronic address from a Slovak DIČ and fills in the scheme. If you clear the address there, it stays empty and the program does not make one up. The draft reads every seller and buyer detail from `adresar`, so correct it there. Once the invoice is issued or sent, it keeps the details it had at that moment.

If the seller field is still on the `Fakturacia` form, your year uses the older setup. Updating the blueprint files leaves existing profiles unchanged. The new setup needs the order columns and both connections, `Stav podľa dátumov` and `Faktúra zo Zákazky`.

**To change the seller on a draft**, select another firm on `Zakazka` and save. Set `Currency code` to EUR on each seller’s address first. The order takes its `Mena` from the new seller, so a blank or different currency can prevent the change. Check the seller, VAT number, electronic address, payee and every bank account before issuing or sending. The seller details on the draft always belong to the selected firm. A payee and extra accounts that you typed can still belong to the previous seller. Once the invoice is issued or sent, the seller is locked.

If you need to recreate an unpaid, unissued draft, save any details you entered by hand first. Set `Stav` to **Zrušiť zákazku** and save. This removes the draft and the debt. Change `Zakazka.Dodavatel`, choose **Obnoviť automatický výpočet** and check the new invoice. If the goods had already left, click **Vydať tovar** again. It deducts nothing twice.

**Pick the codes on the order and its goods.** The draft copies them and locks them, so nothing has to be changed on the invoice.

| Column | Codes |
|---|---|
| `Zakazka.Typ_dokladu` | `380` invoice, `381` `dobropis`, `384` corrected invoice, `388` tax invoice, `80`, `84` and `383` `ťarchopis`, `393` and `396` factored invoice and `dobropis`, `389`, `527` and `261` invoice, `ťarchopis` and `dobropis` that the buyer writes for the seller. The `eFaktúra` preset has no code `386` for an advance invoice. |
| `Zakazka.Sposob_uhrady` | `10` cash, `30` and `42` bank transfer, `58` SEPA transfer, `48` card, `54` credit card, `55` debit card, `49` direct debit, `59` SEPA direct debit, `97` offset between partners, `1` not defined. |
| `Skladova_karta.Kategoria_DPH`, copied to `Tovar.Kategoria_DPH` | `S` a rate above zero, `E` exempt, `AE` `prenesenie daňovej povinnosti`, `K` delivery to another EU country, `G` export outside the EU, `O` outside the scope of DPH, `Z` zero rate. Set `DPH %` to `0` for every category except `S`. The card starts as `S` even at `0`, so pick the right code there. The details of the field explain every code in Slovak, on the card and on `Tovar`. |
| `Skladova_karta.Jednotka`, copied to `Tovar.Jednotka` | `H87` piece, `KGM` kilogram, `GRM` gram, `LTR` litre, `MLT` millilitre, `MTR` metre, `MTK` square metre, `MTQ` cubic metre, `HUR` hour, `DAY` day, `MON` month, `SET` set, `XPK` package, `XBX` box, `XCT` carton, `XPX` pallet, `C62` a unit without a code of its own. `Prevod_tovaru.Jednotka` keeps whatever the supplier wrote. |
| `DPH_zakazky.Kod_oslobodenia` | All 62 `VATEX-EU` codes of the [Peppol list](https://docs.peppol.eu/poacc/billing/3.0/codelist/vatex/). `VATEX-EU-AE` belongs to `AE`, `VATEX-EU-IC` to `K`, `VATEX-EU-G` to `G` and `VATEX-EU-O` to `O`, the others to `E`. The French codes are left out. The tax office lists the code for each paragraph of the VAT Act in [part III of its questions and answers, page 73](https://www.financnasprava.sk/_img/pfsedit/Dokumenty_PFS/Zverejnovanie_dok/Aktualne/DPH/2026/2026.12.30_009_DPH_2025_IM_FAQ_eFakt.pdf#page=73). |

**Nápoveda** below the form explains every one of these codes in Slovak. The guides check and fill in nothing.

| Target | Value or selection |
|---|---|
| Buyer | The `adresar` row selected in `Zakazka.Odberatel`. |
| Seller | The exact `adresar` row you select in `Zakazka.Dodavatel`. The connection uses the link directly and creates no seller row. |
| `einvoices.Number` | Always `Zakazka.C.Faktury`. It can stay empty on the draft. Fill it in on the order before issuing or sending. |
| `einvoices.Type code` | `Zakazka.Typ_dokladu`. |
| `einvoices.Issue date` | Always `Zakazka.Datum_vystavenia`. Change it on the order. When the order has no date, the invoice has none and cannot be issued. |
| `einvoices.Delivery date` | `Zakazka.Datum_dodania`. |
| `einvoices.Tax point date` | Optional `Zakazka.Datum_danovej_povinnosti`. When it is empty, it stays empty on the invoice too. The PDF then leaves `Daňová povinnosť` blank and does not put the delivery date there. |
| `einvoices.Order reference` | Optional `Zakazka.Obj`. When it is empty, it stays empty on the invoice too. |
| `einvoices.Sales order reference` | Optional `Zakazka.ObjObj`, our own order number. |
| `einvoices.Buyer reference` | Optional `Zakazka.Referencia_odberatela` (BT-10). |
| `einvoices.Note` | Optional `Zakazka.Poznamka` (BT-22). |
| `einvoices.Payment terms` | Optional `Zakazka.Platobne_podmienky` (BT-20). |
| `einvoices.Due date` | `Zakazka.Datum_splatnosti`. |
| `einvoices.Delivery note` | Optional `Zakazka.C.DL`. Corrections follow. Empty is allowed. |
| `einvoices.Delivery name`, `Delivery street`, `Delivery city`, `Delivery postal code`, `Delivery country` | Optional `Zakazka.Dodanie Nazov`, `Dodanie Ulica`, `Dodanie Mesto`, `Dodanie PSC`, `Dodanie Stat`. A correction in `Dodacia_adresa` follows without saving the order. Empty ones write no delivery address and block nothing. |
| `einvoices.Seller`, `einvoices.Buyer` | The two rows above. |
| `einvoices.Seller tax id` | The DIČ in `adresar.DIC` of the seller. Live until the invoice is issued, like the other details. The XML has no such field for the buyer. A Slovak buyer has the DIČ in `Buyer electronic address` with scheme `0245`. |
| `einvoices.Currency code` | `Zakazka.Mena`. All amounts of the invoice, its lines and tax rows are in it. |
| `einvoices.Line total`, `Tax exclusive total` | `Zakazka.Spolu bez DPH`. |
| `einvoices.Tax total` | `Zakazka.Spolu DPH`. |
| `einvoices.Tax inclusive total` | `Zakazka.Spolu s DPH`. |
| `einvoices.Prepaid amount` | Optional `Zakazka.Uhradena suma`. |
| `einvoices.Payable amount` | `Zakazka.Na uhradu`. |
| `einvoices.Discount total`, `Charge total`, `Rounding amount` | The connection leaves them alone. They are empty and you can type them on the draft. |
| `einvoice_accounts.Payment means` | Optional `Zakazka.Sposob_uhrady`. When it is empty, the printed invoice names no method either, also with an IBAN. The XML then has an account without a payment method, which the rules of the `eFaktúra` do not accept, so fill it in before you deliver the XML. |
| `einvoice_accounts.IBAN` | The connected account reads `Zakazka.Ucet_dodavatela` and is read-only, even when blank. Set `Ucet` on the seller’s `adresar` row before choosing the seller. Choosing a seller without an account clears the IBAN. Check any extra accounts separately. |
| `einvoice_accounts.Payment ID` | `Zakazka.VS`, the `variabilný symbol`. |
| `einvoice_accounts.Account name`, `Payment provider ID` | Optional `adresar.Nazov_uctu` (BT-85) and `adresar.BIC` (BT-86) of the seller. Neither field takes the bank’s display name from `adresar.Banka`, and no BIC is read out of the bank name. |
| `einvoice_accounts.Payment means text` | Left to you (BT-82). Type it on the draft, for example `Dobierka` beside the code `10`. The Typst forms print it instead of the word for the code. |
| `einvoice_references.Original invoice` | `Zakazka.Povodna_faktura`. Its number and issue date are copied with it (BT-25 and BT-26). Pick an invoice that has both already. An order without `Povodna_faktura` makes no row at all. |
| `einvoice_references.Purpose` | `advance` for an invoice (`380`, `388`, `389`, `393`), `change` for every other type. The XML has no place for it. |
| `Fakturacia` of this order | This profile’s `on_issue` posting sets `Stav` to `fv` and records the day you confirmed in `Datum`. The invoice keeps its chosen issue date. The separate manual mark for sending leaves the order at `fv`. |

#### E2. Lines and tax rows

Each goods line of the order makes one line of the invoice. Lines with the same rate and category share one tax row. The base and tax of that row come from `DPH_zakazky` with the same rate and category. A line without `Kategoria_DPH` has a tax row of its own with the rate only. Its category, base and tax stay empty until you pick the category on `Tovar`.

| Target | Value |
|---|---|
| `einvoice_vat.VAT rate` | `Tovar.DPH %`. Empty for category `O`, which has no rate in the `eFaktúra`. |
| `einvoice_vat.VAT category` | `Tovar.Kategoria_DPH`. |
| `einvoice_vat.Exemption reason code`, `Exemption reason` | `Kod_oslobodenia` (BT-121) and `Dovod_oslobodenia` (BT-120) of the same rate and category in `DPH_zakazky`, only for `E`, `AE`, `K`, `G` and `O`. For `S` and `Z` both stay empty, whatever the order has. |
| `einvoice_vat.Taxable amount` | `DPH_zakazky.Zaklad` of the same rate and category. |
| `einvoice_vat.Tax amount` | `DPH_zakazky.DPH` of the same rate and category. |
| `einvoice_lines.Line ID` | Suggests the next number on this invoice. |
| `einvoice_lines.Item` | `Tovar.Tovar`. |
| `einvoice_lines.Seller item ID` | `Tovar.Cislo_karty`, printed as `KOD`. |
| `einvoice_lines.EAN` | `Tovar.EAN`, which follows `Sk_Osnova` live. The XML carries it as the standard item identifier (BT-157) with scheme `0160`. When it is empty, it stays empty and the XML leaves the element out. The Typst templates print it under the item, the text forms do not show it. |
| `einvoice_lines.Origin country` | Optional `Tovar.Krajina_povodu` (BT-159). The Typst templates print it under the item, the text forms do not show it. |
| `einvoice_line_codes` | One row for each line. `Code` is `Tovar.Colny_kod` (BT-158) and `Scheme` is `TSP`, the Combined Nomenclature. Without a customs code both stay blank and the `eFaktúra` leaves the row out. The Typst templates print it under the item as `Colný kód`. |
| `einvoice_lines.Quantity` | `Tovar.PocetMJ`. |
| `einvoice_lines.Unit` | `Tovar.Jednotka`, which copies the unit of the card. When it is empty, the unit is missing in the PDF and XML too. |
| `einvoice_lines.Unit price` | `Tovar.JPC` before DPH. |
| `einvoice_lines.Price base quantity` | Suggests 1, because `JPC` is the price of one unit. You can change it on the line. Do not clear it on a line with a unit. The XML would then carry an empty quantity and be refused. |
| `einvoice_lines.Line amount` | `Tovar.PC`, the net price of the whole line. |
| `einvoice_lines.VAT row` | The tax row of this rate and category. |
| `einvoice_line_properties` | Three rows for each line (BG-32). `Name` (BT-160) is `Šarža`, `Expirácia` or `Balenie` and `Value` (BT-161) comes from `Tovar.Sarza`, `Tovar.Expiracia` or `Tovar.Balenie`. Without a value both stay blank and the row is left out of the `eFaktúra`. |

The sales profile calculates the amounts. The shared invoice tables store the values the connection supplies. You can override the suggested price (`JPC`), VAT rate (`DPH %`), VAT category (`Kategoria_DPH`) and unit (`Jednotka`) on `Tovar`. The invoice follows those values. The totals for discounts, charges and rounding are empty and open on the draft. **A number typed there changes no other amount**, and the net total, tax and amount to pay stay locked to the order. If you add a discount, freight or rounding rule to your sales profile, update the connection to supply all affected amounts together.

**Prepayments on an order.** Enter the amount already paid in `Zakazka.Uhradena suma` (in `Mena`) and the proforma number in `Cislo predfaktury` (text). Both are optional. The number of the proforma stays on the order. The draft takes the paid amount and asks for the rest, and from `os` the customer owes only the rest. With 369.00 EUR gross and 100.00 EUR paid, `Na uhradu`, the invoice and `Evidencia_vydanych_faktur.Spolu` show 269.00 EUR. The connection records no payment. Do not enter the same 100.00 EUR in `Uhrady` against this invoice, or it is deducted twice.

- If the payment only reduces the balance, enter it in `Uhradena suma`. The draft shows it as `einvoices.Prepaid amount` and the gross less that payment as `Payable amount`. See [Peppol BR-CO-16](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-CO-16/).
- If an earlier tax invoice covered the advance, deduct it on a separate line with quantity −1 at the original VAT rate. Pick that tax invoice in `Zakazka.Povodna_faktura`. A proforma number alone cannot identify that tax invoice. Leave this advance out of `Uhradena suma`. See [Financial Administration FAQ, part II, example 38, page 64](https://www.financnasprava.sk/_img/pfsedit/Dokumenty_PFS/Zverejnovanie_dok/Aktualne/DPH/2026/2026.12.30_009_DPH_2025_IM_FAQ_eFakt.pdf#page=64).

**Fields left to you.** The order connection leaves `Payment means text`, `VAT currency code` and `VAT in EUR` empty and omits the carrier. The driver, SPZ and OP number are written by hand on the `dodací list`. When deciding how to deliver the invoice, consider the place of supply, any Slovak establishment of a foreign firm and any exemption. Check the actual sale against [the 1 January 2027 text of § 85o(1) to (3)](https://static.slov-lex.sk/pdf/SK/ZZ/2004/222/ZZ_2004_222_20270101.pdf). The tax office confirms it in its [questions and answers of 30 December 2026](https://www.financnasprava.sk/_img/pfsedit/Dokumenty_PFS/Zverejnovanie_dok/Aktualne/DPH/2026/2026.12.30_009_DPH_2025_IM_FAQ_eFakt.pdf): example 4 on page 7 for private people, example 16 on page 10 for customers abroad, example 62 on page 25 for the second phase expected on 1 July 2030. Revisit the scope before that date. A zero rate alone cannot tell an exemption, an export and `prenesenie daňovej povinnosti` apart, so pick `Kategoria_DPH` on each goods line. The program does not check whether the category fits the sale (#94).

#### E3. From the open invoice to a closed order

- Change the order or the goods and save. The number and all three dates on the open invoice follow the order. Review the saved date and amounts again after any change.
- Previewing and downloading files leave the invoice open. Confirming issuance locks the reviewed data, records `fv` and archives the available files. An absent format can later be generated from those locked data if a suitable template or mapping becomes available. The archive stays unchanged.
- Deliver the invoice yourself. The separate **Označiť ako odoslanú** action records the user and time. For older provider submissions check **História doručenia a staršie PDF** before considering another delivery.
- For a custom connection, `on_issue` is optional. Without it, confirming issue preserves the posting’s status and date even if `on_seal` is set. The separate `seal_source` setting controls whether to seal the order. If a configured posting fails, the invoice remains open and nothing is archived.
- Keep corrections, `dobropis` and payments separate. A replacement sale after closing needs a new order. Decide yourself whether returned goods go back to stock. A `dobropis` (381) and a corrected invoice (384) are written separately from the original order (#85), for example as a new order with that `Typ_dokladu`. Pick the original invoice in `Povodna_faktura` on that order. Do not click **Vydať tovar** on a `dobropis`, because it would deduct the goods again. On a copied draft, changing the quantity leaves the copied amounts in place. Supply the corrected line amounts, VAT bases and tax, invoice totals and amount payable before you send it.

### E4. The printed forms

`faktura.txt`, `faktura_eu.txt` and `faktura_eu2.txt` read the same fields from the `eFaktúra` tables as the XML mappings. The supplied year blueprint contains no forms. Import the ones you need as described above. A copied or exported year keeps its attached forms.

- **Parties and delivery.** Each party’s electronic address appears beside its scheme. For scheme `0245` the address represents the Slovak DIČ. The templates take both values from the invoice without looking up a separate tax number. The seller, buyer and delivery address each have their own country. The delivery date and the handwritten receipt date on `faktura_eu2.txt` are separate.
- **Payment.** Each payment row prints its method code, `Payment ID` (the order’s VS), IBAN, provider ID and account name together. Payment terms and the payee name come from the invoice. The layouts omit payment card and direct debit details, technical XML identifiers and attachments.
- **Goods.** Each row includes the seller’s item code, quantity, unit, net price, its base quantity (`Na MJ`), VAT category and rate, and the net line amount. A property prints with its own name, so missing or reordered properties cannot shift a batch into an expiry field. Each item can also have a description and a line note.
- **Totals.** Each VAT row shows the category, rate, base, tax and any exemption code and reason. The totals include discounts, charges, prepayments and rounding. `K uhrade` comes directly from `Payable amount`. Later payments leave the issued amount unchanged.
- **`Dodací list`.** `Objednavka` joins `ObjObj` and `Obj` with a slash. `MJ` is the code in `Tovar.Jednotka`, for example `H87`. `SPZ`, `Vodic`, `Prevzal` and `c.OP` are printed empty and filled in by hand on the paper. The country of the customer and of the delivery address are printed, which helps to prove a delivery to another EU country.
- **Typst templates.** `invoice.typ`, `proforma.typ` and `delivery_note.typ` read only columns of the invoice tables that the XML carries too, see [below](#what-the-typst-templates-print).
- **Defaults.** An empty payment method, unit or electronic address stays empty in the PDF and XML. The XML mapping adds no text to an empty field either, not even the self-billing note.
- Labels use ASCII. Values keep any accents. Expect dates like `2027-01-22`, amounts like `150.00` and countries like `CZ`. Empty values without a default leave spaces. The layouts target 77 characters per line, with 69 for an item name and 35 for the right address block. Widths are minimums, so review long values in the PDF. A4 portrait uses 10 pt. A blank source line starts a new output line.
- The PDF uses the page set in **4. PDF (voliteľné)**. Without that step the margins are 25 mm at the top and left, 20 mm at the bottom and 15 mm on the right.

**Rules for editing the text.** A name with a dot needs quotes, for example `Zakazka."C.DL"`. `:12` after a name is the smallest width. `{{ #items }}` to `{{ /items }}` repeats for each line, `{{ #properties }}` inside it for each property of that line, `{{ #rates }}` for each tax row and `{{ #accounts }}` for each account. The text has no conditions and no calculations. To use a changed file, select the form in **Dokumenty → Šablóny**, then choose **Upraviť → Importovať textový súbor → Aktualizovať šablónu**. It stays attached and keeps its page. A list can move to another table only after **Odpojiť šablónu**. A column that a form uses can be renamed, but it cannot be removed before **Odpojiť šablónu**. In a changed text use the new name.

#### What the Typst templates print

The forms have labels and no sentences of their own. Neither the reverse charge nor an exempt sale, self-billing or a seller who does not pay VAT is explained unless the invoice says it. `predfaktúra` and `dodací list` add nothing either. The empty place for visible defects on `dodací list` stays, because a person fills it in. So does its signed foot. [§ 43(5)(c) of the VAT Act](https://static.slov-lex.sk/pdf/SK/ZZ/2004/222/ZZ_2004_222_20270101.pdf) asks for the place, the day, the vehicle and the driver when goods leave for another EU country.

An empty column stays blank on the paper. What an invoice should have is named above the preview in one warning, which is never printed.

`invoice.typ` prints every value that the `eFaktúra` carries. It leaves out only schemes and their versions, the currency codes (each amount has its own currency), `Line total`, `Discount total` and `Charge total` (sums of what is printed), `Line ID`, and the content and format of an attached file. A few values are printed only when they tell something: countries once one of them is abroad, a VAT category other than `S`, a price base other than 1, a prepayment or rounding other than zero, and the code of a payment as its word. `proforma.typ` prints the same without the VAT totals, `Tax point date`, `Delivery note` and the original invoice. `delivery_note.typ` leaves out prices, payments, attachments, the billing period and `Note`. `test_invoice_parity.py` holds these lists, so a new column of the XML fails there until it is printed.

| On the paper | Column and what happens without it |
|---|---|
| `DIČ` of the seller | `Seller tax id`. When it is empty, `Seller electronic address` if its scheme is `0245`. |
| `DIČ` of the buyer | `Buyer electronic address`, only if its scheme is `0245`. |
| `el. adresa` | `Seller electronic address` and `Buyer electronic address` with the scheme in front, for example `9914:ATU12345678`. Left out when the same number is already printed as `DIČ`. |
| Title of the invoice | `Type code` in words, for example `FAKTÚRA` for `380` and `388`. An unknown code is printed as it is. Without a code only `č.:` and the number stand there. The warning names `typ dokladu` in both cases. |
| `Daňová povinnosť` | Only `Tax point date`. |
| `Dátum dodania` | Only `Delivery date`. The invoice leaves the label out when it is empty. |
| `spôsob úhrady` | `Payment means text` of each account exactly as it is written. Without it a word for the code in `Payment means`, and the code itself when there is no word, for example `1`. The same method is printed once. An IBAN alone does not mean a transfer. |
| Beside the delivery address | `Buyer contact`, `Buyer telephone` and `Buyer email`. |
| `ID miesta dodania` | `Delivery location ID`. |
| `Referencia odberateľa`, `Zmluva`, `Projekt`, `Fakturovaný objekt`, `Príjemka`, `Verejné obstarávanie`, `Obdobie` | `Buyer reference`, `Contract reference`, `Project reference`, an attachment with the code `130`, `Receipt reference`, `Tender reference` and the billing period, below the order number. The `dodací list` has no `Fakturovaný objekt` and no `Obdobie` there. |
| `e-mail` | `Seller email` and `Buyer email`. A long one gets its own line, so that it never breaks in two. |
| Reason for a row without DPH | `Exemption reason code` and `Exemption reason` with a colon between them, or the one that is filled in. When both are missing for `E`, `AE`, `K`, `G` or `O`, nothing is printed and the warning names `dôvod oslobodenia od DPH`. |
| `Platobné podmienky` | `Payment terms`, on the invoice and the `predfaktúra`. |
| `Prílohy` | `File name` of each attachment with its `Document ID`, `Description` and `URI` in brackets, on the invoice and the `predfaktúra`. Without a file name the next filled value stands in front. A project (`50`) and an invoiced object (`130`) are no attachments and stand with the references. |
| Lines of the note | `Note` keeps the lines it was written in. A note longer than 20 lines flows over the next pages. |
| `č.účtu-IBAN`, `VS`, `BIC`, `účet` | `IBAN`, `Payment ID`, `Payment provider ID` and `Account name` of the same account. Each account prints its own. The `VS` of a single account stands only beside the number of the invoice. |
| `mandát`, `účet platiteľa`, `ID príjemcu inkasa` | Direct debit, from `Mandate reference`, `Debited account` and `SEPA creditor ID`. |
| `karta`, `typ karty`, `držiteľ karty` | Card payment, from `Card last 4 to 6 digits`, `Card network ID` and `Card holder`. |
| `Príjemca platby`, `IČO príjemcu`, `ID príjemcu` | `Payee name`, `Payee registration ID` and `Payee identifier`. |
| `Zľava`, `Príplatok` | `Reason code`, `Reason`, `Percent` and `Base amount` before the amount, for example `Zľava, 95: vernostná, 5% z 100.00: -5.00`. |
| `DPH %` of an item | `VAT rate`, with `VAT category` behind it unless it is `S`, for example `0 AE`. |
| `Spolu` of an item | `Line amount`. Without one on any item the column is not there. |
| `Šarža`, `EXP` | `Value` of the first property of the item named `Šarža` and of the first one named `Expirácia`. |
| `MJ` | `Unit` in words, for example `KS` for `H87`. A code without a word is printed as it is. |
| Lines under an item | Every other row of `einvoice_line_properties` as `Name: Value`, for example `Balenie: 2 ks`. This includes a second `Šarža` and a property of any other name. `Description`, `EAN`, the customs code, `Origin country`, `Buyer item ID` (`Kód odberateľa`), `Order line reference` (`Riadok objednávky`), the period of the item and `Line note` stand there too, short ones beside each other. |
| `K faktúre č.` | `Original invoice number` and `Original issue date` of each reference. An advance has the same label, because the XML does not carry `Purpose`. |
| `DODACÍ LIST č.` | Only `Delivery note`. The number of the invoice stands beside it as `Faktúra č.` and never replaces it. Without `Delivery note` the warning names `číslo dodacieho listu`. |

No constant symbol is printed, because the tables have no column for it. For an empty draft `invoice.typ` warns:

`Chýbajú údaje: číslo faktúry, názov predávajúceho, názov kupujúceho, dátum vyhotovenia, dátum splatnosti, základ DPH spolu, DPH spolu, suma na úhradu, položky faktúry, rozpis DPH, adresa predávajúceho, adresa kupujúceho, IČ DPH predávajúceho, dátum dodania, typ dokladu`

### F. Incoming bills

**`Príjem tovaru`** reads shared `received_invoices` where `Type code` = `380`. Receiving the invoice and taking its values into a year are two steps. Nothing is written into a year until you click. Later changes do not flow in by themselves and nothing is written into the books. There are two ways.

| Where | What it does |
|---|---|
| **Vytvoriť všetko, čo chýba** on the page of the invoice | Switched off for now. When it is on, it writes what is certain and asks nothing. The rest waits, see [Tick off a received invoice](#tick-off-a-received-invoice). Records that are there already are only linked, never changed. |
| **Prepojené tabuľky → Kontrola** | Shows every value and every question of one invoice. **Povoliť** writes all of it together, or nothing while an answer is missing. Use it to review the quantity and unit price, pick another product or compare the supplier. What you leave out here counts as **Netreba**. |

Use `Delivery date` if present, otherwise `Tax point date`, then `Issue date`. This date tells the year and is the date used below. A January arrival with December delivery belongs in December. For a closed year the program names the next open one. If the date does not fit the chosen year, the program creates nothing by itself, but you can still enter the invoice here. It never takes an invoice that another year already has. The same invoice can arrive twice, then both wait for you. A second `Prijata_faktura` with the same `eFaktura` is refused, also when entered by hand. None of these makes a manually entered bill number unique.

#### F1. The supplier

Any one of these values finds the supplier in `adresar` and the company in the company directory. An empty value is ignored. If two values point to different firms, or one fits and another one is different, you choose.

| Incoming value | Condition | `adresar` match | Directory lookup |
|---|---|---|---|
| `Seller electronic address` | `Seller electronic address scheme` = `0245` | `DIC` | `tax_id` |
| `Seller registration id` | `Seller country` = `SK` | `ICO` | `registration_number` |
| `received_seller_tax_ids.Tax ID` | `Tax scheme` = `VAT` | `IC DPH` | `vat_id` |

The conditions keep foreign numbers from matching Slovak ones. If the bill is already in `Prijata_faktura`, its `Dodavatel` is the supplier and the numbers are not compared.

In `sklad_a_predaj2`, the `Príjem tovaru` connection looks up an existing company for `adresar.Firma`. If no company matches, add it to the directory first. The connection can create an `adresar` row and supply `Ucet` from the bill and `tel.` from `Seller telephone`. Enter `Kontakt` separately. If the bill has several different accounts, enter `Ucet` yourself. It also stays empty when iPoštár warns about the account and no person has confirmed it yet.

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

**When the supplier already deducted a payment**, use the supplied `Payable amount` as the starting debt. For example, with 123.00 EUR gross and 20.00 EUR prepaid, `Na uhradu` and `Evidencia_prijatych_faktur.Spolu` start at 103.00 EUR. Entering the same 20.00 EUR in `Uhrady.Suma` against this bill would deduct it twice. The original `received_invoices` keeps the paid and rounding amounts. Earlier invoice numbers are in `received_references`. The connection processes type `380` only. Handle a separate advance tax invoice (`388`) outside this stock receipt and skip settlement lines when receiving goods.

#### F3. Goods, only if you want them in stock

For each line of the received invoice, link an earlier `Prijem`, create a receipt, or mark the line with **Netreba**. Look whether you already entered the goods before you create stock. Marking a courier charge skips stock only and can be taken back. For an existing receipt the program finds its card and product. The connection suggests the line’s rate for category `S` regardless of the supplier’s country. Check `DPH %` on the card before selling, especially for goods from abroad.

| Target | Source or question |
|---|---|
| `Sk_Osnova.C.Tovaru` | The next number |
| `Sk_Osnova.Tovar` | `received_lines.Item` |
| `Skladova_karta.C.Tovaru` | The product above |
| `Skladova_karta.Dodavatel` | The supplier from F1 |
| `Skladova_karta.DPH %` | Required, the rate for resale. For `VAT category` = `S` the initial value is `received_lines.VAT rate`. Otherwise enter your rate. |
| `Skladova_karta.C.Karty` | The next number |
| `Skladova_karta.Datum` | The date described above |
| `Prijem.Riadok_faktury` | Points to the line of the received invoice |
| `Prijem.Karta` | The card above |
| `Prijem.Pocet_MJ` | In `sklad_a_predaj2`, copy `received_lines.Quantity` directly. |
| `Prijem.Cena` | In `sklad_a_predaj2`, copy `received_lines.Unit price` directly. |
| `Prijem.Datum` | The date described above |

**Check the unit and price in `sklad_a_predaj2`.** Two boxes at 30.00 EUR per box enter stock as two units at 30.00 EUR each. The connection copies both numbers as supplied. It does not convert boxes into pieces, adjust for `Price base quantity` or allocate separate discounts and charges. The existing `Prijem.Spolu` formula multiplies the copied quantity by the copied price. If the supplier quotes a price per 100 units or the stock cost needs a discount, enter the correct receipt manually and link it to the invoice line.

`Prevod_tovaru` matches the supplier, the supplier’s code (`Seller item ID`, otherwise `Item`), the invoice unit and the pack size. In **Kontrola**, leave **Kusov v balení** blank if the size is unknown. A blank matches only a blank. For the same code and unit, a box of 50 and a box of 100 each have their own mapping. Enter the size when known. Neither the invoice quantity nor the price base tells the program how many pieces are in a box.

On a match, the new stock card uses the saved `Tovar` and the receipt takes its product from that card. Otherwise pick or create a product in **Kontrola**. **Povoliť** saves the choice. The pack size only identifies the product. Existing years keep their saved connection.

**New goods.** Goods that nobody has used for this supplier yet become a new product in `Sk_Osnova`. The page says so before you click. If you have the product under another name, create that line by hand with your product, or pick it in **Kontrola**, which also remembers it. If the name is exactly the same, the line waits by itself.

Enter the sale price `PC`, `Sarza`, `Expiracia`, `Balenie` and `V/P_cislo` by hand. The program does not convert currencies, so enter a bill in another currency by hand in EUR. It does not compare the bill with your order or enter the payment. A supplier `dobropis` (381) stays in the shared inbox and is not taken over here. Enter and link it by hand.

### G. Debts and payments

Import the warehouse eFaktúra preset first, then the yearly blueprint together with its connections. Importing them does not transfer historical balances or payments from the earlier combined register.

| Register | Created by | Original invoice | Payment link |
|---|---|---|---|
| `Evidencia_vydanych_faktur` | `Faktúra zo Zákazky` creates the invoice and its register row together. | `einvoices` | `Vydana_faktura` |
| `Evidencia_prijatych_faktur` | `Evidencia prijatých faktúr` follows a `Prijata_faktura` linked to an ordinary supplier invoice (type `380`). | `received_invoices` | `Prijata_faktura` |

Both registers display the original number, issue date, due date and payable amount as `Spolu`. The invoice link identifies the record even when two invoices have the same number. A paper bill, a credit note or a self-billed invoice stays outside this register. Linking a credit note by hand does not increase the supplier balance. Use EUR invoices for these balances.

1. Open the register row for the buyer or supplier. Add a child record in `Uhrady`. Check the invoice link and change today’s date to the payment date if needed.
2. Enter the amount in `Suma`. Use a positive amount for a payment in either direction and a negative amount for a refund. Keep a separate row for each payment. Entering the same payment twice counts it twice.
3. Check `Uhradene` and `Zostava` against the bank statement. If you edit a payment directly, keep only the intended invoice link. Filling both links applies the full amount to both invoices.

The order supplies the same `Na uhradu` to the outgoing invoice and, from `os`, to `Spolu`. A `dobropis` (381, 396) and the documents that the buyer writes for the seller (389, 527, 261) get no `Spolu`, because nobody owes us that amount. An order in another currency gets none either, because `Uhradene` and `Uhrady.Suma` count only EUR. The supplier’s original `Payable amount` already excludes prepayments. The `Uhradene` ledger starts at 0.00 EUR and adds each linked payment or refund once. Both registers calculate `Zostava` as `Spolu` minus `Uhradene`. An invoice without a total shows no remaining amount. Editing or deleting a payment updates the balance and leaves the invoice itself unchanged.

Closing an invoice keeps its balance available for later payments. Removing an unpaid draft removes its register entry. A payment or refund linked to the register blocks removal, even after a full refund. A separate credit note does not settle the original automatically.

### H. New records and Duplicate

A new record starts with some values already filled in. A number goes up by one and keeps its width, for example `2027/009` → `2027/010`. You can change every one of them.

| Open a new record | What is filled in |
|---|---|
| Next `Skladova_karta` | `C.Karty` goes up by one. |
| `Prijem` opened from a card | `Datum` of the card. |
| Next `Zakazka` | `C.Zakazky` becomes the previous `C.Zakazky` plus one. The new order leaves `C.Faktury`, `C.DL`, `Uhradena suma`, `Cislo predfaktury`, `Povodna_faktura`, `Datum_dodania`, `Datum_vystavenia`, `Datum_splatnosti`, `Datum_danovej_povinnosti`, `Prijata_eFaktura` and `Odoslana_eFaktura` empty. `VS` follows the new number once the delivery date is there. |

A new order counts from the record it was opened from, **Duplikovať** from the last order. The program does not reserve a number, so two people can get the same one.

**Duplikovať** copies the order and its `Tovar` lines, including manually agreed prices. Each DPH rate is there once and calculated from the copied lines. Its `Kod_oslobodenia` and `Dovod_oslobodenia` start empty, so enter them again. `Referencia_odberatela`, `Poznamka` and `Platobne_podmienky` are copied like `Obj`, so check them. Changing the quantity or removing a line on the copy affects only the copy. Payments, stock movements, the `Fakturacia` row, shipments and the invoice are left behind. The copy starts at `e`. With order 1508 open and last order 1720, **`C.Zakazky` becomes 1721 and `C.Faktury` stays empty**. Enter the invoice number yourself before issuing. If the last record has no usable number, type the order number yourself.

**Obnoviť z verzie** with **Obnoviť aj položky** asks only about the `Tovar` lines that were added or deleted since. The DPH rates follow the lines you choose, each rate once. A rate that you typed into `DPH_zakazky` yourself is asked about too.

**Deleting an order** also lists only what you can delete first, such as its `Tovar` lines. A DPH rate disappears with the last line that uses it.

A copied line shows the date of the new order because `Tovar.Datum_dodania` follows the order.

### I. Examples and limits

These trials used earlier blueprints, where `v` and `k` followed the dates. The rules above replace those states. The first three rows come from a full run of an earlier blueprint in a new database on 28 December 2026. No `eFaktúra` was really sent, the acceptance was written into the test database. The other rows come from trials with earlier versions.

| Area | What was tried and its limits |
|---|---|
| The whole workflow | A Slovak company, a private person and a Czech company each bought two chairs. Before the number and all three dates there was no invoice and no debt. After them there was one invoice and 369.00 EUR owed. Payments of 200.00 and 169.00 brought it to 0.00. Dates, goods, a second rate, the customer and the number were changed on the order, and the invoice and debt followed each time. |
| The printed forms | An order for 432.00 EUR with two rates, 300.00 + 69.00 and 60.00 + 3.00, and a Czech order for 300.00 EUR at 0 %. Every line of `faktura.txt`, `faktura_eu.txt` and `dodaci_list.txt` that the program printed was compared with a page written by hand. |
| Only PDF | The invoices of the Slovak company, the private person and the Czech company were each issued only as PDF, without a connected postman. Each order ended as **Vystavená papierová faktúra** and kept its debt. It was refused after the order had changed in the meantime, for an invoice that was already sent, without a customer and at 0 % without a reason. |
| Warehouse and invoices | The trial covered a change of card, going straight to `v` and a refused `k` without delivery. An order with two rates gave 125.00 + 28.75 and 29.70 + 1.49, together 184.94 on the order and on the `eFaktúra`. |
| Tax changes | Edits agreed to the cent. In early trials the program stopped when a rate changed to zero on a paid order and when a second rate was added at `k`. A later version of the program corrected how goods are saved. Check both once in your trial year. |
| Incoming bills | Supplier DPH amounts of 34.84 and 2.00 stayed after saving again, despite suggestions of 34.85 and 2.01. Two goods lines went into stock. A new Slovak and a new Austrian supplier came into the directory and `adresar` from their bills. The page that ticks off an invoice was tried on 29 December on a copy with 78 received invoices. Amounts, dates, DPH, debts and suppliers were right. |
| Delivery address | The `eFaktúra` kept the buyer in Nitra and delivered to Stavba 5, 01001 Žilina, SK. Orders still held a copy then. After the address was rewritten, orders at `e`, `k` and `fs` kept the old street. Refreshing changed `e` and `k` with the invoice and was refused on a closed order. The live address has not been tried yet, see J. Duplicate copies the address. A used address cannot be deleted, an unused one can. |
| Payments | The earlier trial allowed cancellation after a payment. The current registers keep the payment history and block cancellation. A payment entered twice counts twice. No balance proves that the invoice was sent. |
| Books and bank | Two invoices made no entry in the books. Accounts, periods and entry templates have to be set up separately. How invoices enter the books remains open. Bank statements cannot be matched with `Uhrady` yet. |
| Dates on the order | At `k` the invoice had the right three dates and 369.00. Moving the delivery date by a day at `k` changed the line and the invoice, and left the stock alone. |
| Year change | Copying the year carries definitions and default rules. Reopen remaining stock by hand with its sales rate, batch and expiry. Balances stay in the shared register. A December bill of 369.00 EUR with 120.00 EUR paid leaves 249.00 EUR for January. Paying it there gives 0.00 EUR in both years. Closing a period blocks receipts and issues in that period. Payments can still be recorded. |
| Missing dates | An unpaid order with all three dates and a number reaches `k`. Clearing the due date returns it to `v` and removes the invoice and the debt. A cancelled order stays cancelled when a date moves. |
| Shared `Sk_Osnova` | A product created while receiving in 2018 was there in 2017. Each year kept its own 10 pieces of it. The second bill of the same supplier recognised the product in the same year only, because `Prevod_tovaru` is still local. |
| Several years | Each year has its own orders, the invoices are searched together. Nothing stops the same order or bill number in two years, so check numbers across years. The `eFaktúra` refuses the same seller and number twice. |
| Large jobs | Do not count on deleting an imported year to start again, use a new database. Imported orders stay without calculated state, DPH, debt and invoice until every order and goods line is saved again. See **Orders from a CSV file** above. Unlocking an order does not refresh its invoice, saving it does. Removing a connection leaves the rows it made as ordinary rows. |

**Settled, and changed only when you ask for it.** No production tied to an order, no stock totals on `Sk_Osnova`, no second receipt on a card, no second purchase price on `Vydaj`, no monthly combined invoice, no `fs` by hand, no separate cancellation switch, no automatic sending and no automatic return to stock. DPH stays per rate with three totals on the order. The supplier’s amounts are never replaced with our own rounding. Only you approve an incoming bill. The program creates only what is certain, and what it finds it links without changing it.

**Left for later.** Old columns with an unclear meaning, transport prices and a zero rate on a domestic sale wait for real examples. The price charged to the customer for freight stays separate from the courier’s bill. Several shipments of one order are several rows in `Vydaj`.

Advances are wanted, but the amounts and timing are not decided. There are no reminders, overdue checks, stocktake, orders to suppliers or price lists yet. A visible discount on a sale, exchange rates and debts in another currency are open too. Changing `JPC` lowers the net price without showing a discount.

### J. Before using a new year

In a disposable copy, run these checks for each blueprint before issuing anything.

- **Order dates.** Save a new order with no delivery date and check for `e`. Check that a draft exists and its register row has no amount. Enter the delivery date and check that the order stays at `e`. Click **Vydať tovar** to reach `os` without any billing dates, then check the amount in the register. Duplicate the order and check that `C.Faktury` and all three dates are empty.
- **Last piece.** Receive one piece and put it on two orders. The card should still show one piece. Issue it once, then try another issue. The second must fail. Delete the first issue and check that the card shows one again.
- **Split delivery.** Receive six pieces and issue four. Check that two remain. Edit the issue to two, then delete it. The balance should return to four, then six. Change the delivery date and cancel the order. Neither action should create an issue or change stock.
- **Invoice with a partial delivery.** On a card with five pieces, order five and write a `Vydaj` for four linked to the order. **Vydať tovar** must be refused. Write a `Vydaj` for the last one and click again. The order must reach `os` with a stock balance of zero and no further `Vydaj`. Then close it with **Označiť ako vystavenú**.
- **Missing seller.** Save a `Zakazka` with a buyer, invoice number and delivery date. Leave `Dodavatel` empty and enter EUR in `Mena`. Dispatch and adding the issue and due dates should work. Issuing the invoice should be refused.
- **Invoice amounts.** Save two pieces at 10.00 EUR and 23 % DPH. Check the draft for 20.00 EUR on the line, 4.60 EUR DPH and 24.60 EUR payable. Change the quantity on `Tovar` to three. Check the same draft for 30.00 EUR, 6.90 EUR and 36.90 EUR respectively.
- **Prepayment.** On that order enter 10.00 EUR in `Uhradena suma`. Check the draft for 36.90 EUR with DPH, 10.00 EUR prepaid and 26.90 EUR payable. Clear it and check that the prepaid amount is empty and 36.90 EUR is payable again.
- **Codes from the order.** Save an order without `Typ_dokladu`. It must be refused. Leave `Sposob_uhrady`, `Datum_danovej_povinnosti` and `Jednotka` empty, clear `Kategoria_DPH` and check that they are empty on the draft too. Fill them in and check that the draft follows. Try a `381` and check that its register row has no amount after dispatch.
- **Guides.** Open **Nápoveda** on `Typ_dokladu`, `Sposob_uhrady`, `Jednotka` and `Kod_oslobodenia`. Each should explain all its codes. On `Balenie` of a card it says what to enter. Type `ks` in `Jednotka` on a card. It must be refused.
- **Reason for a zero rate.** On an order with one `AE` line enter `Kod_oslobodenia` and `Dovod_oslobodenia` in `DPH_zakazky`. Check that the tax row of the draft has both and that they are locked there. Change the quantity on `Tovar` and check that they are still there. Change the category to `K` and check that both are empty again.
- **Original invoice.** Save an ordinary order and check that its draft has no row in `einvoice_references`. Pick an issued invoice in `Povodna_faktura` and check for one row with its number and date. Pick another one, then clear the field and check that the row is gone. Do it again and cancel the order. Cancelling must not be refused.
- **Customs code and origin.** Fill in `Colny_kod` and `Krajina_povodu` on one of two products of an order. Check that only that line has them in the XML. The other line must have no `CommodityClassification`.
- **Account name and BIC.** Fill in `Nazov_uctu` and `BIC` of your firm and check both on open drafts. Clear them and check that the XML leaves them out.
- **EAN.** Fill in `EAN` and `SUKL_kod` on a product and put its card on two open orders. Check that both drafts carry the EAN and that the ŠÚKL code is nowhere on them. Issue one invoice, then correct the EAN on `Sk_Osnova`. The issued invoice should keep the old number and the other draft should show the new one. Clear the EAN and check that the draft and its XML have none.
- **Category from the card.** Create a card and check that `Kategoria_DPH` is `S`. Change it to `AE` and add the card to an order. Check for `AE` on `Tovar`, pick `K` there and check that the draft has `K` while the card keeps `AE`.
- **Two categories at one rate.** Add two lines at 0 %, one with `AE` and one with `K`. Check for two rows in `DPH_zakazky` and two tax rows on the draft, each with its own base. Give both the same category and check for one row. Clear both categories and check that the order total stays the same.
- **One save.** Prepare your firm in `adresar` with EUR and an IBAN. On the same order, choose it in `Dodavatel` and save the missing dates together. Check that the draft links the exact seller row and the correct buyer. Verify the seller’s name, town, country, VAT number, electronic address and IBAN. No edit in `Fakturacia` should be needed.
- **Existing seller.** On a second order select the same seller. Check that both drafts use the same seller row. If two rows have the same `Firma`, verify that the draft uses the row you selected and its IBAN.
- **Change the seller.** On the first completed order, change `Zakazka.Dodavatel` to another EUR firm and back. After each save, check the seller and IBAN on the same draft. Try a firm without an account and check that the IBAN clears. The buyer, invoice lines, debt and second draft should stay unchanged. Clearing `Dodavatel` should be refused, because the order would lose its currency.
- **Order in another currency.** Create an order, pick your firm and check for EUR in `Mena`. Change it to CZK and save. Add goods and check that `JPC` is empty. Type 250.00 and check that the line, DPH, totals and the draft are in CZK. `JNC` and `NC` should stay in EUR. Click **Vydať tovar** and check that `Vydaj.Cena` and `Spolu` in the register are empty. Changing `Mena` back must be refused.
- **Locked draft.** Open the draft of an order without `C.Faktury` and `Datum_vystavenia`. Both fields should be empty, locked and marked **Z tabuľky Zakazka**. Fill them in on the order and check the draft, then clear the date and check that it is empty and locked again. Change the buyer’s street in `adresar` and check that the draft shows the new one. After issuing, change it once more and check that the invoice keeps the old one.
- **Delivery address.** Pick the same `Dodacia_adresa` on two open orders and correct its street. Check that both orders and both drafts show the new street without saving the orders. Issue one invoice and correct the street again. The issued invoice and its order should keep the street, the other order and its draft should show the new one.

1. Enter a sample order and check the number, company and dates. Confirm that the total in the order list matches the lines.
2. Check `Vydaj`, a date correction and cancellation against the stock card. Duplicate a mixed rate order and check each tax amount once.
3. In a copy of the database, compare XML and each attached PDF layout on one trial invoice. Check the addresses and schemes, two payment rows with different IBANs and references, units, properties, VAT reasons and totals. Mark it as issued and confirm the order reaches `fv`. Check that you can no longer change `Zakazka.Dodavatel`. Print one `dodací list`. Never send a trial invoice to a customer.
4. Record a partial payment and compare the number, company and balance in each register. Confirm that the other register stays unchanged. Check both years when paying a December invoice in January.
5. Keep the yearly files and the four texts together. The year in the variable symbol follows the delivery date, nothing has to be changed for a new year.

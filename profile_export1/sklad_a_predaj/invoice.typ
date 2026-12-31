// The invoice as it was issued, read only from the eFaktura tables.
// Attach einvoice_references via Invoice. Original invoice points to the earlier document.
#let kompress_fields = (
  "einvoices.Number",
  "einvoices.Type code",
  "einvoices.Issue date",
  "einvoices.Tax point date",
  "einvoices.Delivery date",
  "einvoices.Due date",
  "einvoices.Order reference",
  "einvoices.Delivery note",
  "einvoices.Note",
  "einvoices.Seller name",
  "einvoices.Seller street",
  "einvoices.Seller postal code",
  "einvoices.Seller city",
  "einvoices.Seller country",
  "einvoices.Seller registration id",
  "einvoices.Seller vat id",
  "einvoices.Seller legal information",
  "einvoices.Seller telephone",
  "einvoices.Seller contact",
  "einvoices.Seller.DIC",
  "einvoices.Seller.Banka",
  "einvoices.Buyer name",
  "einvoices.Buyer street",
  "einvoices.Buyer postal code",
  "einvoices.Buyer city",
  "einvoices.Buyer country",
  "einvoices.Buyer registration id",
  "einvoices.Buyer vat id",
  "einvoices.Buyer telephone",
  "einvoices.Buyer.DIC",
  "einvoices.Delivery name",
  "einvoices.Delivery street",
  "einvoices.Delivery postal code",
  "einvoices.Delivery city",
  "einvoices.Delivery country",
  "einvoices.Tax exclusive total",
  "einvoices.Tax total",
  "einvoices.Tax inclusive total",
  "einvoices.Prepaid amount",
  "einvoices.Rounding amount",
  "einvoices.Payable amount",
  "einvoice_references[].einvoice_references.Original invoice number",
  "einvoice_accounts[].einvoice_accounts.IBAN",
  "einvoice_accounts[].einvoice_accounts.Payment ID",
  "einvoice_accounts[].einvoice_accounts.Payment means",
  "einvoice_lines[].einvoice_lines.Seller item ID",
  "einvoice_lines[].einvoice_lines.Item",
  "einvoice_lines[].einvoice_lines.Quantity",
  "einvoice_lines[].einvoice_lines.Unit",
  "einvoice_lines[].einvoice_lines.Unit price",
  "einvoice_lines[].einvoice_lines.VAT rate",
  "einvoice_lines[].einvoice_line_properties[].einvoice_line_properties.Name",
  "einvoice_lines[].einvoice_line_properties[].einvoice_line_properties.Value",
  "einvoice_vat[].einvoice_vat.VAT rate",
  "einvoice_vat[].einvoice_vat.Taxable amount",
  "einvoice_vat[].einvoice_vat.Tax amount",
  "einvoice_vat[].einvoice_vat.Exemption reason",
)

// ---------- Paper ----------

// Change these freely. The number of lines on a page follows from them.
#let margin = (top: 10mm, bottom: 10mm, left: 20mm, right: 10mm)
// The letters get smaller by themselves when 75 characters do not fit between the margins.
#let largest-letters = 12pt
// How far apart the lines may stand. The first one is used unless a closer one saves a page.
#let line-spacings = (1.3, 1.25, 1.2, 1.15)

// ---------- Codes of the eFaktura in words ----------

#let titles = ("380": "FAKTURA", "381": "DOBROPIS", "384": "OPRAVNA FAKTURA", "388": "FAKTURA")
#let payments = ("10": "HOTOVOST", "30": "PREVOD", "48": "KARTA", "49": "INKASO", "58": "PREVOD")
#let units = (
  C62: "KS", H87: "KS", EA: "KS", KGM: "KG", GRM: "G", LTR: "L", MLT: "ML", MTR: "M", MTK: "M2", MTQ: "M3",
  HUR: "HOD", DAY: "DEN", SET: "SADA", PR: "PAR", XPK: "BAL", XBX: "KRAB", XCT: "KART", XPX: "PAL",
)
#let constant-symbol = "0008"

// ---------- Placing text on the 75 character grid ----------

#let width = 75
// One character is 0.6 of the letter size wide, in the spare font 0.60205.
#let letters = calc.min(largest-letters, (210mm - margin.left - margin.right) / (width * 0.6025))
#let page-lines(spacing) = calc.floor((297mm - margin.top - margin.bottom + (spacing - 1) * letters) / (spacing * letters))
#let rule = "_" * width
#let length-of(text) = text.clusters().len()

// Joins (column, text) pairs into one line. `end` pairs finish at the column.
#let end(column, text) = (column - length-of(text), text)
#let row(..parts) = {
  let line = ""
  for (column, text) in parts.pos() {
    if text == "" { continue }
    // A value longer than its place moves the rest of the line, it is never cut.
    let least = if line == "" or text == "|" { 0 } else { 1 }
    line += " " * calc.max(least, column - length-of(line)) + text
  }
  line
}

// Breaks a text into lines of at most `limit` characters, whole words first.
#let wrap(text, limit) = {
  let lines = ()
  let line = ""
  for word in text.split(" ") {
    while length-of(word) > limit {
      if line != "" { lines.push(line) }
      line = ""
      // A word too long for the line breaks behind its last hyphen or slash.
      let letters = word.clusters()
      let breaks = range(1, limit + 1).filter(i => letters.at(i - 1) in ("-", "/"))
      let cut = breaks.at(-1, default: limit)
      lines.push(letters.slice(0, cut).join())
      word = letters.slice(cut).join()
    }
    if line == "" { line = word } else if length-of(line) + 1 + length-of(word) <= limit {
      line += " " + word
    } else {
      lines.push(line)
      line = word
    }
  }
  lines + (line,)
}

// Breaks only the lines that would run off the page.
#let fold(lines) = lines.map(line => if length-of(line) > width { wrap(line, width) } else { (line,) }).flatten()

// Two columns side by side, for texts that may need more lines.
#let beside(left, right) = range(calc.max(left.len(), right.len())).map(i => row(
  (0, left.at(i, default: "")), (45, right.at(i, default: "")),
))

// The goods as a table. Every product has its numbers on its first line, and a
// long text goes on below itself, inside its own column. The columns stand where
// the old form had them. Only when a text does not fit there do they move.
#let goods-table(products, expiry-label, unit-label) = {
  let widest(key, least, most) = calc.min(most, calc.max(least, ..products.map(product => length-of(product.at(key)))))
  let (card, rate) = (widest("card", 4, 12), widest("rate", 2, 6))
  let (name, batch) = (widest("name", 5, width), widest("batch", 5, width))
  let expiry = if expiry-label == "" { 0 } else { widest("expiry", length-of(expiry-label), 10) }
  let unit = widest("unit", length-of(unit-label), 8)

  let name-start = card + rate + 2
  let price-end = width - widest("count", 5, width) - 2
  let last-unit-start = price-end - widest("price", 6, width) - unit - 2
  let before(start) = if expiry == 0 { start } else { start - expiry - 2 }
  let unit-start = calc.min(52, last-unit-start)
  let expiry-start = calc.min(if expiry == 0 { 52 } else { 42 }, before(unit-start))
  if name-start + name + batch + 2 > expiry-start {
    unit-start = last-unit-start
    expiry-start = before(unit-start)
    let room = expiry-start - name-start - 4
    if name + batch > room {
      // The two share the room so that the goods need the fewest lines, a batch number stays whole if it can.
      let half = calc.max(5, calc.quo(room, 2))
      let longest = calc.max(..products.map(product => product.batch.split(" ")).flatten().map(length-of))
      let name-beside(batch) = calc.max(8, calc.min(name, room - batch))
      let lines(batch) = products.map(product => calc.max(
        wrap(product.name, name-beside(batch)).len(), wrap(product.batch, batch).len(),
      )).sum()
      let shares = range(calc.clamp(longest, 5, half), calc.clamp(batch, 5, half) + 1)
      batch = shares.rev().sorted(key: lines).first()
      name = name-beside(batch)
    }
  }
  let gap = if name-start + name + batch + 3 > expiry-start { 1 } else { 2 }
  let batch-start = calc.max(31, name-start + name + gap)

  let line(card, rate, name, batch, expiry, unit, price, count) = row(
    (0, card), end(name-start - 1, rate), (name-start, name), (batch-start, batch),
    (expiry-start, expiry), (unit-start, unit), end(price-end, price), end(width, count),
  )
  let head = (
    line("", "DPH", "Tovar", "Sarza", expiry-label, unit-label, "JCzaMJ", "Pocet"),
    line("", "%", "", "", "", "", "bezDPH", ""),
  )
  let rows = products.map(product => {
    let cells = (
      wrap(product.card, card), (product.rate,), wrap(product.name, name), wrap(product.batch, batch),
      wrap(product.expiry, calc.max(8, expiry)), wrap(product.unit, unit), (product.price,), (product.count,),
    )
    range(calc.max(..cells.map(cell => cell.len()))).map(i => line(..cells.map(cell => cell.at(i, default: ""))))
  })
  (head: head, rows: rows)
}

// ---------- Reading the data ----------

// Line breaks, tabs, hard spaces and invisible characters would move the columns.
#let clean(text) = text.replace(regex("\\s+"), " ").replace(regex("\\p{C}"), "").trim()

// A missing or empty value is an empty text.
#let field(record, name) = {
  let value = record.at(name, default: none)
  if type(value) == str { clean(value) } else if type(value) in (int, float) { str(value).replace("\u{2212}", "-") } else { "" }
}

#let part(record, name) = {
  let value = record.at(name, default: none)
  if type(value) == dictionary { value } else { (:) }
}

#let list(record, name) = {
  let value = record.at(name, default: none)
  if type(value) != array { return () }
  // Keep child lists alongside the columns of their parent row.
  value.filter(item => type(item) == dictionary).map(item => item + part(item, name))
}

#let is-number(text) = text.match(regex("^-?\\d+(\\.\\d+)?$")) != none

// 10.5 EUR -> 10.50, never rounded. Without a currency it is no amount.
#let money(record, name) = {
  let amount = field(part(record, name), "amount")
  let currency = field(part(record, name), "currency")
  if currency == "" or not is-number(amount) { return "" }
  if currency in ("ISK", "JPY", "KRW") { return amount }
  let (whole, ..fraction) = amount.split(".")
  let cents = fraction.at(0, default: "")
  whole + "." + cents + "0" * calc.max(0, 2 - cents.len())
}

// 20.00 -> 20
#let plain-number(raw) = if raw.contains(".") { raw.trim("0", at: std.end).trim(".", at: std.end) } else { raw }

// Reads 2017-12-28, also with a time behind it. Anything else is none.
#let day(raw) = {
  let found = raw.match(regex("^(\\d{4})-(\\d{2})-(\\d{2})([T ]|$)"))
  if found == none { return none }
  let (year, month, day) = found.captures.slice(0, 3).map(int)
  if month < 1 or month > 12 or day < 1 { return none }
  let next-month = datetime(year: year + calc.quo(month, 12), month: calc.rem(month, 12) + 1, day: 1)
  if day > (next-month - duration(days: 1)).day() { return none }
  datetime(year: year, month: month, day: day)
}

// 2017-12-28 -> 28-12-17
#let short-date(raw) = {
  let date = day(raw)
  if date == none { raw } else { date.display("[day]-[month]-[year repr:last_two]") }
}

// SK3112000000198742637541 -> SK31 1200 0000 1987 4263 7541
#let account-number(raw) = {
  let iban = upper(raw.replace(" ", ""))
  if iban.match(regex("^[A-Z]{2}\\d{2}[A-Z0-9]{8,}$")) == none { return raw }
  iban.replace(regex(".{4}"), part => part.text + " ").trim()
}

// What a finished invoice has. A gap stays blank on the paper and is named in a warning above the preview.
// To refuse the print instead, call panic with the same text.
#let missing(data) = {
  let invoice = part(data, "einvoices")
  let texts = (("Number", "číslo faktúry"), ("Seller name", "názov predávajúceho"), ("Buyer name", "názov kupujúceho"))
  let dates = (("Issue date", "dátum vyhotovenia"), ("Due date", "dátum splatnosti"))
  let totals = (("Tax exclusive total", "základ DPH spolu"), ("Tax total", "DPH spolu"), ("Payable amount", "suma na úhradu"))
  let lists = (("einvoice_lines", "položky faktúry"), ("einvoice_vat", "rozpis DPH"))
  let gaps = ()
  for (name, label) in texts { if field(invoice, name) == "" { gaps.push(label) } }
  for (name, label) in dates { if day(field(invoice, name)) == none { gaps.push(label) } }
  for (name, label) in totals { if money(invoice, name) == "" { gaps.push(label) } }
  for (name, label) in lists { if list(data, name).len() == 0 { gaps.push(label) } }
  gaps
}

// ---------- The invoice ----------

#let kompress_render(data) = {
  let gaps = missing(data)
  let invoice = part(data, "einvoices")
  let paid-to = list(data, "einvoice_accounts").at(0, default: (:))
  let items = list(data, "einvoice_lines")
  let property(item, name) = {
    let found = list(item, "einvoice_line_properties").find(property => field(property, "Name") == name)
    if found == none { "" } else { field(found, "Value") }
  }
  let with-expiry = items.any(item => property(item, "Expirácia") != "")
  let with-carton = items.any(item => property(item, "Ks v kartóne") != "")
  let issued = field(invoice, "Issue date")
  let supplied = ("Tax point date", "Delivery date", "Issue date").map(name => field(invoice, name)).filter(text => text != "").first(default: "")
  let (issued-day, due-day) = (day(issued), day(field(invoice, "Due date")))
  let due-days = if issued-day == none or due-day == none { "" } else {
    str(int((due-day - issued-day).days())).replace("\u{2212}", "-") + "dni"
  }

  // The BIC is written behind the bank name in Banka.
  let bank = field(part(invoice, "Seller"), "Banka")
  let bic = bank.match(regex("\\b[A-Z]{6}[A-Z0-9]{2}([A-Z0-9]{3})?$"))
  if bic != none { bank = bank.slice(0, bic.start).trim(regex("[ ,]|BIC:?")) }
  let account = (("banka: ", bank), ("c.uctu-IBAN: ", account-number(field(paid-to, "IBAN"))))
  account = account.filter(((_, value)) => value != "").map(((label, value)) => label + value).join(",", default: "")
  if bic != none { account += ", BIC: " + bic.text }
  // A country is printed only when it is not the country of the seller.
  let country(side) = {
    let code = field(invoice, side + " country")
    if code == field(invoice, "Seller country") { "" } else { code }
  }
  let place(side) = clean(field(invoice, side + " postal code") + " " + field(invoice, side + " city") + " " + country(side))
  let seat = (field(invoice, "Seller name"), field(invoice, "Seller street"), place("Seller")).filter(text => text != "").join(", ", default: "")

  let address(limit) = (
    field(invoice, "Buyer name"),
    field(invoice, "Buyer street"),
    row((0, field(invoice, "Buyer postal code")), (9, clean(field(invoice, "Buyer city") + " " + country("Buyer")))),
  ).filter(text => text != "").map(text => wrap(text, limit)).flatten()
  let (left, right) = (address(39), address(30))
  // A shorter address stands at the bottom, as on the old form.
  let height = calc.max(4, left.len(), right.len())
  let addresses = range(-height, 0).map(i => row(
    (0, left.at(i, default: "")), (40, "|"), (45, right.at(i, default: "")),
  ))
  // Long numbers start further left, so the line in the middle stays straight.
  let before-middle(column, text) = (calc.min(column, 39 - length-of(text)), text)
  let buyer-tax = field(part(invoice, "Buyer"), "DIC")

  let number = titles.at(field(invoice, "Type code"), default: "FAKTURA") + " c.: " + field(invoice, "Number")
  // A dobropis or a correction names the invoice it belongs to.
  let originals = list(data, "einvoice_references").map(ref => field(ref, "Original invoice number"))
    .filter(number => number != "").map(number => row((22, "K fakture c.: " + number)))
  let title(page) = fold((row(
    (calc.max(0, calc.min(22, 47 - length-of(number))), number), (48, "VS :" + field(paid-to, "Payment ID")), end(width, page),
  ), ..originals))
  let products = items.map(item => {
    let (code, carton) = (field(item, "Unit"), property(item, "Ks v kartóne"))
    (
      card: field(item, "Seller item ID"),
      rate: plain-number(field(item, "VAT rate")),
      name: field(item, "Item"),
      batch: property(item, "Šarža"),
      expiry: property(item, "Expirácia"),
      unit: (units.at(code, default: code), carton).filter(text => text != "").join("/", default: ""),
      price: money(item, "Unit price"),
      count: plain-number(field(item, "Quantity")),
    )
  })
  let table = goods-table(products, if with-expiry { "EXP" } else { "" }, if with-carton { "MJ/KART" } else { "MJ" })
  let goods-head = (rule, ..table.head, "")

  let street = field(invoice, "Delivery street")
  let city = place("Delivery")
  let delivery = if length-of(street) < 22 and length-of(city) < 23 {
    (row((0, street), (22, city)),)
  } else { wrap(street, 44) + wrap(city, 44) }
  let ordered = row(
    (0, "Objednavka: " + field(invoice, "Order reference")),
    (22, if field(invoice, "Delivery note") == "" { "" } else { "Dodaci list: " + field(invoice, "Delivery note") }),
  )
  let means = field(paid-to, "Payment means")
  let payment = payments.at(means, default: "")

  let head = fold((
    rule,
    row(
      (0, "Predavajuci:"), (17, "ICO:"), (23, field(invoice, "Seller registration id")),
      (34, "Danova povinnost :" + short-date(supplied)), (61, "KS " + constant-symbol),
    ),
    row(
      (0, "DIC:" + field(part(invoice, "Seller"), "DIC") + ",IcDPH:" + field(invoice, "Seller vat id")),
      (34, "Datum vyhotovenia:" + short-date(issued)), (61, "Splatna"), end(width, due-days),
    ),
    "sidlo: " + seat,
    ..(field(invoice, "Seller legal information"), account).filter(text => text != ""),
    "tel.kontakt: " + field(invoice, "Seller telephone"),
    rule,
    row(
      (0, "Kupujuci  :"), before-middle(21, row((0, "ICO:"), (8, field(invoice, "Buyer registration id")))),
      (40, "|"), (45, "Postova adresa kupujuceho:"),
    ),
    row((0, "DIC:" + buyer-tax + if buyer-tax != "" { "," }), before-middle(19, "IcDPH:" + field(invoice, "Buyer vat id")), (40, "|")),
    ..addresses,
    "-" * width,
    "Adresa skladu kupujuceho: " + field(invoice, "Delivery name"),
    ..beside(delivery, wrap(field(invoice, "Buyer telephone"), 30)),
    ..beside(wrap(ordered, 44), if payment == "" { () } else { wrap("sposob uhrady: " + payment, 30) }),
    ..goods-head,
  ))

  // Every product is a group of lines that stays together on one page.
  // Only an absurdly long product is cut, so that a page can hold it.
  let goods = table.rows.map(group => fold(group).chunks(15)).join(default: ())

  let rates = list(data, "einvoice_vat")
  let taxes = rates.map(tax => (plain-number(field(tax, "VAT rate")), money(tax, "Taxable amount"), money(tax, "Tax amount")))

  let summary-line(label, net, tax) = (end(43, label), end(56, net), end(69, tax))
  let summary = (
    (end(56, "Zaklad"), end(69, "DPH")),
    // A row without a rate stands last.
    ..taxes.sorted(key: ((rate, ..)) => if is-number(rate) { decimal(rate) } else { decimal(100) })
      .map(((rate, net, tax)) => summary-line(if rate == "" { "" } else { rate + "%" }, net, tax)),
    summary-line("Spolu", money(invoice, "Tax exclusive total"), money(invoice, "Tax total")),
    ..(("Preddavok", "Prepaid amount", "-"), ("Zaokruhlenie", "Rounding amount", "")).map(((label, name, sign)) => (label, sign + money(invoice, name)))
      .filter(((_, amount)) => amount.match(regex("[1-9]")) != none).map(((label, amount)) => (end(43, label), end(56, amount))),
    ((34, "_" * 36),),
    ((33, "|"), (70, "|")),
    ((33, "|"), (35, "K uhrade"), end(56, money(invoice, "Payable amount")), (57, field(part(invoice, "Payable amount"), "currency")), (70, "|")),
    ((33, "|" + "_" * 36 + "|"),),
  )
  let author = wrap("Vyhotovil: " + field(invoice, "Seller contact"), 32)
  let left = ("",) * calc.max(0, summary.len() - author.len()) + author
  summary = ((),) * calc.max(0, author.len() - summary.len()) + summary

  // The sentences come from the invoice, the template knows none of its own.
  let reasons = rates.map(tax => field(tax, "Exemption reason")).filter(text => text != "").dedup()
  let note = (..reasons, field(invoice, "Note")).filter(text => text != "").map(text => wrap(text, width)).flatten()
  let foot = fold((
    "",
    ..note,
    "",
    ..left.zip(summary).map(((left, right)) => row((0, left), ..right)),
    rule,
    row((42, "Peciatka a podpis predavajuceho:")),
    "", "", "", "",
    "Ak bola tato faktura odoslana ako eFaktura, plati eFaktura",
    "a toto je jej citatelna kopia.",
  ))

  // ---------- Pages ----------

  let count-lines(groups) = groups.map(group => group.len()).sum(default: 0)
  let title-lines = 1 + title("strana 99/99").len()

  // Fills one page after another. Returns the products of every page.
  let split(limit) = {
    let sheets = ((),)
    let used = title-lines + head.len()
    let rest = count-lines(goods)
    for (i, group) in goods.enumerate() {
      let all-fits = used + rest + foot.len() <= limit
      let one-fits = i + 1 < goods.len() and used + group.len() + 1 <= limit
      if not all-fits and not one-fits {
        sheets.push(())
        used = title-lines + goods-head.len()
      }
      sheets.at(-1).push(group)
      used += group.len()
      rest -= group.len()
    }
    // The last page gets a few products from the page before, never just one.
    while sheets.len() > 1 and sheets.last().len() < 4 and sheets.at(-2).len() > 4 {
      let moved = (sheets.at(-2).last(), ..sheets.last())
      if title-lines + goods-head.len() + count-lines(moved) + foot.len() > limit { break }
      sheets.at(-1) = moved
      sheets.at(-2) = sheets.at(-2).slice(0, -1)
    }
    sheets
  }

  // The lines move a little closer together only when that saves a page.
  let choices = line-spacings.map(spacing => (spacing, page-lines(spacing), split(page-lines(spacing))))
  let fewest = calc.min(..choices.map(((_, _, sheets)) => sheets.len()))
  let (spacing, limit, sheets) = choices.find(((_, _, sheets)) => sheets.len() == fewest)

  let pages = sheets.enumerate(start: 1).map(((number, groups)) => {
    let page = if sheets.len() > 1 { "strana " + str(number) + "/" + str(sheets.len()) } else { "" }
    let lines = (rule, ..title(page), ..if number == 1 { head } else { goods-head }, ..groups.flatten())
    if number < sheets.len() { (..lines, row(end(width, "pokracovanie na dalsej strane"))) } else {
      // The total always stands at the bottom of the last page.
      lines + ("",) * calc.max(0, limit - lines.len() - foot.len()) + foot
    }
  })

  set document(title: "Faktura " + field(invoice, "Number"))
  set page(paper: "a4", margin: margin, fill: white)
  let gap = (spacing - 1) * letters
  set par(leading: gap, spacing: gap)
  set block(spacing: gap)
  show raw: set text(
    font: ("JetBrainsMonoNL NFM", "DejaVu Sans Mono"),
    size: letters, fill: black, top-edge: 0.8em, bottom-edge: -0.2em,
  )
  // Kompress shows this above the PDF, nothing of it is printed. It has to stand behind `set page`.
  if gaps.len() > 0 { [#metadata("Chýbajú údaje: " + gaps.join(", ")) <kompress-warning>] }
  // The block is wider than the lines, so no font can break them.
  pages.map(lines => block(width: 120%, raw(lines.join("\n"), block: true))).join(pagebreak())
}

// The request to pay before the delivery, read from the same eFaktura tables as invoice.typ.
// Attach einvoice_discounts and einvoice_attachments via Invoice and einvoice_line_discounts via Line.
// It is no invoice. The law makes whoever states VAT on paper pay it, so no amount of VAT is read or printed here.
// It adds no sentence of its own.
#let kompress_fields = (
  "einvoices.Number",
  "einvoices.Type code",
  "einvoices.Issue date",
  "einvoices.Due date",
  "einvoices.Delivery date",
  "einvoices.Order reference",
  "einvoices.Sales order reference",
  "einvoices.Note",
  "einvoices.Payment terms",
  "einvoices.Payee name",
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
  "einvoices.Seller email",
  "einvoices.Seller tax id",
  "einvoices.Seller electronic address",
  "einvoices.Seller electronic address scheme",
  "einvoices.Buyer name",
  "einvoices.Buyer street",
  "einvoices.Buyer postal code",
  "einvoices.Buyer city",
  "einvoices.Buyer country",
  "einvoices.Buyer registration id",
  "einvoices.Buyer vat id",
  "einvoices.Buyer telephone",
  "einvoices.Buyer email",
  "einvoices.Buyer electronic address",
  "einvoices.Buyer electronic address scheme",
  "einvoices.Delivery name",
  "einvoices.Delivery street",
  "einvoices.Delivery postal code",
  "einvoices.Delivery city",
  "einvoices.Delivery country",
  "einvoices.Tax exclusive total",
  "einvoices.Prepaid amount",
  "einvoices.Rounding amount",
  "einvoices.Payable amount",
  "einvoice_accounts[].einvoice_accounts.IBAN",
  "einvoice_accounts[].einvoice_accounts.Payment ID",
  "einvoice_accounts[].einvoice_accounts.Payment means",
  "einvoice_accounts[].einvoice_accounts.Payment means text",
  "einvoice_accounts[].einvoice_accounts.Payment provider ID",
  "einvoice_accounts[].einvoice_accounts.Account name",
  "einvoice_attachments[].einvoice_attachments.Document ID",
  "einvoice_attachments[].einvoice_attachments.Document type code",
  "einvoice_attachments[].einvoice_attachments.File name",
  "einvoice_discounts[].einvoice_discounts.Charge",
  "einvoice_discounts[].einvoice_discounts.Reason",
  "einvoice_discounts[].einvoice_discounts.Amount",
  "einvoice_lines[].einvoice_lines.Seller item ID",
  "einvoice_lines[].einvoice_lines.Item",
  "einvoice_lines[].einvoice_lines.Quantity",
  "einvoice_lines[].einvoice_lines.Unit",
  "einvoice_lines[].einvoice_lines.Unit price",
  "einvoice_lines[].einvoice_lines.Price base quantity",
  "einvoice_lines[].einvoice_lines.VAT rate",
  "einvoice_lines[].einvoice_line_properties[].einvoice_line_properties.Name",
  "einvoice_lines[].einvoice_line_properties[].einvoice_line_properties.Value",
  "einvoice_lines[].einvoice_line_discounts[].einvoice_line_discounts.Charge",
  "einvoice_lines[].einvoice_line_discounts[].einvoice_line_discounts.Reason",
  "einvoice_lines[].einvoice_line_discounts[].einvoice_line_discounts.Amount",
)

// ---------- Paper ----------

// Change these freely. The number of lines on a page follows from them.
#let margin = (top: 10mm, bottom: 10mm, left: 20mm, right: 10mm)
// The letters get smaller by themselves when 75 characters do not fit between the margins.
#let largest-letters = 12pt
// How far apart the lines may stand. The first one is used unless a closer one saves a page.
#let line-spacings = (1.3, 1.25, 1.2, 1.15)

// ---------- Codes of the eFaktura in words ----------

#let payments = (
  "10": "HOTOVOSŤ", "30": "PREVOD", "42": "PREVOD", "48": "KARTA", "49": "INKASO",
  "54": "KARTA", "55": "KARTA", "58": "PREVOD", "59": "INKASO", "97": "ZÁPOČET",
)
// A reference with one of these codes names a project or what is invoiced. It is no attachment.
#let other-references = ("50", "130")
#let units = (
  C62: "KS", H87: "KS", EA: "KS", KGM: "KG", GRM: "G", LTR: "L", MLT: "ML", MTR: "M", MTK: "M2", MTQ: "M3",
  HUR: "HOD", DAY: "DEŇ", MON: "MES", SET: "SADA", PR: "PÁR", XPK: "BAL", XBX: "KRAB", XCT: "KART", XPX: "PAL",
  TNE: "T", KMT: "KM", KWH: "KWH", NAR: "KS", PCE: "KS", XPP: "KS",
)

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
#let goods-table(products, expiry-label) = {
  let widest(key, least, most) = calc.min(most, calc.max(least, ..products.map(product => length-of(product.at(key)))))
  let (card, rate) = (widest("card", 4, 12), widest("rate", 2, 6))
  let (name, batch) = (widest("name", 5, width), widest("batch", 5, width))
  let expiry = if expiry-label == "" { 0 } else { widest("expiry", length-of(expiry-label), 10) }
  let unit = widest("unit", 2, 8)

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
  let batch-start = calc.max(name-start + name + gap, calc.min(31, expiry-start - batch - gap))

  let line(card, rate, name, batch, expiry, unit, price, count) = row(
    (0, card), end(name-start - 1, rate), (name-start, name), (batch-start, batch),
    (expiry-start, expiry), (unit-start, unit), end(price-end, price), end(width, count),
  )
  let head = (
    line("", "DPH", "Tovar", "Šarža", expiry-label, "MJ", "JCzaMJ", "Počet"),
    line("", "%", "", "", "", "", "bezDPH", ""),
  )
  let rows = products.map(product => {
    let cells = (
      wrap(product.card, card), (product.rate,), wrap(product.name, name), wrap(product.batch, batch),
      wrap(product.expiry, calc.max(8, expiry)), wrap(product.unit, unit), (product.price,), (product.count,),
    )
    let lines = range(calc.max(..cells.map(cell => cell.len()))).map(i => line(..cells.map(cell => cell.at(i, default: ""))))
    // The other properties, the discounts and the charges of a product stand under its name and may use the rest of the line.
    let details = product.details.map(text => wrap(text, width - name-start))
    lines + details.flatten().map(text => row((name-start, text)))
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

// `field` leaves a yes or no empty, so it is read here.
#let is-true(record, name) = {
  let value = record.at(name, default: none)
  value == true or (type(value) == str and lower(clean(value)) == "true")
}

#let is-zero(amount) = amount.match(regex("[1-9]")) == none

// The discounts take from the price and the charges add to it. One without an amount is left out.
#let price-changes(record, name) = {
  let changes = list(record, name).map(change => {
    let (charge, amount, reason) = (is-true(change, "Charge"), money(change, "Amount"), field(change, "Reason"))
    let label = if charge { "Príplatok" } else { "Zľava" }
    let sign = if charge { amount } else if amount.starts-with("-") { amount.slice(1) } else { "-" + amount }
    (label: if reason == "" { label } else { label + ", " + reason }, amount: sign)
  })
  changes.filter(change => not is-zero(change.amount))
}

// The amounts carry the currency of the document.
#let currency-of(invoice) = {
  let codes = ("Payable amount", "Tax exclusive total").map(name => upper(field(part(invoice, name), "currency")))
  codes.filter(code => code != "").first(default: "")
}

// The XML has no DIČ of the buyer and may miss the one of the seller. An electronic address of the scheme 0245 is a DIČ.
#let address-tax-id(invoice, side) = {
  if field(invoice, side + " electronic address scheme") == "0245" { field(invoice, side + " electronic address") } else { "" }
}

// 20.00 -> 20
#let plain-number(raw) = if raw.contains(".") { raw.trim("0", at: std.end).trim(".", at: std.end) } else { raw }

// Reads 2017-12-28, also with a time behind it. Anything else is none.
#let day(raw) = {
  let found = raw.match(regex("^(\\d{4})-(\\d{2})-(\\d{2})([T ]|$)"))
  if found == none { return none }
  let (year, month, day) = found.captures.slice(0, 3).map(int)
  if year > 9998 or month < 1 or month > 12 or day < 1 { return none }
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

// Every account once, with the number, the BIC and the name of its own row. The XML has no name of a bank.
#let account-lines(accounts) = accounts.map(account => {
  let parts = (
    ("č.účtu-IBAN: ", account-number(field(account, "IBAN"))),
    ("BIC: ", field(account, "Payment provider ID")),
    ("účet: ", field(account, "Account name")),
  ).filter(((_, value)) => value != "").map(((label, value)) => label + value)
  let line = parts.join(", ", default: "")
  // A long name keeps its own line, so that no account number breaks in two.
  if length-of(line) <= width or parts.len() == 1 { (line,) } else { (parts.slice(0, -1).join(", "), parts.last()) }
}).dedup().flatten()

// The methods of payment, each once. The text of the XML is printed exactly as it is written, only a code alone gets
// a word. A code without one is printed as it is. An account without a method names none.
#let payment-words(accounts) = accounts.map(account => {
  let (code, text) = (field(account, "Payment means"), field(account, "Payment means text"))
  if text != "" { text } else { payments.at(code, default: code) }
}).filter(text => text != "").dedup().join(", ", default: "")

// The attachments by the names of their files. One without a file has only its number.
#let attachment-names(data) = {
  let files = list(data, "einvoice_attachments").filter(file => field(file, "Document type code") not in other-references)
  let names = files.map(file => ("File name", "Document ID").map(name => field(file, name)).filter(text => text != "").first(default: ""))
  names.filter(text => text != "").join(", ", default: "")
}

// What a finished proforma has. A gap stays blank on the paper and is named in a warning above the preview.
// To refuse the print instead, call panic with the same text.
#let missing(data) = {
  let invoice = part(data, "einvoices")
  let (items, accounts) = (list(data, "einvoice_lines"), list(data, "einvoice_accounts"))
  let blank(..names) = names.pos().any(name => field(invoice, name) == "")
  let no-day(name) = day(field(invoice, name)) == none
  let by-transfer = field(accounts.at(0, default: (:)), "Payment means") in ("30", "42", "58", "1", "")
  let gaps = (
    ("číslo predfaktúry", blank("Number")),
    ("názov predávajúceho", blank("Seller name")),
    ("adresa predávajúceho", blank("Seller street", "Seller city")),
    ("názov kupujúceho", blank("Buyer name")),
    ("adresa kupujúceho", blank("Buyer street", "Buyer city")),
    ("dátum vyhotovenia", no-day("Issue date")),
    ("dátum splatnosti", no-day("Due date")),
    ("suma na úhradu", money(invoice, "Payable amount") == ""),
    ("IBAN", by-transfer and accounts.all(account => field(account, "IBAN") == "")),
    ("variabilný symbol", field(accounts.at(0, default: (:)), "Payment ID") == ""),
    ("položky predfaktúry", items.len() == 0),
    ("množstvo položky", items.any(item => field(item, "Quantity") == "")),
    ("cena položky", items.any(item => money(item, "Unit price") == "")),
    // A dobropis or an advance invoice asks for no payment ahead of an invoice.
    ("bežná faktúra ako podklad", field(invoice, "Type code") not in ("", "380")),
  )
  gaps.filter(((_, gap)) => gap).map(((label, _)) => label)
}

// ---------- The proforma ----------

#let kompress_render(data) = {
  let gaps = missing(data)
  let invoice = part(data, "einvoices")
  let accounts = list(data, "einvoice_accounts")
  let paid-to = accounts.at(0, default: (:))
  let items = list(data, "einvoice_lines")
  let currency = currency-of(invoice)
  let property(item, name) = {
    let found = list(item, "einvoice_line_properties").find(property => field(property, "Name") == name)
    if found == none { "" } else { field(found, "Value") }
  }
  // The first batch and the first expiry have a column of their own. Every other property is printed as Name: Value.
  let others(item) = {
    let properties = list(item, "einvoice_line_properties")
    let in-columns = ("Šarža", "Expirácia").map(name => properties.position(property => field(property, "Name") == name))
    let rest = properties.enumerate().filter(((i, _)) => i not in in-columns).map(((_, property)) => {
      ("Name", "Value").map(name => field(property, name)).filter(text => text != "").join(": ", default: "")
    })
    rest.filter(text => text != "")
  }
  let with-expiry = items.any(item => property(item, "Expirácia") != "")
  let (issued, due, planned) = ("Issue date", "Due date", "Delivery date").map(name => field(invoice, name))
  let (issued-day, due-day) = (day(issued), day(due))
  let due-days = if issued-day == none or due-day == none { "" } else {
    let days = int((due-day - issued-day).days())
    let word = if calc.abs(days) == 1 { "deň" } else if calc.abs(days) in (2, 3, 4) { "dni" } else { "dní" }
    str(days).replace("\u{2212}", "-") + " " + word
  }

  // Once the buyer or the delivery is in another country than the seller, every address names its own.
  let countries = ("Seller", "Buyer", "Delivery").map(side => upper(field(invoice, side + " country")))
  let abroad = countries.slice(1).any(code => code not in ("", countries.first()))
  let country(side) = if abroad { upper(field(invoice, side + " country")) } else { "" }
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
  let seller-tax = (field(invoice, "Seller tax id"), address-tax-id(invoice, "Seller")).filter(text => text != "").first(default: "")
  let buyer-tax = address-tax-id(invoice, "Buyer")

  let number = "PREDFAKTÚRA č.: " + field(invoice, "Number")
  let title(page) = fold((row(
    (calc.max(0, calc.min(22, 47 - length-of(number))), number), (48, "VS :" + field(paid-to, "Payment ID")), end(width, page),
  ),))
  let products = items.map(item => {
    let code = field(item, "Unit")
    // 12.50/100 is a price for a hundred pieces.
    let (price, base) = (money(item, "Unit price"), plain-number(field(item, "Price base quantity")))
    (
      card: field(item, "Seller item ID"),
      rate: plain-number(field(item, "VAT rate")),
      name: field(item, "Item"),
      batch: property(item, "Šarža"),
      expiry: property(item, "Expirácia"),
      unit: units.at(code, default: code),
      price: price + if price == "" or base in ("", "1") { "" } else { "/" + base },
      count: plain-number(field(item, "Quantity")),
      details: others(item) + price-changes(item, "einvoice_line_discounts").map(change => change.label + ": " + change.amount),
    )
  })
  let table = goods-table(products, if with-expiry { "EXP" } else { "" })
  let goods-head = (rule, ..table.head, "")

  let street = field(invoice, "Delivery street")
  let city = place("Delivery")
  let delivery = if length-of(street) < 22 and length-of(city) < 23 {
    (row((0, street), (22, city)),)
  } else { wrap(street, 44) + wrap(city, 44) }
  // Our own order number stands before the one of the customer, a missing one is left out.
  let orders = (field(invoice, "Sales order reference"), field(invoice, "Order reference"))
  let order = "Objednávka: " + orders.filter(text => text != "").dedup().join("/", default: "")
  let payment = payment-words(accounts)
  let payee = field(invoice, "Payee name")
  let (seller-email, buyer-email) = (field(invoice, "Seller email"), field(invoice, "Buyer email"))
  let contact = ("tel.kontakt: " + field(invoice, "Seller telephone"), ..if seller-email == "" { () } else { ("e-mail: " + seller-email,) })
  let contact = if length-of(contact.join(", ")) <= width { (contact.join(", "),) } else { contact }
  // An address too long for the narrow column gets its own line, so that it never breaks in two.
  let (beside-email, own-line) = if length-of(buyer-email) <= 30 { (buyer-email, ()) } else { ("", ("e-mail: " + buyer-email,)) }
  let buyer-contact = (field(invoice, "Buyer telephone"), beside-email).filter(text => text != "").map(text => wrap(text, 30)).flatten()

  let head = fold((
    rule,
    row(
      (0, "Predávajúci:"), (17, "IČO:"), (23, field(invoice, "Seller registration id")),
      (34, "Dátum vyhotovenia:" + short-date(issued)),
    ),
    row(
      (0, "DIČ:" + seller-tax),
      (34, "Splatná do       :" + short-date(due)), (61, due-days),
    ),
    row(
      (0, "IČ DPH:" + field(invoice, "Seller vat id")), (21, if currency in ("", "EUR") { "" } else { "Mena: " + currency }),
      (34, if planned == "" { "" } else { "Plánované dodanie:" + short-date(planned) }),
    ),
    "sídlo: " + seat,
    ..(
      field(invoice, "Seller legal information"),
      ..account-lines(accounts),
      if payee == "" { "" } else { "Príjemca platby: " + payee },
    ).filter(text => text != ""),
    ..contact,
    rule,
    row(
      (0, "Kupujúci  :"), before-middle(21, row((0, "IČO:"), (8, field(invoice, "Buyer registration id")))),
      (40, "|"), (45, "Poštová adresa kupujúceho:"),
    ),
    row((0, "DIČ:" + buyer-tax + if buyer-tax != "" { "," }), before-middle(19, "IČ DPH:" + field(invoice, "Buyer vat id")), (40, "|")),
    ..addresses,
    "-" * width,
    "Adresa skladu kupujúceho: " + field(invoice, "Delivery name"),
    ..beside(delivery, buyer-contact),
    ..own-line,
    ..beside(
      wrap(order, 44),
      if payment == "" { () } else { wrap("spôsob úhrady: " + payment, 30) },
    ),
    ..goods-head,
  ))

  // Every product is a group of lines that stays together on one page.
  // Only an absurdly long product is cut, so that a page can hold it.
  let goods = table.rows.map(group => fold(group).chunks(15)).join(default: ())

  let summary-line(label, amount) = (end(43, label), end(56, amount))
  let changes = price-changes(data, "einvoice_discounts").map(change => {
    let lines = wrap(change.label, 43)
    (..lines.slice(0, -1).map(line => (end(43, line),)), summary-line(lines.last(), change.amount))
  }).sum(default: ())
  // The sign belongs to the paper, some records already carry it.
  let prepaid = "-" + money(invoice, "Prepaid amount").trim("-", at: std.start)
  let summary = (
    ..changes,
    summary-line("Spolu bez DPH", money(invoice, "Tax exclusive total")),
    ..(("Preddavok", prepaid), ("Zaokrúhlenie", money(invoice, "Rounding amount")))
      .filter(((_, amount)) => not is-zero(amount)).map(((label, amount)) => summary-line(label, amount)),
    ((34, "_" * 36),),
    ((33, "|"), (70, "|")),
    ((33, "|"), (35, "K úhrade"), end(56, money(invoice, "Payable amount")), (57, currency), (70, "|")),
    ((33, "|" + "_" * 36 + "|"),),
  )
  let author = wrap("Vyhotovil: " + field(invoice, "Seller contact"), 32)
  let left = ("",) * calc.max(0, summary.len() - author.len()) + author
  summary = ((),) * calc.max(0, author.len() - summary.len()) + summary

  let labelled(label, text) = if text == "" { "" } else { label + ": " + text }
  let note = (
    labelled("Platobné podmienky", field(invoice, "Payment terms")),
    field(invoice, "Note"),
    labelled("Prílohy", attachment-names(data)),
  ).filter(text => text != "").map(text => wrap(text, width)).flatten()
  let foot = fold((
    "",
    ..note,
    "",
    ..left.zip(summary).map(((left, right)) => row((0, left), ..right)),
    rule,
    row((42, "Pečiatka a podpis predávajúceho:")),
    "", "", "", "",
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
    if number < sheets.len() { (..lines, row(end(width, "pokračovanie na ďalšej strane"))) } else {
      // The total always stands at the bottom of the last page.
      lines + ("",) * calc.max(0, limit - lines.len() - foot.len()) + foot
    }
  })

  set document(title: "Predfaktúra " + field(invoice, "Number"))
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

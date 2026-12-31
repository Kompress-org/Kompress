// The delivery note that goes with the goods, read from the same eFaktura tables as invoice.typ.
// It names no price and adds no sentence of its own. The signed foot also proves that goods sold to another
// EU country arrived there. Attach einvoice_line_properties and einvoice_line_codes via Line.
#let kompress_fields = (
  "einvoices.Number",
  "einvoices.Delivery note",
  "einvoices.Issue date",
  "einvoices.Delivery date",
  "einvoices.Order reference",
  "einvoices.Sales order reference",
  "einvoices.Buyer reference",
  "einvoices.Contract reference",
  "einvoices.Project reference",
  "einvoices.Receipt reference",
  "einvoices.Tender reference",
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
  "einvoices.Buyer contact",
  "einvoices.Buyer email",
  "einvoices.Buyer electronic address",
  "einvoices.Buyer electronic address scheme",
  "einvoices.Delivery name",
  "einvoices.Delivery street",
  "einvoices.Delivery postal code",
  "einvoices.Delivery city",
  "einvoices.Delivery country",
  "einvoices.Delivery location ID",
  "einvoice_lines[].einvoice_lines.Seller item ID",
  "einvoice_lines[].einvoice_lines.Item",
  "einvoice_lines[].einvoice_lines.Description",
  "einvoice_lines[].einvoice_lines.Line note",
  "einvoice_lines[].einvoice_lines.EAN",
  "einvoice_lines[].einvoice_lines.Origin country",
  "einvoice_lines[].einvoice_lines.Buyer item ID",
  "einvoice_lines[].einvoice_lines.Order line reference",
  "einvoice_lines[].einvoice_lines.Period start",
  "einvoice_lines[].einvoice_lines.Period end",
  "einvoice_lines[].einvoice_lines.Quantity",
  "einvoice_lines[].einvoice_lines.Unit",
  "einvoice_lines[].einvoice_line_codes[].einvoice_line_codes.Code",
  "einvoice_lines[].einvoice_line_codes[].einvoice_line_codes.Scheme",
  "einvoice_lines[].einvoice_line_properties[].einvoice_line_properties.Name",
  "einvoice_lines[].einvoice_line_properties[].einvoice_line_properties.Value",
)

// ---------- Paper ----------

// Change these freely. The number of lines on a page follows from them.
#let margin = (top: 10mm, bottom: 10mm, left: 20mm, right: 10mm)
// The letters get smaller by themselves when 75 characters do not fit between the margins.
#let largest-letters = 12pt
// How far apart the lines may stand. The first one is used unless a closer one saves a page.
#let line-spacings = (1.3, 1.25, 1.2, 1.15)

// ---------- Codes of the eFaktura in words ----------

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

// Puts short texts beside each other, with a comma between them. A text that does not fit any more starts its own line.
#let packed(texts, limit) = {
  let lines = ()
  for text in texts.filter(text => text != "") {
    if lines.len() > 0 and length-of(lines.last()) + 2 + length-of(text) <= limit {
      lines.at(-1) = lines.last() + ", " + text
    } else { lines.push(text) }
  }
  lines
}

// Without a value there is no label either.
#let labelled(label, text) = if text == "" { "" } else { label + ": " + text }

// Breaks only the lines that would run off the page.
#let fold(lines) = lines.map(line => if length-of(line) > width { wrap(line, width) } else { (line,) }).flatten()

// Two columns side by side, for texts that may need more lines.
#let beside(left, right) = range(calc.max(left.len(), right.len())).map(i => row(
  (0, left.at(i, default: "")), (45, right.at(i, default: "")),
))

// The goods as a table. Every product has its numbers on its first line, and a
// long text goes on below itself, inside its own column. Without the prices the
// names and the batch numbers have the whole middle of the line.
#let goods-table(products, expiry-label) = {
  let widest(key, least, most) = calc.min(most, calc.max(least, ..products.map(product => length-of(product.at(key)))))
  let card = widest("card", 4, 12)
  let (name, batch) = (widest("name", 5, width), widest("batch", 5, width))
  let expiry = if expiry-label == "" { 0 } else { widest("expiry", length-of(expiry-label), 10) }
  let unit = widest("unit", 2, 8)

  let name-start = card + 2
  let unit-start = width - widest("count", 5, width) - unit - 2
  let expiry-start = if expiry == 0 { unit-start } else { unit-start - expiry - 2 }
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
  // The batch numbers stand in the middle of the line, a long one starts further left.
  let batch-start = calc.max(name-start + name + 2, calc.min(36, expiry-start - batch - 2))

  let line(card, name, batch, expiry, unit, count) = row(
    (0, card), (name-start, name), (batch-start, batch), (expiry-start, expiry), (unit-start, unit), end(width, count),
  )
  let rows = products.map(product => {
    let cells = (
      wrap(product.card, card), wrap(product.name, name), wrap(product.batch, batch),
      wrap(product.expiry, calc.max(8, expiry)), wrap(product.unit, unit), (product.count,),
    )
    let lines = range(calc.max(..cells.map(cell => cell.len()))).map(i => line(..cells.map(cell => cell.at(i, default: ""))))
    // Everything else about a product stands under its name and may use the rest of the line.
    let details = product.details.map(texts => packed(texts, width - name-start)).flatten().map(text => wrap(text, width - name-start))
    lines + details.flatten().map(text => row((name-start, text)))
  })
  (head: line("KÓD", "Tovar", "Šarža", expiry-label, "MJ", "Počet"), rows: rows)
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

// The XML has no DIČ of the buyer and may miss the one of the seller. An electronic address of the scheme 0245 is a DIČ.
#let address-tax-id(invoice, side) = {
  if field(invoice, side + " electronic address scheme") == "0245" { field(invoice, side + " electronic address") } else { "" }
}

// An electronic address that is not on the paper as the DIČ stands there with its scheme.
#let electronic-address(invoice, side, tax-id) = {
  let (scheme, address) = (field(invoice, side + " electronic address scheme"), field(invoice, side + " electronic address"))
  if address == "" or (scheme == "0245" and address == tax-id) { "" } else {
    "el. adresa: " + (scheme, address).filter(text => text != "").join(":")
  }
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

// 01-12-17 / 31-12-17, or only the day that is there.
#let period(record) = {
  let days = ("Period start", "Period end").map(name => short-date(field(record, name)))
  days.filter(text => text != "").join(" / ", default: "")
}

// What the XML says about an item besides its properties. The scheme TSP is the customs nomenclature.
#let item-codes(item) = (
  labelled("EAN", field(item, "EAN")),
  ..list(item, "einvoice_line_codes").map(code => {
    let scheme = field(code, "Scheme")
    labelled(if scheme == "TSP" { "Colný kód" } else { clean("Kód " + scheme) }, field(code, "Code"))
  }),
  labelled("Krajina pôvodu", field(item, "Origin country")),
  labelled("Kód odberateľa", field(item, "Buyer item ID")),
  labelled("Riadok objednávky", field(item, "Order line reference")),
  labelled("Obdobie", period(item)),
)

// What a finished delivery note has. A gap stays blank on the paper and is named in a warning above the preview.
// To refuse the print instead, call panic with the same text.
#let missing(data) = {
  let invoice = part(data, "einvoices")
  let items = list(data, "einvoice_lines")
  let blank(..names) = names.pos().any(name => field(invoice, name) == "")
  let gaps = (
    ("číslo dodacieho listu", blank("Delivery note")),
    ("názov dodávateľa", blank("Seller name")),
    ("adresa dodávateľa", blank("Seller street", "Seller city")),
    ("názov odberateľa", blank("Buyer name")),
    // Without a place of delivery the goods go to the address of the buyer.
    ("adresa dodania", blank("Delivery street", "Delivery city") and blank("Buyer street", "Buyer city")),
    ("dátum dodania", day(field(invoice, "Delivery date")) == none),
    ("položky dodacieho listu", items.len() == 0),
    ("množstvo položky", items.any(item => field(item, "Quantity") == "")),
  )
  gaps.filter(((_, gap)) => gap).map(((label, _)) => label)
}

// ---------- The delivery note ----------

#let kompress_render(data) = {
  let gaps = missing(data)
  let invoice = part(data, "einvoices")
  let items = list(data, "einvoice_lines")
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
  let (issued, delivered) = (field(invoice, "Issue date"), field(invoice, "Delivery date"))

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

  let (own-number, invoice-number) = (field(invoice, "Delivery note"), field(invoice, "Number"))
  // The number of the invoice never stands in for the number of the delivery note.
  let number = "DODACÍ LIST č.: " + own-number
  let belongs = if invoice-number == "" { "" } else { "Faktúra č.: " + invoice-number }
  // The invoice ends before the 13 characters of the page count. Beside a long number it goes to its own line.
  let fits = length-of(number) + length-of(belongs) <= 60
  let (beside-number, below-number) = if fits { (belongs, "") } else { ("", belongs) }
  let number-start = calc.clamp(60 - length-of(number) - length-of(beside-number), 0, 22)
  let title(page) = fold((
    row((number-start, number), end(62, beside-number), end(width, page)),
    ..if below-number == "" { () } else { (row((22, below-number)),) },
  ))
  let products = items.map(item => {
    let code = field(item, "Unit")
    (
      card: field(item, "Seller item ID"),
      name: field(item, "Item"),
      batch: property(item, "Šarža"),
      expiry: property(item, "Expirácia"),
      unit: units.at(code, default: code),
      count: plain-number(field(item, "Quantity")),
      // The texts of one group may share a line.
      details: ((field(item, "Description"),), ..others(item).map(text => (text,)), item-codes(item), (field(item, "Line note"),)),
    )
  })
  let table = goods-table(products, if with-expiry { "EXP" } else { "" })
  let goods-head = (rule, table.head, "")

  let street = field(invoice, "Delivery street")
  let city = place("Delivery")
  let delivery = if length-of(street) < 22 and length-of(city) < 23 {
    (row((0, street), (22, city)),)
  } else { wrap(street, 44) + wrap(city, 44) }
  let place-id = labelled("ID miesta dodania", field(invoice, "Delivery location ID"))
  if place-id != "" { delivery += wrap(place-id, 44) }
  // Our own order number stands before the one of the customer, a missing one is left out.
  let orders = (field(invoice, "Sales order reference"), field(invoice, "Order reference"))
  let order = "Objednávka: " + orders.filter(text => text != "").dedup().join("/", default: "")
  let references = packed((
    labelled("Referencia odberateľa", field(invoice, "Buyer reference")),
    labelled("Zmluva", field(invoice, "Contract reference")),
    labelled("Projekt", field(invoice, "Project reference")),
    labelled("Príjemka", field(invoice, "Receipt reference")),
    labelled("Verejné obstarávanie", field(invoice, "Tender reference")),
  ), width)
  let contact = (field(invoice, "Seller telephone"), field(invoice, "Seller contact"), field(invoice, "Seller email"))
  let buyer-email = field(invoice, "Buyer email")
  // An address too long for the narrow column gets its own line, so that it never breaks in two.
  let (beside-email, own-email) = if length-of(buyer-email) <= 30 { (buyer-email, "") } else { ("", "e-mail: " + buyer-email) }
  let own-line = packed((own-email, electronic-address(invoice, "Buyer", buyer-tax)), width)
  let buyer-contact = packed((field(invoice, "Buyer contact"), field(invoice, "Buyer telephone"), beside-email), 30).map(text => wrap(text, 30)).flatten()

  let head = fold((
    rule,
    row(
      (0, "Dodávateľ :"), (17, "IČO:"), (23, field(invoice, "Seller registration id")),
      (34, "Dátum dodania    :" + short-date(delivered)),
    ),
    row(
      (0, "DIČ:" + seller-tax),
      (34, if issued == "" { "" } else { "Dátum vyhotovenia:" + short-date(issued) }),
    ),
    "IČ DPH:" + field(invoice, "Seller vat id"),
    "sídlo: " + seat,
    ..(field(invoice, "Seller legal information"),).filter(text => text != ""),
    ..packed((
      "tel.kontakt: " + contact.filter(text => text != "").join(", ", default: ""),
      electronic-address(invoice, "Seller", seller-tax),
    ), width),
    rule,
    row(
      (0, "Odberateľ :"), before-middle(21, row((0, "IČO:"), (8, field(invoice, "Buyer registration id")))),
      (40, "|"), (45, "Poštová adresa odberateľa:"),
    ),
    row((0, "DIČ:" + buyer-tax + if buyer-tax != "" { "," }), before-middle(19, "IČ DPH:" + field(invoice, "Buyer vat id")), (40, "|")),
    ..addresses,
    "-" * width,
    "Adresa skladu odberateľa: " + field(invoice, "Delivery name"),
    ..beside(delivery, buyer-contact),
    ..own-line,
    order,
    ..references,
    ..goods-head,
  ))

  // Every product is a group of lines that stays together on one page.
  // Only an absurdly long product is cut, so that a page can hold it.
  let goods = table.rows.map(group => fold(group).chunks(15)).join(default: ())

  // Filled in by hand. The name of the recipient, the place, the day, the vehicle and the driver
  // are what the tax office asks for when the goods left for another EU country.
  let foot = (
    "",
    "Viditeľné vady a chýbajúce kusy:",
    "",
    rule,
    "",
    row((0, "Odovzdal:"), (40, "Prevzal:")),
    row((0, "(meno, podpis)"), (40, "(meno paličkovým písmom, podpis)")),
    "", "", "",
    row((0, "EČ vozidla: " + "_" * 14), (40, "Dátum prevzatia: " + "_" * 17)),
    "",
    row((0, "Vodič: " + "_" * 19), (40, "Miesto prevzatia: " + "_" * 16)),
    "(paličkovým písmom)",
    "",
    "Podpis vodiča: " + "_" * 11,
  )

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
      // The signatures always stand at the bottom of the last page.
      lines + ("",) * calc.max(0, limit - lines.len() - foot.len()) + foot
    }
  })

  set document(title: "Dodací list " + own-number)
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

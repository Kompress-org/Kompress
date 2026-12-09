#let kompress_fields = (
  "number", "type", "issued", "supplied", "due_date", "variable_symbol", "payment",
  "original", "notes", "net", "vat", "total", "paid", "due",
  "seller.name", "seller.company_id", "seller.tax_id", "seller.vat_id",
  "seller.street", "seller.postal_code", "seller.city", "seller.country",
  "seller.registration", "seller.iban", "seller.bic", "seller.bank",
  "seller.email", "seller.phone", "seller.web",
  "buyer.name", "buyer.company_id", "buyer.street", "buyer.postal_code",
  "buyer.city", "buyer.country",
  "items[].code", "items[].product", "items[].description", "items[].quantity",
  "items[].unit", "items[].unit_price", "items[].vat_percent",
  "items[].net", "items[].vat", "items[].total",
)

#let text_of(value) = {
  if value == none { "" } else if type(value) == dictionary {
    value.at("amount", default: "")
  } else { str(value) }
}

#let field(obj, key) = text_of(obj.at(key, default: none))

#let amount(obj, key) = {
  let raw = field(obj, key)
  if raw == "" { decimal("0") } else { decimal(raw) }
}

// 2017-03-31 -> 31. 3. 2017
#let date_sk(raw) = {
  let parts = raw.split("-")
  if parts.len() != 3 { raw } else {
    str(int(parts.at(2))) + ". " + str(int(parts.at(1))) + ". " + parts.at(0)
  }
}

// 1234567.5 -> 1 234 567,50 (money keeps the precision it was stored with)
#let money_sk(raw) = {
  if raw == "" { return "" }
  let negative = raw.starts-with("-")
  let digits = raw.trim("-", at: start)
  let (whole, fraction) = if digits.contains(".") { digits.split(".") } else { (digits, "") }
  let groups = ()
  while whole.len() > 3 {
    groups.insert(0, whole.slice(whole.len() - 3))
    whole = whole.slice(0, whole.len() - 3)
  }
  groups.insert(0, whole)
  let body = groups.join(" ")
  if fraction != "" { body += "," + fraction }
  if negative { "-" + body } else { body }
}

#let title_of(kind) = {
  if kind == "dobropis" { "DOBROPIS" } else if kind == "zalohova" { "ZÁLOHOVÁ FAKTÚRA" } else { "FAKTÚRA" }
}

#let payment_of(kind) = {
  if kind == "hotovost" { "v hotovosti" } else if kind == "karta" { "platobnou kartou" } else if kind == "dobierka" { "dobierkou" } else { "prevodným príkazom" }
}

#let kompress_render(data) = {
  let ink = rgb("1d2731")
  let accent = rgb("1f6f5c")
  let muted = rgb("66737d")
  let pale = rgb("f1f5f4")
  let seller = data.at("seller", default: (:))
  let buyer = data.at("buyer", default: (:))
  let items = data.at("items", default: ())
  let total = data.at("total", default: (:))
  let currency = if type(total) == dictionary { total.at("currency", default: "EUR") } else { "EUR" }

  set page(paper: "a4", margin: (x: 16mm, top: 15mm, bottom: 20mm),
    footer: context [
      #set text(size: 7.5pt, fill: muted)
      #line(length: 100%, stroke: 0.5pt + rgb("d5dde0"))
      #grid(columns: (1fr, auto),
        [#field(seller, "name") · #field(seller, "registration")],
        [Strana #counter(page).display("1 / 1", both: true)])
    ])
  set text(font: "DejaVu Sans", size: 8.8pt, fill: ink, lang: "sk")
  let label(body) = text(size: 7pt, fill: muted, weight: "bold", tracking: 0.6pt, body)
  let ids(party, with_tax) = [
    #text(size: 8pt, fill: muted)[
      IČO: #field(party, "company_id")
      #if with_tax [ · DIČ: #field(party, "tax_id") · IČ DPH: #field(party, "vat_id")]
    ]
  ]
  let address(party) = [
    #text(size: 10.5pt, weight: "bold", field(party, "name"))
    #linebreak()#field(party, "street")
    #linebreak()#field(party, "postal_code") #field(party, "city")
    #linebreak()#field(party, "country")
  ]

  // VAT recap per rate, required on a Slovak invoice.
  let rates = (:)
  for item in items {
    let rate = field(item, "vat_percent")
    let row = rates.at(rate, default: (net: decimal("0"), vat: decimal("0")))
    rates.insert(rate, (net: row.net + amount(item, "net"), vat: row.vat + amount(item, "vat")))
  }

  grid(columns: (1fr, auto), align: (left + bottom, right + bottom),
    [#text(size: 15pt, weight: "bold", field(seller, "name"))
     #linebreak()#ids(seller, true)],
    [#label[#title_of(field(data, "type"))]
     #linebreak()#text(size: 17pt, weight: "bold", fill: accent, field(data, "number"))])
  v(3mm)
  line(length: 100%, stroke: 1.6pt + accent)
  v(5mm)
  grid(columns: (1fr, 1fr), gutter: 10mm,
    [#label[DODÁVATEĽ]#v(2mm)#address(seller)
     #v(2mm)#text(size: 8pt, fill: muted)[#field(seller, "email") · #field(seller, "phone")]],
    [#block(width: 100%, stroke: 0.8pt + rgb("cfd8db"), radius: 3pt, inset: 4mm)[
       #label[ODBERATEĽ]#v(2mm)#address(buyer)#v(1.5mm)#ids(buyer, false)]])
  v(5mm)
  block(width: 100%, fill: pale, radius: 3pt, inset: 3.5mm)[
    #grid(columns: (1fr,) * 5, gutter: 3mm,
      [#label[DÁTUM VYHOTOVENIA]#linebreak()#date_sk(field(data, "issued"))],
      [#label[DÁTUM DODANIA]#linebreak()#date_sk(field(data, "supplied"))],
      [#label[SPLATNOSŤ]#linebreak()#text(weight: "bold", date_sk(field(data, "due_date")))],
      [#label[VARIABILNÝ SYMBOL]#linebreak()#field(data, "variable_symbol")],
      [#label[ÚHRADA]#linebreak()#payment_of(field(data, "payment"))])
  ]
  v(2mm)
  text(size: 8pt)[
    IBAN: *#field(seller, "iban")* · BIC: #field(seller, "bic") · #field(seller, "bank")
    #if field(data, "original") != "" [ · K faktúre č. #field(data, "original")]
  ]
  v(5mm)
  table(
    columns: (17mm, 1fr, 15mm, 10mm, 20mm, 13mm, 21mm, 21mm),
    align: (left, left, right, left, right, right, right, right),
    inset: (x: 2mm, y: 2.6mm), stroke: none,
    fill: (x, y) => if y == 0 { ink } else if calc.even(y) { pale } else { none },
    table.header(..("Kód", "Položka", "Množstvo", "MJ", "Cena/MJ", "DPH", "Základ", "Spolu")
      .map(title => text(size: 7pt, fill: white, weight: "bold", title))),
    ..items.map(item => (
      [#field(item, "code")],
      [#field(item, "product")
       #if field(item, "description") != "" [#linebreak()#text(size: 7.5pt, fill: muted, field(item, "description"))]],
      [#field(item, "quantity")], [#field(item, "unit")],
      [#money_sk(field(item, "unit_price"))], [#field(item, "vat_percent") %],
      [#money_sk(field(item, "net"))], [#money_sk(field(item, "total"))],
    )).flatten()
  )
  v(5mm)
  grid(columns: (1fr, 74mm), gutter: 8mm,
    [#label[REKAPITULÁCIA DPH]
     #v(1.5mm)
     #table(columns: (auto, 1fr, 1fr, 1fr), align: (right, right, right, right),
       inset: (x: 2mm, y: 2mm), stroke: (x, y) => (bottom: 0.4pt + rgb("d5dde0")),
       ..("Sadzba", "Základ", "DPH", "Spolu").map(t => text(size: 7pt, fill: muted, weight: "bold", t)),
       ..rates.pairs().map(((rate, row)) => (
         [#rate %], [#money_sk(str(row.net))], [#money_sk(str(row.vat))],
         [#money_sk(str(row.net + row.vat))])).flatten())
     #if field(data, "notes") != "" [#v(3mm)#text(size: 8pt, field(data, "notes"))]],
    [#block(width: 100%, inset: 4mm, radius: 3pt, stroke: 0.8pt + rgb("cfd8db"))[
       #grid(columns: (1fr, auto), row-gutter: 2.2mm,
         [Základ dane], [#money_sk(field(data, "net")) #currency],
         [DPH], [#money_sk(field(data, "vat")) #currency],
         [Celkom], [#money_sk(field(data, "total")) #currency],
         [Uhradené], [#money_sk(field(data, "paid")) #currency])
       #v(2mm)
       #line(length: 100%, stroke: 1pt + accent)
       #v(1mm)
       #grid(columns: (1fr, auto),
         text(weight: "bold")[K úhrade],
         text(size: 13pt, weight: "bold", fill: accent)[#money_sk(field(data, "due")) #currency])
     ]])
}

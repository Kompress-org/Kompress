#let kompress_fields = (
  "number", "issued", "supplied", "due_date", "reference", "notes",
  "net", "vat", "total", "paid", "due",
  "seller.name", "seller.street", "seller.city", "seller.postal_code", "seller.country",
  "seller.company_id", "seller.tax_id", "seller.vat_id", "seller.email", "seller.iban", "seller.bic", "seller.registry",
  "buyer.name", "buyer.street", "buyer.city", "buyer.postal_code", "buyer.country",
  "buyer.company_id", "buyer.tax_id", "buyer.vat_id", "buyer.email", "buyer.iban", "buyer.bic", "buyer.registry",
  "items[].description", "items[].quantity", "items[].unit", "items[].unit_price",
  "items[].vat_percent", "items[].net", "items[].vat", "items[].total",
)

#let value(obj, key) = {
  let result = obj.at(key, default: "")
  if result == none { "" } else if type(result) == dictionary {
    result.at("amount", default: "")
  } else { str(result) }
}

#let kompress_render(data) = {
  let ink = rgb("172c3b")
  let copper = rgb("b5653e")
  let muted = rgb("657682")
  let pale = rgb("f2f5f6")
  let seller = data.at("seller", default: (:))
  let buyer = data.at("buyer", default: (:))
  let items = data.at("items", default: ())
  let total = data.at("total", default: (:))
  let currency = if type(total) == dictionary { total.at("currency", default: "EUR") } else { "EUR" }
  set page(paper: "a4", margin: (x: 18mm, top: 17mm, bottom: 22mm),
    footer: context [
      #line(length: 100%, stroke: 0.5pt + rgb("dce3e6"))
      #v(2mm)
      #set text(size: 8pt, fill: muted)
      #grid(columns: (1fr, auto),
        [MOONFORGE TRADING · #value(data, "number") · DEMO],
        [#counter(page).display("1 / 1", both: true)])
    ])
  set text(font: "DejaVu Sans", size: 9pt, fill: ink)
  set par(leading: 0.65em)
  let label(body) = text(size: 7.5pt, fill: muted, weight: "bold", tracking: 0.7pt, body)
  let address(party) = [
    #text(size: 11pt, weight: "bold", value(party, "name"))
    #linebreak()#value(party, "street")
    #linebreak()#value(party, "postal_code") #value(party, "city") · #value(party, "country")
    #v(2mm)
    #text(size: 8pt, fill: muted)[Company ID: #value(party, "company_id")
      #linebreak()Tax ID: #value(party, "tax_id") · VAT: #value(party, "vat_id")]
  ]
  [
    #grid(columns: (1fr, auto), align: (left, right),
      [#text(size: 23pt, weight: "bold")[MOONFORGE]
       #linebreak()#text(fill: copper, size: 9pt, tracking: 2pt)[TRADING / TOOLS FOR TOMORROW]],
      [#label[COMMERCIAL INVOICE]
       #linebreak()#text(size: 18pt, weight: "bold", value(data, "number"))
       #linebreak()#text(size: 8pt, fill: muted)[Currency: #currency]])
    #v(5mm)
    #line(length: 100%, stroke: 2pt + copper)
    #v(7mm)
    #grid(columns: (1fr, 1fr), gutter: 12mm,
      [#label[FROM / SUPPLIER]#v(3mm)#address(seller)],
      [#label[BILL TO / CUSTOMER]#v(3mm)#address(buyer)])
    #v(7mm)
    #block(width: 100%, fill: pale, radius: 3pt, inset: 4mm)[
      #grid(columns: (1fr, 1fr, 1fr, 1fr), gutter: 3mm,
        [#label[ISSUED]#linebreak()#value(data, "issued")],
        [#label[SUPPLY DATE]#linebreak()#value(data, "supplied")],
        [#label[DUE DATE]#linebreak()#value(data, "due_date")],
        [#label[PAYMENT REFERENCE]#linebreak()#value(data, "reference")])
    ]
    #v(6mm)
    #table(
      columns: (1fr, 14mm, 14mm, 24mm, 14mm, 25mm),
      align: (left, right, left, right, right, right), inset: (x: 2.5mm, y: 3mm),
      stroke: none,
      fill: (x, y) => if y == 0 { ink } else if calc.odd(y) { pale } else { none },
      table.header(..("DESCRIPTION", "QTY", "UNIT", "UNIT / " + currency, "VAT", "NET / " + currency).map(
        title => text(size: 7pt, fill: white, weight: "bold", title))),
      ..items.map(item => (
        [#value(item, "description")], [#value(item, "quantity")], [#value(item, "unit")],
        [#value(item, "unit_price")], [#value(item, "vat_percent")%], [#value(item, "net")],
      )).flatten(),
    )
    #v(6mm)
    #grid(columns: (1fr, 66mm), gutter: 12mm,
      [#label[PAYMENT / BANK TRANSFER]#v(3mm)
       #text(weight: "bold", value(seller, "iban"))
       #linebreak()BIC: #value(seller, "bic")
       #linebreak()Reference: #value(data, "reference")
       #v(4mm)#text(size: 8pt, fill: muted, value(data, "notes"))],
      [#table(columns: (1fr, auto), stroke: none, inset: (x: 0pt, y: 2mm), align: (left, right),
        [Net amount], [#value(data, "net") #currency],
        [VAT · #if items.len() > 0 { value(items.first(), "vat_percent") }%], [#value(data, "vat") #currency],
        table.hline(stroke: 0.7pt + copper),
        [#text(weight: "bold")[Invoice total]], [#text(weight: "bold")[#value(data, "total") #currency]],
        [Already paid], [#value(data, "paid") #currency],
      )
      #block(width: 100%, fill: ink, radius: 3pt, inset: 4mm)[
        #set text(fill: white)
        #grid(columns: (1fr, auto), align: (left, right),
          [AMOUNT DUE], [#text(size: 14pt, weight: "bold")[#value(data, "due") #currency]])
      ]])
    #v(8mm)
    #text(size: 8pt, fill: muted)[#value(seller, "registry")
      #linebreak()#value(seller, "email")
      #linebreak()Synthetic demonstration document. All parties and tax identifiers are fictional.]
  ]
}

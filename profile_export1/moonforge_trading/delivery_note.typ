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
  if result == none { "" } else { str(result) }
}

#let kompress_render(data) = {
  let ink = rgb("172c3b")
  let copper = rgb("b5653e")
  let muted = rgb("657682")
  let seller = data.at("seller", default: (:))
  let buyer = data.at("buyer", default: (:))
  let items = data.at("items", default: ())
  set page(paper: "a4", margin: 18mm, footer: context [
    #set text(size: 8pt, fill: muted)
    MOONFORGE TRADING · DELIVERY NOTE · DEMO #h(1fr)#counter(page).display()
  ])
  set text(font: "DejaVu Sans", size: 10pt, fill: ink)
  let label(body) = text(size: 8pt, fill: muted, weight: "bold", tracking: 0.7pt, body)
  [
    #grid(columns: (1fr, auto), align: (left, right),
      [#text(size: 23pt, weight: "bold")[MOONFORGE]
       #linebreak()#text(size: 9pt, fill: copper, tracking: 2pt)[TRADING / TOOLS FOR TOMORROW]],
      [#label[DELIVERY NOTE]#linebreak()#text(size: 18pt, weight: "bold", value(data, "number"))])
    #v(5mm)#line(length: 100%, stroke: 2pt + copper)#v(8mm)
    #grid(columns: (1fr, 1fr), gutter: 15mm,
      [#label[DISPATCHED BY]#v(3mm)#text(weight: "bold", value(seller, "name"))
       #linebreak()#value(seller, "street")
       #linebreak()#value(seller, "postal_code") #value(seller, "city")
       #linebreak()#value(seller, "email")],
      [#label[DELIVER TO]#v(3mm)#text(weight: "bold", value(buyer, "name"))
       #linebreak()#value(buyer, "street")
       #linebreak()#value(buyer, "postal_code") #value(buyer, "city") · #value(buyer, "country")
       #linebreak()#value(buyer, "email")])
    #v(8mm)
    #block(width: 100%, fill: rgb("f2f5f6"), inset: 4mm, radius: 3pt)[
      #grid(columns: (1fr, 1fr),
        [#label[SUPPLY DATE]#linebreak()#value(data, "supplied")],
        [#label[INVOICE REFERENCE]#linebreak()#value(data, "number")])
    ]
    #v(6mm)
    #table(columns: (10mm, 1fr, 25mm, 25mm), stroke: none,
      inset: (x: 3mm, y: 4mm), align: (left, left, right, left),
      fill: (x, y) => if y == 0 { ink } else if calc.odd(y) { rgb("f2f5f6") } else { none },
      table.header(..("#", "ITEM / DESCRIPTION", "QUANTITY", "UNIT").map(
        title => text(size: 8pt, fill: white, weight: "bold", title))),
      ..items.enumerate().map(((index, item)) => (
        [#(index + 1)], [#value(item, "description")],
        [#value(item, "quantity")], [#value(item, "unit")],
      )).flatten(),
    )
    #v(7mm)#text(size: 9pt, fill: muted, value(data, "notes"))
    #v(25mm)
    #grid(columns: (1fr, 1fr), gutter: 15mm,
      [#line(length: 100%, stroke: 0.7pt + muted)#v(2mm)#label[DISPATCHED BY / DATE]],
      [#line(length: 100%, stroke: 0.7pt + muted)#v(2mm)#label[RECEIVED BY / DATE]])
    #v(8mm)#text(size: 8pt, fill: muted)[Please check quantities and condition upon receipt.
      #linebreak()Synthetic demonstration document. All parties are fictional.]
  ]
}

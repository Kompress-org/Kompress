#let kompress_fields = (
  "Uctovnictvo.C.Faktury",
  "Uctovnictvo.Datum",
  "Uctovnictvo.Obsah",
  "Uctovnictvo.Poznamka",
  "Datum_dodania",
  "Datum_splatnosti",
  "Variabilny_symbol",
  "Sposob_uhrady",
  "Celkom",
  "Uhradene",
  "Na_uhradu",
  "Dodavatel.Firma",
  "Dodavatel.Ulica",
  "Dodavatel.PSC",
  "Dodavatel.Mesto",
  "Dodavatel.Stat",
  "Dodavatel.ICO",
  "Dodavatel.Kontakt",
  "Dodavatel.Banka",
  "Dodavatel.Ucet",
  "adresar.Firma",
  "adresar.Ulica",
  "adresar.PSC",
  "adresar.Mesto",
  "adresar.Stat",
  "adresar.ICO",
  "TOVAR[].Skladova_karta.Tovar",
  "TOVAR[].Skladova_karta.C.Karty",
  "TOVAR[].Skladova_karta.PC",
  "TOVAR[].Pocet_MJ",
  "TOVAR[].MJ",
  "TOVAR[].Spolu",
)

// Qualified Uctovnictvo, adresar and Skladova_karta paths match rok_2017 sources.
// Map Dodavatel.* manually to the same-named adresar columns through a separate
// seller link; the automatic adresar.* link belongs to the customer.
// Invoice-only fields: Celkom, Uhradene, Na_uhradu and TOVAR[].Spolu are MONEY
// in EUR; Datum_dodania and Datum_splatnosti are DATE; TOVAR[].Pocet_MJ is NUMERIC.
// TOVAR[].MJ is the invoiced unit, not Skladova_karta.Balenie (packaging).
// Amounts and payment balances are supplied by profile data, not calculated here.

#let field(obj, path) = {
  let result = obj
  for key in path.split(".") {
    result = if type(result) == dictionary { result.at(key, default: none) } else { none }
  }
  result
}

#let value(obj, path) = {
  let result = field(obj, path)
  if result == none { "" } else { str(result) }
}

#let money-value(obj, path) = {
  let result = field(obj, path)
  if result != none {
    [#result.at("amount") #result.at("currency")]
  }
}

#let kompress_render(data) = {
  let ink = rgb("172c3b")
  let accent = rgb("24746c")
  let muted = rgb("657682")
  let pale = rgb("f2f5f6")
  let seller = data.at("Dodavatel", default: (:))
  let buyer = data.at("adresar", default: (:))
  let items = data.at("TOVAR", default: ())

  set page(
    paper: "a4",
    margin: (x: 18mm, top: 18mm, bottom: 22mm),
    footer: context [
      #line(length: 100%, stroke: 0.5pt + rgb("dce3e6"))
      #v(2mm)
      #set text(size: 8pt, fill: muted)
      #grid(
        columns: (1fr, auto),
        [Modelový príklad bez DPH · #value(data, "Uctovnictvo.C.Faktury")],
        [Strana #counter(page).display()],
      )
    ],
  )
  set text(font: "DejaVu Sans", size: 9pt, fill: ink)
  set par(leading: 0.65em)

  let label(body) = text(size: 8pt, fill: muted, weight: "bold", body)
  let party(party-data) = [
    #text(size: 12pt, weight: "bold", value(party-data, "Firma"))
    #linebreak()#value(party-data, "Ulica")
    #linebreak()#value(party-data, "PSC") #value(party-data, "Mesto")
    #linebreak()#value(party-data, "Stat")
    #v(3mm)
    #text(size: 8pt, fill: muted)[
      IČO: #value(party-data, "ICO")
    ]
  ]

  [
    #grid(
      columns: (1fr, auto),
      align: (left, right),
      [
        #text(size: 27pt, weight: "bold")[FAKTÚRA]
        #linebreak()#text(size: 9pt, fill: accent)[Predaj výrobku]
      ],
      [
        #label[ČÍSLO FAKTÚRY]
        #linebreak()#text(size: 19pt, weight: "bold", value(data, "Uctovnictvo.C.Faktury"))
      ],
    )
    #v(5mm)
    #line(length: 100%, stroke: 2pt + accent)
    #v(7mm)

    #grid(
      columns: (1fr, 1fr),
      gutter: 12mm,
      [#label[DODÁVATEĽ]#v(3mm)#party(seller)],
      [#label[ODBERATEĽ]#v(3mm)#party(buyer)],
    )
    #v(7mm)

    #block(width: 100%, fill: pale, radius: 3pt, inset: 4mm)[
      #grid(
        columns: (1fr, 1fr, 1fr),
        gutter: 4mm,
        [#label[DÁTUM DOKLADU]#linebreak()#value(data, "Uctovnictvo.Datum")],
        [#label[DÁTUM DODANIA]#linebreak()#value(data, "Datum_dodania")],
        [#label[DÁTUM SPLATNOSTI]#linebreak()#value(data, "Datum_splatnosti")],
      )
    ]
    #v(7mm)

    #value(data, "Uctovnictvo.Obsah")
    #v(3mm)

    #table(
      columns: (1fr, 18mm, 12mm, 34mm, 34mm),
      align: (left, right, left, right, right),
      inset: (x: 2.5mm, y: 3mm),
      stroke: none,
      fill: (x, y) => if y == 0 { ink } else if calc.odd(y) { pale } else { none },
      table.header(
        ..("POPIS VÝROBKU", "POČET", "MJ", "JEDNOTKOVÁ CENA", "SPOLU").map(
          title => text(size: 7pt, fill: white, weight: "bold", title),
        ),
      ),
      ..items.map(item => (
        [#value(item, "Skladova_karta.Tovar")
          #linebreak()#text(size: 8pt, fill: muted)[Kód: #value(item, "Skladova_karta.C.Karty")]],
        [#value(item, "Pocet_MJ")],
        [#value(item, "MJ")],
        [#money-value(item, "Skladova_karta.PC")],
        [#money-value(item, "Spolu")],
      )).flatten(),
    )
    #v(7mm)

    #grid(
      columns: (1fr, 72mm),
      gutter: 10mm,
      [
        #label[PLATOBNÉ ÚDAJE]
        #v(3mm)
        Spôsob úhrady: #value(data, "Sposob_uhrady")
        #linebreak()Variabilný symbol: #value(data, "Variabilny_symbol")
        #v(3mm)
        #label[ÚČET DODÁVATEĽA]
        #linebreak()#text(weight: "bold", value(seller, "Ucet"))
        #linebreak()#value(seller, "Banka")
        #v(3mm)
        #text(size: 8pt, fill: muted, value(seller, "Kontakt"))
      ],
      [
        #table(
          columns: (1fr, auto),
          align: (left, right),
          stroke: none,
          inset: (x: 0pt, y: 2mm),
          [Celková suma], [#money-value(data, "Celkom")],
          [Uhradené], [#money-value(data, "Uhradene")],
        )
        #block(width: 100%, fill: ink, radius: 3pt, inset: 4mm)[
          #set text(fill: white)
          #text(size: 8pt, weight: "bold")[ZOSTÁVA UHRADIŤ]
          #v(2mm)
          #align(right)[#text(size: 19pt, weight: "bold")[#money-value(data, "Na_uhradu")]]
        ]
      ],
    )
    #v(8mm)
    #text(size: 8pt, fill: muted, value(data, "Uctovnictvo.Poznamka"))
  ]
}

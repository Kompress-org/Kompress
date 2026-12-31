"""Contract for orders and stock in the shipped sales profile."""

import json
from pathlib import Path
import re
import unittest


BLUEPRINT = Path(__file__).with_name("sklad_a_predaj2.kompress-profile.json")
CONNECTIONS = Path(__file__).with_name("sklad_a_predaj2.kompress-connections.json")
SERVER = BLUEPRINT.resolve().parents[2] / "server"


def sales_profiles():
    blueprint = json.loads(BLUEPRINT.read_text(encoding="utf-8"))
    connections = json.loads(CONNECTIONS.read_text(encoding="utf-8"))
    tables = {t["name"]: t for t in blueprint["tables"]}
    yield BLUEPRINT.name, tables, connections["table_connections"]


def columns(table):
    return {c["name"]: c for c in table["columns"]}


def allowed_values(table, column):
    rule, = [v for v in table["validations"] if v["column"] == column]
    return rule["changes"]["allowed_values"]


def source_value(table, column):
    return {"kind": {"Source": {"table": {"name": table}, "name": column}}}


def order_money(name):
    """An amount of the order in its own currency, which starts as the currency of the seller."""
    return {"name": name, "field_type": "money", "rounding": "half_up", "row_currency": {
        "column": "Mena",
        "fill": {"kind": "default_from_source",
                 "source": {"link_column": "Dodavatel", "source_column": "Currency code"}},
    }}


def money_of_the_order(name, link, rounding="half_up"):
    """An amount that is always in the currency of the order its row belongs to."""
    column = {"name": name, "field_type": "money", "row_currency": {
        "column": "Mena",
        "fill": {"kind": "locked_to_source", "source": {"link_column": link, "source_column": "Mena"}},
    }}
    return {**column, "rounding": rounding} if rounding else column


IN_EUR = {"column": {"table": {"name": "Zakazka"}, "name": "Mena"}, "values": ["EUR"]}


class SalesProfiles(unittest.TestCase):
    def test_connections_are_separate_from_the_enabled_module(self):
        blueprint = json.loads(BLUEPRINT.read_text(encoding="utf-8"))
        self.assertIn("connect_tables", blueprint["modules"])
        self.assertNotIn("table_connections", blueprint["profile"])
        connections = json.loads(CONNECTIONS.read_text(encoding="utf-8"))
        self.assertEqual(set(connections), {"format", "version", "table_connections"})
        self.assertEqual(connections["format"], "kompress-table-connections")
        self.assertEqual(connections["version"], 1)
        self.assertCountEqual([c["name"] for c in connections["table_connections"]], [
            "Stav podľa dátumov", "Príjem tovaru", "DPH zo Zákazky", "Faktúra zo Zákazky",
            "Výdaj tovaru", "Evidencia prijatých faktúr",
        ])

    def test_shared_invoice_tables_match_the_warehouse_preset(self):
        if not (SERVER / "Cargo.toml").is_file():
            self.skipTest("server submodule is not checked out")
        preset = SERVER / "src/modules/einvoicing/presets/sk_efaktura_peppol_bis3.json"
        blueprint = json.loads(preset.read_text(encoding="utf-8"))
        expected = {t["name"]: t for t in blueprint["tables"]}

        # Apply the same changes as warehouse_preset() in the server.
        parties = ("Seller", "Buyer")
        outgoing = columns(expected["einvoices"])
        for party in parties:
            outgoing[party]["field_type"] = "link(adresar)"
        incoming = expected["received_invoices"]
        incoming["columns"] = [c for c in incoming["columns"] if c["name"] not in parties]

        _, tables, _ = next(sales_profiles())
        for name in ("einvoices", "received_invoices"):
            with self.subTest(table=name):
                self.assertTrue(tables[name]["global"])
                self.assertEqual(tables[name], {**expected[name], "create": False})

    def test_invoice_registers_follow_the_original_efaktura_ids(self):
        _, tables, rules = next(sales_profiles())
        self.assertNotIn("Evidencia_faktur", tables)
        self.assertNotIn("Uhrada", tables)
        self.assertNotIn("Pohyby_faktur", tables)
        for issued in (True, False):
            name = "Evidencia_vydanych_faktur" if issued else "Evidencia_prijatych_faktur"
            original = "einvoices" if issued else "received_invoices"
            with self.subTest(register=name):
                register = tables[name]
                self.assertTrue(register["global"])
                fields = columns(register)
                self.assertNotIn("Smer", fields)
                self.assertEqual(fields["Faktura"], {
                    "name": "Faktura", "field_type": f"link({original})", "required": True, "unique": True,
                })
                reads = {
                    "Cislo_faktury": "Number", "Datum_vystavenia": "Issue date",
                    "Datum_splatnosti": "Due date",
                }
                if issued:
                    reads.update(Odberatel="Buyer", Nazov_odberatela="Buyer name", Stav="Status")
                else:
                    reads["Nazov_dodavatela"] = "Seller name"
                    self.assertEqual(fields["Dodavatel"]["field_type"], "link(adresar)")
                for field, column in reads.items():
                    self.assertEqual(fields[field]["linked_value"], {"link_column": "Faktura", "source_column": column})
                for field in ("Spolu", "Uhradene", "Zostava"):
                    self.assertEqual(fields[field]["field_type"], "money")
                    self.assertEqual(fields[field]["currency"], "EUR")
                    self.assertEqual(fields[field].get("quantity_ledger", False), field == "Uhradene")
                    self.assertFalse(fields[field].get("ledger_postings"))
                # A blank Spolu leaves Zostava blank too. The server skips a formula with an unguarded blank input.
                balance, = register["scripts"]
                self.assertEqual(balance["column"], "Zostava")
                self.assertEqual(balance["script"], (
                    '(if (has-var? "Uhradene") (money-sub (steel_get_column "Spolu") (steel_get_column "Uhradene")) '
                    '(steel_get_column "Spolu"))'
                ))
                rule, = [r for r in rules if r.get("follow") and any(
                    t["table"]["name"] == name for g in r["groups"] for t in g["targets"]
                )]
                targets = {t["table"]["name"]: t for t in rule["groups"][0]["targets"]}
                header = targets[name]
                self.assertTrue(header["table"]["global"])
                pairs = {p["column"]["name"]: p for p in header["pairs"]}
                amount = pairs["Spolu"]["value"]["kind"]["Source"]
                if issued:
                    self.assertEqual(pairs["Faktura"]["value"]["kind"], {"Row": targets["einvoices"]["key"]})
                    invoice = {p["column"]["name"]: p["value"] for p in targets["einvoices"]["pairs"]}
                    self.assertEqual(amount, invoice["Payable amount"]["kind"]["Source"])
                    # A draft that has not left the warehouse is not owed yet. A credit note
                    # and an invoice the buyer writes for the seller are never owed to us.
                    state, document, currency = pairs["Spolu"]["value"]["only_when"]
                    self.assertEqual(state, {
                        "column": {"table": {"name": "Zakazka"}, "name": "Stav"}, "values": ["os", "fs", "fv"],
                    })
                    self.assertEqual(document["column"], {"table": {"name": "Zakazka"}, "name": "Typ_dokladu"})
                    self.assertEqual(set(allowed_values(tables["Zakazka"], "Typ_dokladu")["values"])
                                     - set(document["values"]), {"381", "396", "261", "389", "527"})
                    # The register counts payments in EUR, so an amount in another currency stays out.
                    self.assertEqual(currency, IN_EUR)
                    self.assertNotIn("only_when", invoice["Payable amount"])
                else:
                    self.assertNotIn("only_when", pairs["Spolu"]["value"])
                    self.assertEqual(rule["conditions"], [{"column": {"name": "Typ_eFaktury"}, "values": ["380"]}])
                    self.assertEqual(pairs["Faktura"]["value"]["kind"]["Source"]["name"], "eFaktura")
                    self.assertEqual(pairs["Dodavatel"]["value"]["kind"]["Source"]["name"], "Dodavatel")
                    bill = columns(tables["Prijata_faktura"])
                    self.assertEqual(bill["Typ_eFaktury"]["linked_value"],
                                     {"link_column": "eFaktura", "source_column": "Type code"})
                    self.assertEqual(bill[amount["name"]]["linked_value"],
                                     {"link_column": "eFaktura", "source_column": "Payable amount"})

    def test_shared_payments_only_contain_payments_and_refunds(self):
        _, tables, rules = next(sales_profiles())
        payments = tables["Uhrady"]
        self.assertTrue(payments["global"])
        self.assertFalse(payments.get("scripts"))
        self.assertNotIn("Uhrady", [t["table"]["name"] for r in rules for g in r["groups"] for t in g["targets"]])
        fields = columns(payments)
        self.assertEqual(list(fields), ["Datum", "Vydana_faktura", "Prijata_faktura", "Suma"])
        self.assertTrue(fields["Datum"]["required"])
        self.assertTrue(fields["Suma"]["required"])
        self.assertEqual(fields["Suma"]["currency"], "EUR")
        self.assertCountEqual(fields["Suma"]["ledger_postings"], [
            {"link_column": "Vydana_faktura", "target_column": "Uhradene"},
            {"link_column": "Prijata_faktura", "target_column": "Uhradene"},
        ])
        for link, register, other in (
            ("Vydana_faktura", "Evidencia_vydanych_faktur", "Prijata_faktura"),
            ("Prijata_faktura", "Evidencia_prijatych_faktur", "Vydana_faktura"),
        ):
            self.assertEqual(fields[link]["field_type"], f"link({register})")
            carry, = tables[register]["carry"]
            self.assertEqual(carry["destination"], {"kind": "child", "table": "Uhrady", "link_column": link})
            self.assertEqual(carry["fields"][other]["rule"], "clear")
            self.assertEqual(carry["fields"]["Suma"]["rule"], "clear")
            self.assertEqual(carry["fields"]["Datum"]["rule"], "today")

    def test_connected_invoice_dates_and_manual_postings(self):
        prod11 = BLUEPRINT.parent.parent / "rok_2017_prod" / "rok_2017_prod11.kompress-profile.json"
        sales = json.loads(CONNECTIONS.read_text(encoding="utf-8"))
        production = json.loads(prod11.read_text(encoding="utf-8"))["profile"]
        order_date = {"Source": {"table": {"name": "Zakazka"}, "name": "Datum_vystavenia"}}
        for name, profile, posting in (("sales", sales, "fv"), ("production", production, None)):
            with self.subTest(profile=name):
                rule, = [r for r in profile["table_connections"] if r["name"] == "Faktúra zo Zákazky"]
                targets = {t["key"]: t for t in rule["groups"][0]["targets"]}
                fields = {p["column"]["name"]: p for p in targets["invoice"]["pairs"]}
                date = fields["Issue date"]
                if profile is sales:
                    self.assertEqual(date["value"], {"kind": order_date})
                else:
                    self.assertEqual(date["value"]["kind"]["Ask"]["initial"]["kind"], {"Today": {}})
                self.assertIn("Source", fields["Delivery date"]["value"]["kind"])
                actions = targets["posting"]
                self.assertEqual(actions["on_seal"][0]["value"]["kind"]["Fixed"]["kind"]["Text"], "fs")
                if posting is None:
                    self.assertNotIn("on_issue", actions)
                else:
                    self.assertTrue(rule["seal_source"])
                    self.assertEqual(actions["on_issue"][0]["value"]["kind"]["Fixed"]["kind"]["Text"], posting)

    def test_a_draft_only_copies_the_order_and_the_address_book(self):
        for name, tables, rules in sales_profiles():
            with self.subTest(profile=name):
                # A copied value is always locked on the target, also a blank one, so nothing has to ask for it.
                self.assertNotIn("lock_empty", json.dumps(rules))
                rule, = [r for r in rules if r["name"] == "Faktúra zo Zákazky"]
                invoice, = [t for g in rule["groups"] for t in g["targets"] if t["table"]["name"] == "einvoices"]
                kinds = {p["column"]["name"]: p["value"]["kind"] for p in invoice["pairs"]}
                self.assertEqual({kind for value in kinds.values() for kind in value}, {"Source"})
                self.assertEqual(kinds["Number"], {"Source": {"table": {"name": "Zakazka"}, "name": "C.Faktury"}})
                parties = {c: v for c, v in columns(tables["einvoices"]).items() if c.startswith(("Seller ", "Buyer "))
                           and v.get("linked_value", {}).get("link_column") in ("Seller", "Buyer")}
                self.assertEqual(len(parties), 28)
                # The XML carries the DIČ of the seller. The buyer has a place only for the electronic address.
                self.assertEqual(parties["Seller tax id"]["linked_value"], {"link_column": "Seller", "source_column": "DIC"})
                self.assertNotIn("Buyer tax id", columns(tables["einvoices"]))
                for column, value in parties.items():
                    self.assertEqual(set(value["linked_value"]), {"link_column", "source_column"}, column)
                    self.assertNotIn(column, kinds)

    def test_a_corrected_delivery_address_reaches_open_orders_and_their_drafts(self):
        for name, tables, rules in sales_profiles():
            with self.subTest(profile=name):
                self.assertTrue(tables["Dodacia_adresa"]["global"])
                address, order = columns(tables["Dodacia_adresa"]), columns(tables["Zakazka"])
                self.assertEqual(order["Dodacia_adresa"]["field_type"], "link(Dodacia_adresa)")
                self.assertEqual(order["Dodacia_adresa"]["where"], {"Firma": "Odberatel"})
                rule, = [r for r in rules if r["name"] == "Faktúra zo Zákazky"]
                # The connection follows the live values of its source, and issuing locks the order with them.
                self.assertTrue(rule["follow"])
                self.assertTrue(rule["seal_source"])
                target, = [t for g in rule["groups"] for t in g["targets"] if t["table"]["name"] == "einvoices"]
                draft = {p["column"]["name"]: p["value"] for p in target["pairs"]}
                invoice = columns(tables["einvoices"])
                for source, delivery in (
                    ("Nazov", "Delivery name"),
                    ("Ulica", "Delivery street"),
                    ("Mesto", "Delivery city"),
                    ("PSC", "Delivery postal code"),
                    ("Stat", "Delivery country"),
                ):
                    self.assertIn(source, address)
                    # Without a mode the value is live. A copy would keep the old address on open orders.
                    self.assertEqual(order[f"Dodanie {source}"]["linked_value"],
                                     {"link_column": "Dodacia_adresa", "source_column": source})
                    self.assertEqual(draft[delivery], {
                        "kind": {"Source": {"table": {"name": "Zakazka"}, "name": f"Dodanie {source}"}}})
                    self.assertEqual(invoice[delivery], {"name": delivery, "field_type": "text"})

    def test_orders_supply_outgoing_invoice_amounts_and_defaults(self):
        for name, tables, rules in sales_profiles():
            with self.subTest(profile=name):
                rule, = [
                    r for r in rules if r.get("follow") and r["source"]["name"] == "Zakazka"
                    and any(t["table"]["name"] == "einvoices" for g in r["groups"] for t in g["targets"])
                ]
                targets = {
                    t["table"]["name"]: {p["column"]["name"]: p["value"]["kind"] for p in t["pairs"]}
                    for group in rule["groups"] for t in group["targets"] if t["table"].get("global")
                }
                header = targets["einvoices"]
                order_scripts = {s["column"] for s in tables["Zakazka"]["scripts"]}
                for field, source in (
                    ("Line total", "Spolu bez DPH"),
                    ("Tax exclusive total", "Spolu bez DPH"),
                    ("Tax total", "Spolu DPH"),
                    ("Tax inclusive total", "Spolu s DPH"),
                    ("Payable amount", "Na uhradu"),
                ):
                    self.assertIn(source, order_scripts)
                    self.assertEqual(header[field]["Source"], {"table": {"name": "Zakazka"}, "name": source})
                self.assertEqual(header["Prepaid amount"]["Source"],
                                 {"table": {"name": "Zakazka"}, "name": "Uhradena suma"})
                # The order has no such amounts, so the draft leaves them empty and open.
                for field in ("Discount total", "Charge total", "Rounding amount"):
                    self.assertIn(field, columns(tables["einvoices"]))
                    self.assertNotIn(field, header)
                account = targets["einvoice_accounts"]
                self.assertEqual(columns(tables["Zakazka"])["Ucet_dodavatela"]["linked_value"],
                                 {"link_column": "Dodavatel", "source_column": "Ucet"})
                self.assertIn("Ucet_dodavatela", tables["Zakazka"]["hidden_from_forms"])
                # The XML has no place for the name of a bank.
                self.assertNotIn("Banka_dodavatela", json.dumps([tables, rules]))
                self.assertNotIn("Bank name", account)
                for field, source in (("Payment means", "Sposob_uhrady"), ("IBAN", "Ucet_dodavatela"),
                                      ("Payment ID", "VS")):
                    self.assertEqual(account[field]["Source"], {"table": {"name": "Zakazka"}, "name": source})
                self.assertNotIn("Account name", account)
                self.assertNotIn("Payment provider ID", account)
                line = targets["einvoice_lines"]
                self.assertIn("PC", {s["column"] for s in tables["Tovar"]["scripts"]})
                self.assertEqual(line["Unit"]["Source"], {"table": {"name": "Tovar"}, "name": "Jednotka"})
                self.assertEqual(line["Line amount"]["Source"], {"table": {"name": "Tovar"}, "name": "PC"})
                # Only suggested. The XML takes the unit of this quantity from the line, so without
                # a number it would carry an empty BaseQuantity.
                self.assertEqual(line["Price base quantity"]["Ask"]["initial"]["kind"]["Fixed"]["kind"], {"Decimal": "1"})
                for field, source in (("Taxable amount", "Zaklad"), ("Tax amount", "DPH")):
                    child = targets["einvoice_vat"][field]["Child"]
                    self.assertEqual(child["via"], {"table": {"name": "DPH_zakazky"}, "name": "Zakazka"})
                    self.assertEqual(child["column"]["name"], source)
                    rate, category = child["find"][0]["pairs"]
                    self.assertEqual(rate["column"]["name"], "Sadzba")
                    self.assertEqual(rate["value"]["kind"]["Source"], {"table": {"name": "Tovar"}, "name": "DPH %"})
                    self.assertEqual(category["column"]["name"], "Kategoria_DPH")
                    self.assertEqual(category["value"]["kind"]["Source"],
                                     {"table": {"name": "Tovar"}, "name": "Kategoria_DPH"})

    def test_the_invoice_takes_its_choices_from_the_order_and_the_goods(self):
        _, tables, rules = next(sales_profiles())
        rule, = [r for r in rules if r["name"] == "Faktúra zo Zákazky"]
        pairs = {(t["table"]["name"], p["column"]["name"]): p["value"]
                 for g in rule["groups"] for t in g["targets"] for p in t.get("pairs", [])}
        # Only the names of the item properties are written by the connection itself.
        self.assertEqual({key for key, value in pairs.items() if {"Fixed", "First"} & set(value["kind"])},
                         {("einvoice_line_properties", "Name")})
        for target, column, table, field in (
            ("einvoices", "Type code", "Zakazka", "Typ_dokladu"),
            ("einvoices", "Tax point date", "Zakazka", "Datum_danovej_povinnosti"),
            ("einvoice_accounts", "Payment means", "Zakazka", "Sposob_uhrady"),
            ("einvoice_vat", "VAT category", "Tovar", "Kategoria_DPH"),
            ("einvoice_lines", "Unit", "Tovar", "Jednotka"),
        ):
            with self.subTest(column=column):
                self.assertEqual(pairs[target, column], source_value(table, field))
                self.assertIn(field, columns(tables[table]))
                self.assertNotIn(field, {s["column"] for s in tables[table]["scripts"]})
        order, goods = columns(tables["Zakazka"]), columns(tables["Tovar"])
        # The invoice cannot exist without a type, so the order asks for it and suggests none.
        self.assertEqual(order["Typ_dokladu"], {"name": "Typ_dokladu", "field_type": "text", "required": True})
        self.assertEqual(allowed_values(tables["Zakazka"], "Typ_dokladu"),
                         allowed_values(tables["einvoices"], "Type code"))
        self.assertEqual(order["Datum_danovej_povinnosti"],
                         {"name": "Datum_danovej_povinnosti", "field_type": "date"})
        self.assertEqual(order["Sposob_uhrady"], {"name": "Sposob_uhrady", "field_type": "text"})
        self.assertEqual(allowed_values(tables["Zakazka"], "Sposob_uhrady"), {
            "values": ["1", "10", "30", "42", "48", "49", "54", "55", "58", "59"],
            "allow_empty": True, "case_insensitive": False,
        })
        self.assertEqual(columns(tables["Skladova_karta"])["Jednotka"], {"name": "Jednotka", "field_type": "text"})
        self.assertEqual(goods["Jednotka"]["linked_value"], {
            "link_column": "C.Karty", "source_column": "Jednotka", "mode": "Copied", "overridable": True,
        })

    def test_the_vat_category_starts_as_standard_on_the_card_and_explains_every_code(self):
        _, tables, _ = next(sales_profiles())
        card = tables["Skladova_karta"]
        self.assertEqual(columns(card)["Kategoria_DPH"], {"name": "Kategoria_DPH", "field_type": "text"})
        category, = [s for s in card["scripts"] if s["column"] == "Kategoria_DPH"]
        self.assertEqual(category["script"], '(begin "S")')
        self.assertEqual(category["enforcement"], "overridable")
        guide = category["description"]
        codes = allowed_values(card, "Kategoria_DPH")["values"]
        self.assertEqual(re.findall(r"\b([A-Z]+): ", guide), codes)
        self.assertNotRegex(guide, "[;—–]")

    def test_goods_copy_the_vat_category_of_the_card_and_may_change_it(self):
        _, tables, _ = next(sales_profiles())
        self.assertEqual(columns(tables["Tovar"])["Kategoria_DPH"], {"name": "Kategoria_DPH", "linked_value": {
            "link_column": "C.Karty", "source_column": "Kategoria_DPH", "mode": "Copied", "overridable": True,
        }})
        for table in ("Skladova_karta", "Tovar"):
            with self.subTest(table=table):
                self.assertEqual(allowed_values(tables[table], "Kategoria_DPH"), {
                    "values": ["S", "E", "AE", "K", "G", "O", "Z"], "allow_empty": True, "case_insensitive": False,
                })

    def test_a_prepayment_lowers_the_amount_to_pay(self):
        _, tables, rules = next(sales_profiles())
        order = tables["Zakazka"]
        self.assertEqual(columns(order)["Na uhradu"], order_money("Na uhradu"))
        # A blank prepayment leaves the whole amount to pay.
        due, = [s for s in order["scripts"] if s["column"] == "Na uhradu"]
        self.assertNotIn("enforcement", due)
        self.assertEqual(due["script"], (
            '(if (has-var? "Uhradena suma") (money-sub (steel_get_column "Spolu s DPH") (steel_get_column "Uhradena suma")) '
            '(steel_get_column "Spolu s DPH"))'
        ))
        rule, = [r for r in rules if r["name"] == "Faktúra zo Zákazky"]
        invoice, = [t for g in rule["groups"] for t in g["targets"] if t["table"]["name"] == "einvoices"]
        pairs = {p["column"]["name"]: p["value"] for p in invoice["pairs"]}
        self.assertEqual(pairs["Tax inclusive total"], source_value("Zakazka", "Spolu s DPH"))
        self.assertEqual(pairs["Prepaid amount"], source_value("Zakazka", "Uhradena suma"))
        self.assertEqual(pairs["Payable amount"], source_value("Zakazka", "Na uhradu"))

    def test_an_order_starts_in_the_currency_of_its_seller_and_may_change_it(self):
        _, tables, _ = next(sales_profiles())
        order = tables["Zakazka"]
        amounts = [c for c in order["columns"] if c.get("field_type") == "money"]
        self.assertEqual(amounts, [order_money(name) for name in (
            "Spolu bez DPH", "Spolu DPH", "Spolu s DPH", "Uhradena suma", "Na uhradu")])
        # The seller is a row of adresar, where the setup enters EUR once for each own firm.
        self.assertEqual(columns(order)["Dodavatel"], {"name": "Dodavatel", "field_type": "link(adresar)"})
        self.assertEqual(columns(tables["adresar"])["Currency code"], {"name": "Currency code", "field_type": "currency"})
        # The amounts create the column. The server refuses a second declaration and a formula for a currency.
        self.assertNotIn("Mena", columns(order))
        self.assertNotIn("Mena", {s["column"] for s in order["scripts"]})
        rule, = [v for v in order["validations"] if v["column"] == "Mena"]
        self.assertEqual(rule["changes"], {"required": True})
        self.assertNotIn("Mena", order["hidden_from_forms"])
        # A duplicated order keeps the currency.
        carry, = order["carry"]
        self.assertNotIn("Mena", carry["fields"])

    def test_sales_amounts_follow_the_order_and_stock_costs_stay_in_eur(self):
        _, tables, _ = next(sales_profiles())
        goods, vat = columns(tables["Tovar"]), columns(tables["DPH_zakazky"])
        self.assertEqual(goods["JPC"], money_of_the_order("JPC", "C.Zakazky", rounding=None))
        self.assertEqual(goods["PC"], money_of_the_order("PC", "C.Zakazky"))
        for name in ("Zaklad", "DPH", "Spolu"):
            self.assertEqual(vat[name], money_of_the_order(name, "Zakazka"))
        # The line of the tax row reads the amount live and brings its currency along.
        self.assertEqual(columns(tables["DPH_polozka"])["PC"],
                         {"name": "PC", "linked_value": {"link_column": "Polozka", "source_column": "PC"}})
        for table, name in (
            ("Skladova_karta", "Nakupna_cena"), ("Skladova_karta", "Hodnota"), ("Skladova_karta", "PC"),
            ("Prijem", "Cena"), ("Prijem", "Spolu"), ("Vydaj", "Spolu"), ("Tovar", "NC"),
        ):
            with self.subTest(table=table, column=name):
                column = columns(tables[table])[name]
                self.assertEqual((column["field_type"], column["currency"]), ("money", "EUR"))
                self.assertNotIn("row_currency", column)
        for table, name, link, source in (
            ("Tovar", "JNC", "C.Karty", "Nakupna_cena"), ("Vydaj", "Cena", "Karta", "PC"),
        ):
            with self.subTest(table=table, column=name):
                linked = columns(tables[table])[name]["linked_value"]
                self.assertEqual((linked["link_column"], linked["source_column"]), (link, source))

    def test_the_card_price_is_suggested_only_on_an_order_in_eur(self):
        _, tables, _ = next(sales_profiles())
        goods = tables["Tovar"]
        # The copy keeps the price of the day when the card was picked. The formula reads that copy, not the card.
        self.assertEqual(columns(goods)["JPC_karty"], {"name": "JPC_karty", "linked_value": {
            "link_column": "C.Karty", "source_column": "PC", "mode": "Copied",
        }})
        # The form calculates only from the fields it shows.
        self.assertNotIn("JPC_karty", goods["hidden_from_forms"])
        price, = [s for s in goods["scripts"] if s["column"] == "JPC"]
        self.assertEqual(price["enforcement"], "overridable")
        self.assertEqual(price["script"], (
            '(if (equal? (steel_get_column "C.Zakazky" "Mena") "EUR") (steel_get_column "JPC_karty") void)'
        ))
        self.assertNotRegex(price["description"], "[;—–]")

    def test_the_invoice_takes_the_currency_of_the_order_and_euro_records_take_only_eur(self):
        _, _, rules = next(sales_profiles())
        rules = {r["name"]: r for r in rules}
        pairs = {
            (rule, t["table"]["name"], p["column"]["name"]): p["value"]
            for rule in ("Faktúra zo Zákazky", "Výdaj tovaru")
            for g in rules[rule]["groups"] for t in g["targets"] for p in t.get("pairs", [])
        }
        self.assertEqual(pairs["Faktúra zo Zákazky", "einvoices", "Currency code"], source_value("Zakazka", "Mena"))
        for key, value in pairs.items():
            with self.subTest(pair=key):
                self.assertNotIn('"Text": "EUR"', json.dumps(value))
        # Copying another currency into a column in EUR would refuse the whole save.
        self.assertEqual({key for key, value in pairs.items() if IN_EUR in value.get("only_when", [])}, {
            ("Faktúra zo Zákazky", "Evidencia_vydanych_faktur", "Spolu"), ("Výdaj tovaru", "Vydaj", "Cena"),
        })
        self.assertEqual(pairs["Výdaj tovaru", "Vydaj", "Cena"],
                         {**source_value("Tovar", "JPC"), "only_when": [IN_EUR]})

    def test_vat_is_grouped_by_rate_and_category(self):
        _, tables, rules = next(sales_profiles())
        rules = {r["name"]: r for r in rules}
        goods = tables["Tovar"]
        categories = allowed_values(goods, "Kategoria_DPH")["values"]

        # Blank values never match, so lines without a category share the group named by a hyphen.
        self.assertEqual(columns(goods)["Skupina_DPH"], {"name": "Skupina_DPH", "field_type": "text"})
        self.assertIn("Skupina_DPH", goods["hidden_from_forms"])
        group, = [s for s in goods["scripts"] if s["column"] == "Skupina_DPH"]
        self.assertEqual(group["script"], '(if (has-var? "Kategoria_DPH") (steel_get_column "Kategoria_DPH") "-")')
        self.assertNotIn("-", categories)

        totals = tables["DPH_zakazky"]
        self.assertEqual(columns(totals)["Kategoria_DPH"], {"name": "Kategoria_DPH", "field_type": "text"})
        self.assertEqual(totals["row_display_columns"], ["Sadzba", "Kategoria_DPH"])
        own, = [t for g in rules["DPH zo Zákazky"]["groups"] for t in g["targets"] if t["key"] == "own_vat"]
        key = [
            {"column": {"name": "Zakazka"}, "value": source_value("Tovar", "C.Zakazky")},
            {"column": {"name": "Sadzba"}, "value": source_value("Tovar", "DPH %")},
            {"column": {"name": "Kategoria_DPH"}, "value": source_value("Tovar", "Skupina_DPH")},
        ]
        self.assertEqual(own["find"], [{"pairs": key}])
        self.assertEqual(own["pairs"], key)

        vat, = [t for g in rules["Faktúra zo Zákazky"]["groups"] for t in g["targets"] if t["key"] == "vat"]
        invoice = {"column": {"name": "Invoice"}, "value": {"kind": {"Row": "invoice"}}}
        rate = {"column": {"name": "VAT rate"}, "value": source_value("Tovar", "DPH %")}
        category = {"column": {"name": "VAT category"}, "value": source_value("Tovar", "Kategoria_DPH")}
        chosen = {"table": {"name": "Tovar"}, "name": "Kategoria_DPH"}
        # Category O has no rate in the eFaktura, so its row is found by the category alone.
        self.assertEqual(vat["find"], [
            {"pairs": [invoice, rate, category]},
            {"only_when": [{"column": chosen, "values": ["O"]}], "pairs": [invoice, category]},
        ])
        pairs = {p["column"]["name"]: p["value"] for p in vat["pairs"]}
        self.assertEqual(pairs["VAT rate"], {**rate["value"], "only_when": [{
            "column": {"table": {"name": "Tovar"}, "name": "Skupina_DPH"},
            "values": ["-", *(c for c in categories if c != "O")],
        }]})
        # The standard and the zero rate must not carry a reason.
        self.assertIn("Ask", pairs["Exemption reason"]["kind"])
        self.assertEqual(pairs["Exemption reason"]["only_when"], [{
            "column": chosen, "values": [c for c in categories if c not in ("S", "Z")],
        }])

    def test_order_numbers_reach_the_invoice_without_a_fallback(self):
        for name, tables, rules in sales_profiles():
            with self.subTest(profile=name):
                rule, = [r for r in rules if r["name"] == "Faktúra zo Zákazky"]
                header, = [t for g in rule["groups"] for t in g["targets"] if t["table"]["name"] == "einvoices"]
                for field, source in (("Order reference", "Obj"), ("Sales order reference", "ObjObj")):
                    self.assertIn(source, columns(tables["Zakazka"]))
                    self.assertIn(field, columns(tables["einvoices"]))
                    pair, = [p for p in header["pairs"] if p["column"]["name"] == field]
                    self.assertEqual(pair["value"], {
                        "kind": {"Source": {"table": {"name": "Zakazka"}, "name": source}}})
                self.assertNotIn("Buyer reference", [p["column"]["name"] for p in header["pairs"]])

    def test_expiry_is_text_from_the_stock_card_to_the_invoice(self):
        for name, tables, rules in sales_profiles():
            with self.subTest(profile=name):
                self.assertEqual(columns(tables["Skladova_karta"])["Expiracia"]["field_type"], "text")
                goods = columns(tables["Tovar"])
                self.assertEqual(goods["Expiracia"]["linked_value"],
                                 {"link_column": "C.Karty", "source_column": "Expiracia", "mode": "Copied"})
                self.assertNotIn("Expiracia_text", goods)
                target, = [t for r in rules for g in r["groups"] for t in g["targets"] if t["key"] == "expiry"]
                pairs = {p["column"]["name"]: p["value"] for p in target["pairs"]}
                source = {"table": {"name": "Tovar"}, "name": "Expiracia"}
                self.assertEqual(pairs["Value"]["kind"]["Source"], source)
                for field in ("Name", "Value"):
                    self.assertEqual(pairs[field]["only_when"], [{"column": source, "filled": True}])

    def test_the_product_has_an_optional_ean_of_digits_and_a_free_sukl_code(self):
        _, tables, _ = next(sales_profiles())
        catalogue = tables["Sk_Osnova"]
        for name in ("EAN", "SUKL_kod"):
            self.assertEqual(columns(catalogue)[name], {"name": name, "field_type": "text"})
        # The ŠÚKL code is free text, only the EAN has a rule. A blank EAN is allowed.
        rule, = catalogue["validations"]
        self.assertEqual(rule["column"], "EAN")
        self.assertEqual(set(rule["changes"]), {"limits", "pattern"})
        # The server compares a shared table with its stored form, so every field is written out.
        # The count mode 1 is characters, the position 3 is from the start and the constraint 2 is digits.
        self.assertEqual(rule["changes"]["limits"], {"min": 8, "max": 14, "warn_at": None, "count_mode": 1})
        pattern = rule["changes"]["pattern"]
        self.assertEqual(pattern["rules"], [{
            "position": {"kind": 3, "single": 0, "start": 0, "end": 0, "positions": []},
            "constraint": {"kind": 2, "exact": None, "one_of": [], "regex": None},
        }])
        self.assertTrue(pattern["description"].startswith("8, 12, 13 alebo 14 číslic"))
        self.assertNotRegex(pattern["description"], "[;—–]")

    def test_the_ean_reaches_the_invoice_line_live_and_without_a_fallback(self):
        _, tables, rules = next(sales_profiles())
        # Without a mode the value is live, the same way as the name of the product.
        for table, link, target in (("Skladova_karta", "C.Tovaru", "Sk_Osnova"), ("Tovar", "C.Karty", "Skladova_karta")):
            with self.subTest(table=table):
                fields = columns(tables[table])
                self.assertEqual(fields[link]["field_type"], f"link({target})")
                for name in ("Tovar", "EAN"):
                    self.assertEqual(fields[name], {
                        "name": name, "linked_value": {"link_column": link, "source_column": name}})
        rule, = [r for r in rules if r["name"] == "Faktúra zo Zákazky"]
        self.assertTrue(rule["follow"])
        self.assertTrue(rule["seal_source"])
        line, = [t for g in rule["groups"] for t in g["targets"] if t["table"]["name"] == "einvoice_lines"]
        pair, = [p for p in line["pairs"] if p["column"]["name"] == "EAN"]
        self.assertEqual(pair, {"column": {"name": "EAN"}, "value": source_value("Tovar", "EAN")})

    def test_the_sukl_code_never_leaves_the_product(self):
        blueprint = json.loads(BLUEPRINT.read_text(encoding="utf-8"))
        catalogue, = [t for t in blueprint["tables"] if t["name"] == "Sk_Osnova"]
        catalogue["columns"] = [c for c in catalogue["columns"] if c["name"] != "SUKL_kod"]
        self.assertNotIn("SUKL", json.dumps(blueprint).upper())
        others = [CONNECTIONS, *BLUEPRINT.parent.glob("*.typ"), *BLUEPRINT.parent.glob("*.txt")]
        self.assertEqual({path.suffix for path in others}, {".json", ".typ", ".txt"})
        for path in others:
            with self.subTest(file=path.name):
                self.assertNotRegex(path.read_text(encoding="utf-8").upper(), "SUKL|ŠÚKL")

    def test_stock_card_vat_rate_choices_are_zero_five_nineteen_and_twenty_three(self):
        for name, tables, _ in sales_profiles():
            with self.subTest(profile=name):
                card = tables["Skladova_karta"]
                vat = columns(card)["DPH %"]
                self.assertEqual(vat["field_type"], "numeric")
                self.assertTrue(vat["required"])
                validation, = [v for v in card["validations"] if v["column"] == "DPH %"]
                self.assertEqual(validation["changes"]["allowed_values"], {
                    "values": ["0", "5", "19", "23"],
                    "allow_empty": False,
                    "case_insensitive": False,
                })

    def test_invoice_layouts_keep_each_payment_together_and_omit_fixed_claims(self):
        for name in ("faktura.txt", "faktura_eu.txt", "faktura_eu2.txt"):
            with self.subTest(layout=name):
                source = BLUEPRINT.with_name(name).read_text(encoding="utf-8")
                payments = re.findall(r"{{\s*#accounts\s*}}(.*?){{\s*/accounts\s*}}", source, re.S)
                self.assertEqual(len(payments), 1)
                self.assertCountEqual(
                    re.findall(r"{{\s*einvoice_accounts\.([^}:]+?)(?::\d+)?\s*}}", payments[0]),
                    ["Payment means", "Payment ID", "IBAN", "Payment provider ID", "Account name"],
                )
                self.assertNotIn("einvoice_accounts.", source.replace(payments[0], ""))
                for text in ("Banka", "DIC", "0008", "Ceska republika", "par.43",
                             "Osobou povinnou", "SEPA creditor ID"):
                    self.assertNotIn(text, source)

    def test_order_prepayment_fields_are_optional_and_clear_on_copy(self):
        for name, tables, _ in sales_profiles():
            with self.subTest(profile=name):
                order = tables["Zakazka"]
                fields = columns(order)
                start = list(fields).index("Spolu s DPH") + 1
                self.assertEqual(list(fields)[start:start + 2], ["Uhradena suma", "Cislo predfaktury"])
                self.assertEqual(fields["Uhradena suma"], order_money("Uhradena suma"))
                self.assertEqual(fields["Cislo predfaktury"]["field_type"], "text")
                self.assertNotIn("K uhrade", fields)
                carry, = order["carry"]
                for field in ("Uhradena suma", "Cislo predfaktury"):
                    self.assertFalse(fields[field].get("required", False))
                    self.assertNotIn(field, {s["column"] for s in order["scripts"]})
                    self.assertEqual(carry["fields"][field]["rule"], "clear")

    def test_a_new_order_waits_for_its_invoice_number(self):
        for name, tables, _ in sales_profiles():
            with self.subTest(profile=name):
                order = tables["Zakazka"]
                self.assertEqual(columns(order)["C.Faktury"], {"name": "C.Faktury", "field_type": "text"})
                self.assertNotIn("C.Faktury", {s["column"] for s in order["scripts"]})
                carry, = order["carry"]
                self.assertEqual(carry["fields"]["C.Faktury"], {"rule": "clear"})
                self.assertEqual(carry["fields"]["C.Zakazky"], {"rule": "increment", "source": "C.Zakazky"})

    def test_order_dates_follow_through_to_invoicing_and_clear_on_copy(self):
        dates = {"Datum_dodania", "Datum_vystavenia", "Datum_splatnosti"}
        for name, tables, rules in sales_profiles():
            with self.subTest(profile=name):
                order = tables["Zakazka"]
                for removed in ("Datum_potvrdenia", "Datum_zabalenia"):
                    self.assertNotIn(removed, json.dumps([tables, rules]))
                self.assertEqual({c for c in columns(order) if c.startswith("Datum_")},
                                 dates | {"Datum_danovej_povinnosti"})
                target, = [
                    t for rule in rules if rule.get("follow") and rule["source"]["name"] == "Zakazka"
                    for group in rule["groups"] for t in group["targets"]
                    if t["table"]["name"] == "Fakturacia" and t.get("can_create")
                ]
                pairs = {p["column"]["name"]: p for p in target["pairs"]}
                carry, = order["carry"]
                # The tax point goes only to the invoice, issuing does not wait for it.
                self.assertEqual(carry["fields"]["Datum_danovej_povinnosti"]["rule"], "clear")
                self.assertNotIn("Datum_danovej_povinnosti", columns(tables["Fakturacia"]))
                for date in dates:
                    self.assertEqual(carry["fields"][date]["rule"], "clear")
                    self.assertEqual(columns(tables["Fakturacia"])[date]["field_type"], "date")
                    self.assertEqual(pairs[date]["value"]["kind"]["Source"],
                                     {"table": {"name": "Zakazka"}, "name": date})

    def test_order_states_follow_actions(self):
        states = ["e", "os", "s", "fs", "fv"]
        for name, tables, _ in sales_profiles():
            with self.subTest(profile=name):
                self.assertEqual(columns(tables["Zakazka"])["Stav"]["field_type"],
                                 "enum_ledger(e, os, s, fs!, fv!)")
                invoicing = tables["Fakturacia"]
                aliases = invoicing["option_aliases"]["Stav"]
                self.assertEqual([a["canonical_value"] for a in aliases], states)
                validation, = [v for v in invoicing["validations"] if v["column"] == "Stav"]
                self.assertEqual(validation["changes"]["allowed_values"]["values"], states)
                state, = [s for s in invoicing["scripts"] if s["column"] == "Stav"]
                self.assertEqual(state["enforcement"], "overridable")
                self.assertEqual(state["script"], '(begin "e")')

    def test_all_scripts_start_with_an_opening_parenthesis(self):
        for name, tables, _ in sales_profiles():
            for table_name, table in tables.items():
                for script in table.get("scripts", []):
                    with self.subTest(profile=name, table=table_name, column=script["column"]):
                        self.assertTrue(script["script"].lstrip().startswith("("))

    def test_dispatch_needs_only_delivery_and_closing_needs_all_invoice_inputs(self):
        for name, tables, _ in sales_profiles():
            with self.subTest(profile=name):
                invoicing = tables["Fakturacia"]
                validation, = [v for v in invoicing["validations"] if v["column"] == "Datumy_zakazky"]
                self.assertEqual(validation["changes"]["allowed_values"]["values"], ["ano"])
                self.assertFalse(validation["changes"]["allowed_values"]["allow_empty"])
                check, = [s for s in invoicing["scripts"] if s["column"] == "Datumy_zakazky"]
                self.assertEqual(check["script"], (
                    '(if (string=? (steel_get_column "Stav") "os") '
                    '(if (has-var? "Datum_dodania") "ano" "Chýba Datum_dodania") '
                    '(if (member (steel_get_column "Stav") (list "fs" "fv")) '
                    '(if (has-var? "Datum_dodania") (if (has-var? "Datum_vystavenia") (if (has-var? "Datum_splatnosti") '
                    '(if (has-var? "C.Faktury") (if (string=? (trim (steel_get_column "C.Faktury")) "") "Chýba C.Faktury" '
                    '(if (has-var? "Dodavatel") "ano" "Chýba Dodavatel")) "Chýba C.Faktury") '
                    '"Chýba Datum_splatnosti") "Chýba Datum_vystavenia") "Chýba Datum_dodania") "ano"))'
                ))

    def test_drafts_start_at_a_new_order_and_dispatch_waits_for_delivery(self):
        _, _, rules = next(sales_profiles())
        rules = {r["name"]: r for r in rules}
        self.assertEqual(rules["Faktúra zo Zákazky"]["conditions"],
                         [{"column": {"name": "Stav"}, "values": ["e", "os"]}])
        dispatch = rules["Výdaj tovaru"]
        self.assertEqual(dispatch["conditions"], [
            {"column": {"name": "Stav"}, "values": ["e"]},
            {"column": {"name": "Datum_dodania"}, "filled": True},
        ])
        success = dispatch["button"]["on_success"]
        self.assertEqual(success["column"], {"table": {"name": "Fakturacia"}, "name": "Stav"})
        self.assertEqual(success["value"], {"kind": {"Fixed": {"kind": {"Text": "os"}}}})

    def test_only_receipts_and_issues_post_stock_without_reservations(self):
        for name, tables, rules in sales_profiles():
            with self.subTest(profile=name):
                for removed in ("Rezervacia", "Rezervovane", "Volne", "Remaining"):
                    self.assertNotIn(removed, json.dumps([tables, rules]))
                card = tables["Skladova_karta"]
                self.assertTrue(columns(card)["Pocet_MJ"]["quantity_ledger"])
                self.assertEqual(card["lifecycle_policy"]["nonnegative_ledger_columns"], ["Pocet_MJ"])
                postings = [
                    (table, c["name"], p["link_column"], p.get("direction", "add"))
                    for table, definition in tables.items() for c in definition["columns"]
                    for p in c.get("ledger_postings", []) if p["target_column"] == "Pocet_MJ"
                ]
                self.assertCountEqual(postings, [
                    ("Prijem", "Pocet_MJ", "Karta", "add"),
                    ("Vydaj", "Pocet_MJ", "Karta", "subtract"),
                ])
                for rule in rules:
                    for group in rule["groups"]:
                        if any(t["table"]["name"] == "Vydaj" for t in group["targets"]):
                            self.assertFalse(rule.get("follow"))
                            self.assertEqual(rule["button"]["stock"]["owner"]["name"], "Zakazka")
                issue = columns(tables["Vydaj"])
                self.assertEqual(issue["Zakazka"]["field_type"], "link(Zakazka)")
                self.assertFalse(issue["Zakazka"].get("required", False))
                self.assertTrue(issue["Karta"]["required"])
                self.assertTrue(issue["Pocet_MJ"]["required"])

    def test_receipts_copy_invoice_quantity_and_unit_price(self):
        _, _, rules = next(sales_profiles())
        lines = {"name": "received_lines", "global": True}
        goods, = [
            group for rule in rules
            if rule["source"] == {"name": "received_invoices", "global": True}
            for group in rule["groups"] if group.get("each", {}).get("table") == lines
        ]
        targets = {t["table"]["name"]: t for t in goods["targets"]}
        pairs = {p["column"]["name"]: p["value"] for p in targets["Prijem"]["pairs"]}
        for field, source in (("Pocet_MJ", "Quantity"), ("Cena", "Unit price")):
            self.assertEqual(pairs[field], {"kind": {"Source": {"table": lines, "name": source}}})

    def test_receipts_match_products_by_supplier_code_unit_and_optional_pack_size(self):
        _, tables, rules = next(sales_profiles())
        goods, = [
            group for rule in rules if rule["name"] == "Príjem tovaru"
            for group in rule["groups"] if group["key"] == "goods"
        ]
        targets = {target["table"]["name"]: target for target in goods["targets"]}
        memory = targets["Sk_Osnova"]["remember"]
        self.assertEqual(memory["table"]["name"], "Prevod_tovaru")
        key = ["Dodavatel", "Kod_dodavatela", "Jednotka", "Kusov_v_baleni"]
        mapping = tables["Prevod_tovaru"]
        self.assertEqual(mapping["unique_groups"], [{"columns": key}])
        fields = columns(mapping)
        self.assertTrue(all(fields[name]["required"] for name in key[:3]))
        self.assertEqual(fields["Kusov_v_baleni"]["field_type"], "int")
        self.assertFalse(fields["Kusov_v_baleni"].get("required", False))
        self.assertEqual([k["column"]["name"] for k in memory["keys"]], key)
        self.assertEqual(memory["keys"][-1]["value"]["kind"],
                         {"Ask": {"key": "pieces", "label": "Kusov v balení"}})
        self.assertEqual(memory["row"]["name"], "Tovar")
        self.assertEqual(fields["Tovar"]["field_type"], "link(Sk_Osnova)")
        self.assertFalse(memory.get("inputs"))
        for table, field, source in (("Skladova_karta", "C.Tovaru", "Sk_Osnova"),
                                     ("Prijem", "Karta", "Skladova_karta")):
            pair, = [p for p in targets[table]["pairs"] if p["column"]["name"] == field]
            self.assertEqual(pair["value"]["kind"], {"Row": targets[source]["key"]})


if __name__ == "__main__":
    unittest.main()

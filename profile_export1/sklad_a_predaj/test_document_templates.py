"""Print the shipped Typst documents and read every line and warning back from the Typst compiler."""

import copy
from datetime import date, timedelta
import json
from pathlib import Path
import re
import shutil
import subprocess
import tempfile
import textwrap
import unittest


SALES = Path(__file__).resolve().parent
WIDTH = 75
IBAN = "SK31 1200 0000 1987 4263 7541"
OTHER_IBAN = "SK08 0900 0000 0001 2312 3123"


def money(amount, currency="EUR"):
    return {"amount": amount, "currency": currency}


def rows(table, *values):
    return [{table: value} for value in values]


def account(iban, **changes):
    return {"IBAN": iban.replace(" ", ""), "Payment ID": "2026000123", "Payment means": "30", "Payment means text": None,
            "Account name": None, "Payment provider ID": None} | changes


def tax(category, rate, reason=None, code=None):
    return {"VAT category": category, "VAT rate": rate, "Taxable amount": money("95.00"),
            "Tax amount": money("0.00"), "Exemption reason": reason, "Exemption reason code": code}


# Two chairs for 50.00 with a discount of 5.00, 21.85 of VAT and 16.85 already paid.
INVOICE = {
    "einvoices": {
        "Number": "2026000123", "Type code": "380", "Issue date": "2026-12-28", "Tax point date": "2026-12-26",
        "Delivery date": "2026-12-27", "Due date": "2027-01-11", "Order reference": "OBJ-7",
        "Delivery note": "DL-55", "Note": None, "Payee name": None,
        "Seller name": "Predajca, s.r.o.", "Seller street": "Moyzesova 3", "Seller postal code": "811 05",
        "Seller city": "Bratislava", "Seller country": "SK", "Seller registration id": "12345678",
        "Seller vat id": "SK2120000773", "Seller tax id": "2120000773",
        "Seller electronic address": "2120000773", "Seller electronic address scheme": "0245",
        "Seller legal information": "Mestský súd Bratislava III, vložka 1/B",
        "Seller telephone": "+421944111111", "Seller contact": "Ján Novák",
        "Buyer name": "Kupec, a.s.", "Buyer street": "Dlhá 1", "Buyer postal code": "949 01",
        "Buyer city": "Nitra", "Buyer country": "SK", "Buyer registration id": "87654321",
        "Buyer vat id": "SK2020000001", "Buyer electronic address": "2020000001", "Buyer electronic address scheme": "0245",
        "Buyer telephone": "+421900222222", "Buyer contact": "Eva Malá",
        "Delivery name": "Sklad Nitra", "Delivery street": "Poľná 5", "Delivery postal code": "949 05",
        "Delivery city": "Nitra", "Delivery country": "SK",
        "Tax exclusive total": money("95.00"), "Tax total": money("21.85"), "VAT in EUR": None,
        "Tax inclusive total": money("116.85"), "Prepaid amount": money("16.85"),
        "Rounding amount": money("0.00"), "Payable amount": money("100.00"),
    },
    "einvoice_references": [],
    "einvoice_accounts": rows("einvoice_accounts", account(IBAN, **{"Payment provider ID": "TATRSKBX"})),
    "einvoice_discounts": [],
    "einvoice_lines": [{
        "einvoice_lines": {
            "Seller item ID": "1001", "Item": "Dubová stolička", "Quantity": "2", "Unit": "H87",
            "Unit price": money("50.00"), "Price base quantity": "1", "VAT rate": "23.00",
        },
        "einvoice_line_properties": rows("einvoice_line_properties", {"Name": "Šarža", "Value": "ŽLT-01"}),
        "einvoice_line_discounts": rows(
            "einvoice_line_discounts", {"Charge": False, "Reason": "vernostná", "Amount": money("5.00")}),
    }],
    "einvoice_vat": rows("einvoice_vat", tax("S", "23.00") | {"Tax amount": money("21.85")}),
}


def invoice(changes=(), **lists):
    data = copy.deepcopy(INVOICE)
    data["einvoices"].update(changes)
    for name, values in lists.items():
        data[name] = rows(name, *values)
    return data


def with_everything():
    """The invoice with a value in every optional place of the XML that a person reads."""
    data = invoice({
        "Buyer reference": "NAKUP-12", "Contract reference": "ZML-7", "Project reference": "PRJ-3",
        "Receipt reference": "PRI-9", "Tender reference": "VO-2026-4", "Delivery location ID": "8581234567890",
        "Period start": "2026-12-01", "Period end": "2026-12-31", "Buyer email": "nakup@kupec.sk",
        "Buyer electronic address": "ATU12345678", "Buyer electronic address scheme": "9914",
        "Payee name": "Faktor, a.s.", "Payee registration ID": "11223344", "Payee identifier": "FAK-1",
        "SEPA creditor ID": "SK07ZZZ70000000022", "Note": "Prvý riadok\nDruhý riadok\r\n\n  Tretí  riadok",
    }, einvoice_accounts=[
        account(IBAN, **{"Payment provider ID": "TATRSKBX"}),
        account(OTHER_IBAN, **{"Payment ID": "778899", "Payment means": "59", "Mandate reference": "MANDAT-5",
                               "Debited account": "SK9811000000002918599669"}),
        account("", **{"Payment ID": None, "Payment means": "48", "Card last 4 to 6 digits": "1234",
                       "Card network ID": "VISA", "Card holder": "Eva Malá"}),
    ], einvoice_attachments=[
        {"Document ID": "OBJ-7", "File name": "objednavka.pdf", "Description": "Objednávka", "URI": "https://kupec.example/obj-7"},
        {"Document ID": "OBJEKT-1", "Document type code": "130"},
    ], einvoice_discounts=[
        {"Charge": True, "Reason": "doprava", "Reason code": "FC", "Percent": "2.50", "Base amount": money("100"),
         "Amount": money("2.50")},
    ])
    line = data["einvoice_lines"][0]
    line["einvoice_lines"].update({
        "Description": "Masív, lakovaná", "Line note": "Krehký tovar", "EAN": "8586000000017", "Origin country": "SK",
        "Buyer item ID": "K-77", "Order line reference": "3", "Period start": "2026-12-01", "Period end": "2026-12-31",
        "Line amount": money("95.00"), "VAT category": "S",
    })
    line["einvoice_line_codes"] = rows(
        "einvoice_line_codes", {"Code": "94016100", "Scheme": "TSP"}, {"Code": "39112000", "Scheme": "STI"})
    line["einvoice_line_discounts"][0]["einvoice_line_discounts"].update({
        "Reason code": "95", "Percent": "5.00", "Base amount": money("100.00")})
    return data


@unittest.skipUnless(shutil.which("typst"), "requires the typst command")
class DocumentTemplates(unittest.TestCase):
    def printed(self, template, data):
        """The lines of every page and the warnings above the preview."""
        with tempfile.TemporaryDirectory() as folder:
            folder = Path(folder)
            shutil.copy(SALES / template, folder)
            (folder / "data.json").write_text(json.dumps(data), encoding="utf-8")
            (folder / "main.typ").write_text(
                f'#import "{template}": kompress_render\n#kompress_render(json("data.json"))\n', encoding="utf-8")

            def query(selector, field):
                run = subprocess.run(["typst", "query", "main.typ", selector, "--field", field],
                                     cwd=folder, capture_output=True, encoding="utf-8")
                self.assertEqual(run.returncode, 0, run.stderr)
                return json.loads(run.stdout)

            pages = [text.split("\n") for text in query("raw", "text")]
            warnings = query("<kompress-warning>", "value")
        for line in (line for page in pages for line in page):
            self.assertLessEqual(len(line), WIDTH, line)
            self.assertNotRegex(line, "[;–—]")
        return pages, warnings

    def one_page(self, template, data, *gaps):
        pages, warnings = self.printed(template, data)
        self.assertEqual(warnings, ["Chýbajú údaje: " + ", ".join(gaps)] if gaps else [])
        self.assertEqual(len(pages), 1)
        return pages[0]

    def assertLines(self, lines, *expected):
        for line in expected:
            self.assertIn(line, lines)

    def assertBlock(self, lines, *expected):
        """The lines stand directly below each other."""
        self.assertIn(expected[0], lines)
        start = lines.index(expected[0])
        self.assertEqual(lines[start:start + len(expected)], list(expected))

    def test_empty_drafts_print_one_page_and_name_every_gap(self):
        empty = {
            "einvoices": {"Number": None, "Issue date": "", "Seller": None, "Buyer": None},
            "einvoice_accounts": [], "einvoice_references": [], "einvoice_discounts": [],
            "einvoice_lines": [], "einvoice_vat": [],
        }
        for template, gaps in {
            "invoice.typ": (
                "číslo faktúry", "názov predávajúceho", "názov kupujúceho", "dátum vyhotovenia",
                "dátum splatnosti", "základ DPH spolu", "DPH spolu", "suma na úhradu", "položky faktúry",
                "rozpis DPH", "adresa predávajúceho", "adresa kupujúceho", "IČ DPH predávajúceho", "dátum dodania",
                "typ dokladu",
            ),
            "proforma.typ": (
                "číslo predfaktúry", "názov predávajúceho", "adresa predávajúceho", "názov kupujúceho",
                "adresa kupujúceho", "dátum vyhotovenia", "dátum splatnosti", "suma na úhradu", "IBAN",
                "variabilný symbol", "položky predfaktúry",
            ),
            "delivery_note.typ": (
                "číslo dodacieho listu", "názov dodávateľa", "adresa dodávateľa", "názov odberateľa",
                "adresa dodania", "dátum dodania", "položky dodacieho listu",
            ),
        }.items():
            for data in ({}, empty):
                with self.subTest(template=template, data=data):
                    self.one_page(template, data, *gaps)

    def test_lines_without_numbers_are_named(self):
        data = invoice()
        data["einvoice_lines"].append({"einvoice_lines": {
            "Item": None, "Quantity": None, "Unit price": None, "VAT rate": None}})
        self.one_page("invoice.typ", data, "množstvo položky", "cena položky", "sadzba DPH položky")
        self.one_page("proforma.typ", data, "množstvo položky", "cena položky")
        self.one_page("delivery_note.typ", data, "množstvo položky")

    def test_invoice_prints_every_part_in_its_column(self):
        lines = self.one_page("invoice.typ", invoice())
        self.assertLines(
            lines,
            " " * 22 + "FAKTÚRA č.: 2026000123    VS :2026000123",
            f"{'Predávajúci:':17}{'IČO:':6}{'12345678':11}Daňová povinnosť :26-12-26",
            f"{'DIČ:2120000773':34}Dátum vyhotovenia:28-12-26 Splatná  14dní",
            f"{'IČ DPH:SK2120000773':34}Dátum dodania    :27-12-26 do 11-01-27",
            "sídlo: Predajca, s.r.o., Moyzesova 3, 811 05 Bratislava",
            f"č.účtu-IBAN: {IBAN}, BIC: TATRSKBX",
            f"{'Kupujúci  :':21}{'IČO:':8}{'87654321':11}|    Poštová adresa kupujúceho:",
            f"{'DIČ:2020000001,':19}IČ DPH:SK2020000001  |",
            f"{'1001 23 Dubová stolička':31}{'ŽLT-01':21}{'KS':11}50.00{'2':>7}",
            " " * 8 + "Zľava, vernostná: -5.00",
            f"{'23%':>43}{'95.00':>13}{'21.85':>13}",
            f"{'Spolu':>43}{'95.00':>13}{'21.85':>13}",
            f"{'Spolu s DPH':>43}{'116.85':>13}",
            f"{'Preddavok':>43}{'-16.85':>13}",
            f"{'| K úhrade':>43}{'100.00':>13} EUR{'|':>11}",
            f"{'Vyhotovil: Ján Novák':33}|{'_' * 36}|",
            " " * 42 + "Pečiatka a podpis predávajúceho:",
            "tel.kontakt: +421944111111",
        )
        text = "\n".join(lines)
        self.assertIn("spôsob úhrady: PREVOD", text)
        for absent in ("KS 0008", "Mena:", "DPH v EUR", "Zaokrúhlenie", "Príjemca platby", "banka:", "účet:",
                       "eFaktúra", "e-mail", "Platobné podmienky", "Prílohy"):
            self.assertNotIn(absent, text)

    def test_a_tax_id_is_printed_only_when_the_xml_carries_it(self):
        for changes, seller, buyer in (
            ({"Seller tax id": "2120000999"}, "2120000999", "2020000001,"),
            ({"Seller tax id": None}, "2120000773", "2020000001,"),
            ({"Seller tax id": "", "Seller electronic address scheme": "9950"}, "", "2020000001,"),
            ({"Seller tax id": None, "Seller electronic address": None}, "", "2020000001,"),
            ({"Buyer electronic address": "ATU12345678", "Buyer electronic address scheme": "9914"}, "2120000773", ""),
            ({"Buyer electronic address scheme": None}, "2120000773", ""),
            ({"Buyer electronic address": None}, "2120000773", ""),
        ):
            # No XML has a place for this column, so its value never reaches the paper.
            data = invoice({"Buyer tax id": "2020000999"} | changes)
            for template in ("invoice.typ", "proforma.typ", "delivery_note.typ"):
                with self.subTest(template=template, changes=changes):
                    lines = self.one_page(template, data)
                    self.assertEqual([line[4:19].strip() for line in lines if line.startswith("DIČ:")], [seller, buyer])
                    self.assertNotIn("2020000999", "\n".join(lines))

    def test_no_date_stands_in_for_another_date(self):
        seller = f"{'Predávajúci:':17}{'IČO:':6}{'12345678':11}Daňová povinnosť :"
        lines = self.one_page("invoice.typ", invoice({"Tax point date": None}))
        self.assertLines(lines, seller, f"{'IČ DPH:SK2120000773':34}Dátum dodania    :27-12-26 do 11-01-27")
        lines = self.one_page("invoice.typ", invoice({"Delivery date": None}))
        self.assertLines(lines, seller + "26-12-26", f"{'IČ DPH:SK2120000773':61}do 11-01-27")
        lines = self.one_page("invoice.typ", invoice({"Delivery date": None, "Tax point date": None}), "dátum dodania")
        self.assertLines(lines, seller)
        self.assertEqual("\n".join(lines).count("28-12-26"), 1)
        # The due date stays readable before the invoice has its day of issue.
        lines = self.one_page("invoice.typ", invoice({"Issue date": None}), "dátum vyhotovenia")
        self.assertLines(lines, f"{'IČ DPH:SK2120000773':34}Dátum dodania    :27-12-26 do 11-01-27")

    def test_a_foreign_currency_prints_the_vat_in_euros(self):
        totals = {name: money("1000.00", "CZK") for name in ("Tax exclusive total", "Tax total", "Payable amount")}
        lines = self.one_page("invoice.typ", invoice(totals | {"VAT in EUR": money("21.85")}))
        self.assertLines(
            lines,
            f"{'IČ DPH:SK2120000773':21}{'Mena: CZK':13}Dátum dodania    :27-12-26 do 11-01-27",
            f"{'DPH v EUR':>43}{'21.85 EUR':>30}",
        )
        self.one_page("invoice.typ", invoice(totals), "DPH v eurách")

    def test_discounts_and_charges_carry_their_sign(self):
        data = invoice({"Prepaid amount": money("-16.85")}, einvoice_discounts=[
            {"Charge": False, "Reason": "vernostná", "Amount": money("5.00")},
            {"Charge": True, "Reason": "doprava", "Amount": money("12.5")},
            {"Charge": "true", "Reason": None, "Amount": money("1.00")},
            {"Charge": True, "Reason": "bez sumy", "Amount": None},
        ])
        # The VAT base of the invoice already counts them in, so they stand above its heading.
        for template, following in (("invoice.typ", f"{'Základ':>56}{'DPH':>13}"),
                                    ("proforma.typ", f"{'Spolu bez DPH':>43}{'95.00':>13}")):
            with self.subTest(template=template):
                lines = self.one_page(template, data)
                changes = [
                    f"{'Zľava, vernostná':>43}{'-5.00':>13}",
                    f"{'Príplatok, doprava':>43}{'12.50':>13}",
                    f"{'Príplatok':>43}{'1.00':>13}",
                ]
                start = lines.index(changes[0])
                self.assertEqual(lines[start:start + 4], [*changes, following])
                self.assertLines(lines, " " * 8 + "Zľava, vernostná: -5.00", f"{'Preddavok':>43}{'-16.85':>13}")
                self.assertNotIn("bez sumy", "\n".join(lines))

    def test_a_long_batch_number_leaves_the_other_columns_in_place(self):
        data = invoice()
        data["einvoice_lines"][0]["einvoice_lines"]["Item"] = "Stolička"
        data["einvoice_lines"][0]["einvoice_line_properties"] = rows(
            "einvoice_line_properties", {"Name": "Šarža", "Value": "ŠARŽA-2027-0001-ABCD"},
            {"Name": "Expirácia", "Value": "2027-01-31"})
        for template in ("invoice.typ", "proforma.typ"):
            with self.subTest(template=template):
                self.assertLines(
                    self.one_page(template, data),
                    f"{'    DPH Tovar':18}{'Šarža':22}{'EXP':12}{'MJ':10}JCzaMJ{'Počet':>7}",
                    f"{'1001 23 Stolička':18}{'ŠARŽA-2027-0001-ABCD':22}{'2027-01-31':12}{'KS':11}50.00{'2':>7}",
                )

    def test_every_other_property_of_an_item_is_printed_under_it(self):
        data = invoice()
        data["einvoice_lines"][0]["einvoice_line_properties"] = rows(
            "einvoice_line_properties", {"Name": "Balenie", "Value": "2 ks"}, {"Name": "Expirácia", "Value": "05/2028"},
            {"Name": "Šarža", "Value": "ŽLT-01"}, {"Name": "Farba", "Value": "zelená"}, {"Name": "Šarža", "Value": "ŽLT-02"},
            {"Name": "Expirácia", "Value": "06/2028"}, {"Name": "Krehké", "Value": None}, {"Name": None, "Value": None})
        # Only the first batch and the first expiry have a column.
        properties = ["Balenie: 2 ks", "Farba: zelená", "Šarža: ŽLT-02", "Expirácia: 06/2028", "Krehké"]
        priced = (
            f"{'    DPH Tovar':31}{'Šarža':11}{'EXP':10}{'MJ':10}JCzaMJ{'Počet':>7}",
            f"{'1001 23 Dubová stolička':31}{'ŽLT-01':11}{'05/2028':10}{'KS':11}50.00{'2':>7}",
            [" " * 8 + text for text in (*properties, "Zľava, vernostná: -5.00")],
        )
        for template, (heading, item, below) in {
            "invoice.typ": priced,
            "proforma.typ": priced,
            "delivery_note.typ": (
                f"{'KÓD':6}{'Tovar':30}{'Šarža':21}{'EXP':9}{'MJ':4}Počet",
                f"{'1001':6}{'Dubová stolička':30}{'ŽLT-01':21}{'05/2028':9}KS{'2':>7}",
                [" " * 6 + text for text in properties],
            ),
        }.items():
            with self.subTest(template=template):
                lines = self.one_page(template, data)
                self.assertLines(lines, heading, item)
                start = lines.index(item) + 1
                self.assertEqual(lines[start:start + len(below)], below)
                text = "\n".join(lines)
                for printed in ("Balenie", "Farba", "Krehké"):
                    self.assertEqual(text.count(printed), 1)
                for absent in ("MJ/", "KS/"):
                    self.assertNotIn(absent, text)

    def test_everything_the_xml_carries_is_on_the_paper(self):
        data = with_everything()
        # The commas join short texts of one kind as long as they fit on the line.
        item = [
            "Masív, lakovaná",
            "EAN: 8586000000017, Colný kód: 94016100, Kód STI: 39112000",
            "Krajina pôvodu: SK, Kód odberateľa: K-77, Riadok objednávky: 3",
            "Obdobie: 01-12-26 / 31-12-26",
            "Krehký tovar",
        ]
        place = (
            f"{'Poľná 5':22}{'949 05 Nitra':23}Eva Malá, +421900222222",
            f"{'ID miesta dodania: 8581234567890':45}nakup@kupec.sk",
            "el. adresa: 9914:ATU12345678",
        )
        for template, order in (("invoice.typ", f"{'Objednávka: OBJ-7':22}{'Dodací list: DL-55':23}"),
                                ("proforma.typ", f"{'Objednávka: OBJ-7':45}")):
            with self.subTest(template=template):
                pages, warnings = self.printed(template, data)
                self.assertEqual(warnings, [])
                lines = [line for page in pages for line in page]
                self.assertBlock(
                    lines,
                    f"č.účtu-IBAN: {IBAN}, VS: 2026000123, BIC: TATRSKBX",
                    f"č.účtu-IBAN: {OTHER_IBAN}, VS: 778899, mandát: MANDAT-5",
                    "účet platiteľa: SK98 1100 0000 0029 1859 9669",
                    "karta: 1234, typ karty: VISA, držiteľ karty: Eva Malá",
                    "ID príjemcu inkasa: SK07ZZZ70000000022",
                    "Príjemca platby: Faktor, a.s., IČO príjemcu: 11223344, ID príjemcu: FAK-1",
                )
                self.assertBlock(
                    lines,
                    *place,
                    order + "spôsob úhrady: PREVOD, INKASO,",
                    " " * 45 + "KARTA",
                    "Referencia odberateľa: NAKUP-12, Zmluva: ZML-7, Projekt: PRJ-3",
                    "Fakturovaný objekt: OBJEKT-1, Príjemka: PRI-9",
                    "Verejné obstarávanie: VO-2026-4, Obdobie: 01-12-26 / 31-12-26",
                    "_" * WIDTH,
                )
                self.assertBlock(
                    lines,
                    f"{'    DPH Tovar':31}{'Šarža':19}{'MJ':4}JCzaMJ{'Počet':>7}{'Spolu':>8}",
                    f"{'      %':54}bezDPH{'bezDPH':>15}",
                )
                self.assertBlock(
                    lines,
                    f"{'1001 23 Dubová stolička':31}{'ŽLT-01':19}{'KS':5}50.00{'2':>7}{'95.00':>8}",
                    *(" " * 8 + text for text in (*item, "Zľava, 95: vernostná, 5% z 100.00: -5.00")),
                )
                self.assertBlock(
                    lines,
                    "Prvý riadok", "Druhý riadok", "Tretí riadok",
                    "Prílohy: objednavka.pdf (OBJ-7, Objednávka, https://kupec.example/obj-7)",
                )
                self.assertLines(lines, f"{'Príplatok, FC: doprava, 2.5% z 100.00':>43}{'2.50':>13}")

        pages, warnings = self.printed("delivery_note.typ", data)
        self.assertEqual(warnings, [])
        lines = [line for page in pages for line in page]
        self.assertBlock(
            lines,
            *place,
            "Objednávka: OBJ-7",
            "Referencia odberateľa: NAKUP-12, Zmluva: ZML-7, Projekt: PRJ-3",
            "Príjemka: PRI-9, Verejné obstarávanie: VO-2026-4",
            "_" * WIDTH,
        )
        self.assertBlock(lines, f"{'1001':6}{'Dubová stolička':30}{'ŽLT-01':30}KS{'2':>7}", *(" " * 6 + text for text in item))
        text = "\n".join(lines)
        for absent in ("50.00", "95.00", "2.50", "Zľava", "Príplatok", "IBAN", "MANDAT", "VISA", "Faktor", "Prvý riadok", "Prílohy"):
            self.assertNotIn(absent, text)

    def test_every_column_a_template_asks_for_reaches_the_paper(self):
        amounts = {"Unit price", "Line amount", "Amount", "Base amount", "Taxable amount", "Tax amount", "Tax exclusive total",
                   "Tax total", "Tax inclusive total", "Prepaid amount", "Rounding amount", "Payable amount"}
        # The type code of an attachment sorts it, the text of a payment replaces its code and the proforma only checks
        # what kind of document it comes from.
        silent = {"einvoice_attachments.Document type code", "einvoice_accounts.Payment means"}
        for template in ("invoice.typ", "proforma.typ", "delivery_note.typ"):
            source = (SALES / template).read_text(encoding="utf-8")
            declared = re.findall(r'"([^"]+)"', source.split("#let kompress_fields = (\n", 1)[1].split("\n)\n", 1)[0])
            data, marks = {"einvoices": {}}, {}
            for number, path in enumerate(declared):
                *lists, column = path.split("[].")
                table, column = column.split(".", 1)
                # Every column gets a value that no other one has.
                value = mark = f"T{number:03}"
                if column in amounts:
                    mark = f"{100 + number}.11"
                    value = money(mark, "CZK")
                elif column == "VAT in EUR":
                    mark = f"{100 + number}.11"
                    value = money(mark)
                elif column.endswith(" date") or column in ("Period start", "Period end"):
                    day = date(2026, 1, 1) + timedelta(days=number)
                    value, mark = day.isoformat(), f"{day:%d-%m-%y}"
                elif column in ("Quantity", "Price base quantity", "Percent", "VAT rate"):
                    value = mark = f"{100 + number}.5"
                elif column == "Charge":
                    value, mark = True, "Príplatok"
                parent = data
                for name in lists:
                    parent = parent.setdefault(name, [{name: {}}])[0]
                parent[table][column] = value
                if f"{table}.{column}" not in silent and (template, column) != ("proforma.typ", "Type code"):
                    marks[path] = mark
            pages, _ = self.printed(template, data)
            text = "\n".join(line for page in pages for line in page)
            for path, mark in marks.items():
                with self.subTest(template=template, column=path):
                    self.assertIn(mark, text)

    def test_a_blank_value_leaves_no_label_and_no_line(self):
        for blank in (None, ""):
            data = invoice(dict.fromkeys((
                "Buyer reference", "Contract reference", "Project reference", "Receipt reference", "Tender reference",
                "Period start", "Period end", "Delivery location ID", "Payee name", "Payee registration ID",
                "Payee identifier", "SEPA creditor ID", "Note"), blank),
                einvoice_attachments=[dict.fromkeys(("Document ID", "Document type code", "File name", "Description", "URI"), blank)])
            data["einvoice_accounts"][0]["einvoice_accounts"].update(dict.fromkeys((
                "Mandate reference", "Debited account", "Card last 4 to 6 digits", "Card network ID", "Card holder"), blank))
            line = data["einvoice_lines"][0]
            line["einvoice_lines"].update(dict.fromkeys((
                "Description", "Line note", "EAN", "Origin country", "Buyer item ID", "Order line reference",
                "Period start", "Period end", "Line amount", "VAT category"), blank))
            line["einvoice_line_codes"] = rows("einvoice_line_codes", {"Code": blank, "Scheme": "TSP"})
            line["einvoice_line_discounts"][0]["einvoice_line_discounts"].update(
                dict.fromkeys(("Reason code", "Percent", "Base amount"), blank))
            for template in ("invoice.typ", "proforma.typ", "delivery_note.typ"):
                with self.subTest(template=template, blank=blank):
                    self.assertEqual(self.one_page(template, data), self.one_page(template, invoice()))
                    lines = self.one_page(template, invoice({"Buyer contact": blank}))
                    self.assertLines(lines, f"{'Poľná 5':22}{'949 05 Nitra':23}+421900222222")

    def test_a_line_names_its_vat_category_unless_it_is_the_ordinary_one(self):
        for category, rate, printed in (("S", "23.00", "1001 23 Dubová"), ("AE", "0.00", "1001 0 AE Dubová"),
                                        ("O", None, "1001 O Dubová")):
            row = tax(category, rate, None, None if category == "S" else "VATEX-EU-" + category)
            data = invoice({"Seller vat id": None} if category == "O" else {}, einvoice_vat=[row])
            data["einvoice_lines"][0]["einvoice_lines"].update({"VAT category": category, "VAT rate": rate})
            for template in ("invoice.typ", "proforma.typ"):
                with self.subTest(template=template, category=category):
                    line, = [line for line in self.one_page(template, data) if "Dubová stolička" in line]
                    self.assertEqual(re.sub(" +", " ", line), f"{printed} stolička ŽLT-01 KS 50.00 2")

    def test_a_very_long_note_keeps_its_lines_over_the_pages(self):
        note = [f"riadok {number}" for number in range(1, 61)]
        for template in ("invoice.typ", "proforma.typ"):
            with self.subTest(template=template):
                pages, warnings = self.printed(template, invoice({"Note": "\n".join(note)}))
                self.assertEqual(warnings, [])
                self.assertGreater(len(pages), 1)
                self.assertEqual([line for page in pages for line in page if line.startswith("riadok ")], note)
                self.assertTrue(any("Pečiatka a podpis" in line for line in pages[-1]))

    def test_a_long_property_wraps_below_itself(self):
        data = invoice()
        value = " ".join(["lakovaná dubová doska"] * 8)
        data["einvoice_lines"][0]["einvoice_line_properties"] = rows(
            "einvoice_line_properties", {"Name": "Popis", "Value": value})
        for template, indent in (("invoice.typ", 8), ("proforma.typ", 8), ("delivery_note.typ", 6)):
            with self.subTest(template=template):
                lines = self.one_page(template, data)
                expected = [" " * indent + line for line in textwrap.wrap("Popis: " + value, WIDTH - indent)]
                self.assertGreater(len(expected), 1)
                start = lines.index(expected[0])
                self.assertEqual(lines[start:start + len(expected)], expected)

    def test_a_long_delivery_note_number_keeps_its_own_line(self):
        lines = self.one_page("invoice.typ", invoice())
        self.assertLines(lines, f"{'Objednávka: OBJ-7':22}{'Dodací list: DL-55':23}spôsob úhrady: PREVOD")
        lines = self.one_page("invoice.typ", invoice({"Delivery note": "DL-2026001"}))
        self.assertLines(lines, f"{'Objednávka: OBJ-7':45}spôsob úhrady: PREVOD", "Dodací list: DL-2026001")

    def test_both_order_numbers_are_printed_when_present(self):
        for sales, buyer, printed in (
            ("SO-1", "PO-1", "SO-1/PO-1"),
            ("SO-1", None, "SO-1"),
            (None, "PO-1", "PO-1"),
            ("PO-1", "PO-1", "PO-1"),
            (None, None, ""),
            ("", "", ""),
        ):
            data = invoice({"Sales order reference": sales, "Order reference": buyer})
            order = "Objednávka: " + printed
            for template, expected in (
                ("invoice.typ", f"{order:22}{'Dodací list: DL-55':23}spôsob úhrady: PREVOD"),
                ("proforma.typ", f"{order:45}spôsob úhrady: PREVOD"),
                ("delivery_note.typ", order),
            ):
                with self.subTest(template=template, sales=sales, buyer=buyer):
                    lines = self.one_page(template, data)
                    self.assertEqual([line for line in lines if "Objednávka" in line], [expected])

    def test_long_order_numbers_break_between_the_two(self):
        sales, buyer = "1" * 35, "2" * 35
        data = invoice({"Sales order reference": sales, "Order reference": buyer})
        beside_payment = [f"{'Objednávka:':45}spôsob úhrady: PREVOD", sales + "/", buyer]
        for template, expected in (
            ("invoice.typ", [*beside_payment, "Dodací list: DL-55"]),
            ("proforma.typ", beside_payment),
            ("delivery_note.typ", ["Objednávka:", f"{sales}/{buyer}"]),
        ):
            with self.subTest(template=template):
                lines = self.one_page(template, data)
                start = lines.index(expected[0])
                self.assertEqual(lines[start:start + len(expected)], expected)

    def test_the_days_to_pay_are_declined(self):
        for due, days, word in (("2026-12-29", "1", "deň"), ("2026-12-31", "3", "dni"), ("2027-01-02", "5", "dní"),
                                ("2026-12-27", "-1", "deň"), ("2026-12-26", "-2", "dni")):
            with self.subTest(due=due):
                data = invoice({"Due date": due})
                self.assertIn(f"Splatná{days + word:>7}", "\n".join(self.one_page("invoice.typ", data)))
                self.assertIn(f" {days} {word}", "\n".join(self.one_page("proforma.typ", data)))

    def test_the_last_year_of_the_calendar_still_prints(self):
        late = "9999-12-31"
        for template in ("invoice.typ", "proforma.typ"):
            with self.subTest(template=template):
                self.one_page(template, invoice({"Due date": late}), "dátum splatnosti")
        lines = self.one_page("delivery_note.typ", invoice({"Delivery date": late}), "dátum dodania")
        self.assertIn(f"Dátum dodania    :{late}", "\n".join(lines))

    def test_a_price_for_more_pieces_names_their_number(self):
        data = invoice()
        data["einvoice_lines"][0]["einvoice_lines"]["Price base quantity"] = "100.00"
        for template in ("invoice.typ", "proforma.typ"):
            self.assertIn(" 50.00/100 ", "\n".join(self.one_page(template, data)))

    def test_a_self_billed_invoice_belongs_to_the_buyer(self):
        written = "vyhotovenie faktúry odberateľom podľa dohody"
        for note, expected in ((None, []), (written, [written])):
            with self.subTest(note=note):
                lines = self.one_page("invoice.typ", invoice({"Type code": "389", "Note": note}))
                # Only the note of the invoice says it.
                self.assertEqual([line for line in lines if "vyhotovenie faktúry" in line.lower()], expected)
                self.assertLines(
                    lines,
                    f"{'Vyhotovil: Eva Malá':33}|{'_' * 36}|",
                    " " * 42 + "Pečiatka a podpis odberateľa:",
                )

    def test_a_row_without_vat_prints_only_the_code_and_the_reason_of_the_xml(self):
        reverse, exempt = "prenesenie daňovej povinnosti", "dodanie je oslobodené od dane podľa § 43"
        for row, label, expected in (
            (tax("AE", "0.00", None, "VATEX-EU-AE"), "0% AE", "VATEX-EU-AE"),
            (tax("AE", "0.00", reverse), "0% AE", reverse),
            (tax("AE", "0.00", reverse, "VATEX-EU-AE"), "0% AE", "VATEX-EU-AE: " + reverse),
            (tax("K", "0.00", exempt, "VATEX-EU-IC"), "0% K", "VATEX-EU-IC: " + exempt),
            (tax("G", "0.00", "Vývoz"), "0% G", "Vývoz"),
            (tax("E", "0.00", None, "VATEX-EU-132"), "0% E", "VATEX-EU-132"),
        ):
            with self.subTest(label=label, expected=expected):
                lines = self.one_page("invoice.typ", invoice(einvoice_vat=[row]))
                start = lines.index(expected)
                self.assertEqual(lines[start - 1:start + 2], ["", expected, ""])
                self.assertLines(lines, f"{label:>43}{'95.00':>13}{'0.00':>13}")
        # Without a reason nothing is said on the paper, only the warning above the preview names it.
        for category in ("E", "AE", "K", "G", "O"):
            with self.subTest(category=category):
                text = "\n".join(self.one_page("invoice.typ", invoice(einvoice_vat=[tax(category, "0.00")]),
                                               "dôvod oslobodenia od DPH"))
                for absent in ("oslobodené", "povinnosti.", "platiteľom", "VATEX"):
                    self.assertNotIn(absent, text)
        # Two rows with the same reason explain it once.
        same = [tax("AE", rate, reverse, "VATEX-EU-AE") for rate in ("0.00", None)]
        lines = self.one_page("invoice.typ", invoice(einvoice_vat=same))
        self.assertEqual(lines.count("VATEX-EU-AE: " + reverse), 1)
        self.one_page("invoice.typ", invoice({"Buyer vat id": None}, einvoice_vat=[tax("K", "0.00", None, "VATEX-EU-IC")]),
                      "IČ DPH kupujúceho")

    def test_documents_name_the_invoices_before_them(self):
        def reference(purpose):
            return {"Original invoice number": "2026000100", "Original issue date": "2026-12-01", "Purpose": purpose}

        lines = self.one_page("invoice.typ", invoice({"Type code": "381"}, einvoice_references=[reference("change")]))
        self.assertLines(
            lines,
            " " * 22 + "DOBROPIS č.: 2026000123   VS :2026000123",
            " " * 22 + "K faktúre č.: 2026000100 zo dňa 01-12-26",
            f"{'| Dobropis':>43}{'100.00':>13} EUR{'|':>11}",
        )
        # The purpose is not in the XML, so an advance has the same label.
        lines = self.one_page("invoice.typ", invoice(einvoice_references=[reference("advance")]))
        self.assertLines(lines, " " * 22 + "K faktúre č.: 2026000100 zo dňa 01-12-26")
        self.assertNotIn("Záloha", "\n".join(lines))
        for code in ("381", "384", "261", "396"):
            self.one_page("invoice.typ", invoice({"Type code": code}), "číslo pôvodnej faktúry")
        # Money goes back with a dobropis, so it needs no due date and no account.
        for code in ("381", "261", "396"):
            self.one_page("invoice.typ", invoice({"Type code": code, "Due date": None}, einvoice_accounts=[],
                                                 einvoice_references=[reference("change")]))

    def test_a_tax_invoice_without_a_delivery_is_not_guessed_to_be_an_advance(self):
        for delivered, supplied in ((None, ""), ("2026-12-27", "Dátum dodania    :27-12-26")):
            with self.subTest(delivered=delivered):
                lines = self.one_page("invoice.typ", invoice({
                    "Type code": "388", "Delivery date": delivered, "Tax point date": "2026-12-20"}))
                self.assertLines(
                    lines,
                    " " * 22 + "FAKTÚRA č.: 2026000123    VS :2026000123",
                    f"{'Predávajúci:':17}{'IČO:':6}{'12345678':11}Daňová povinnosť :20-12-26",
                    f"{'IČ DPH:SK2120000773':34}{supplied:27}do 11-01-27",
                )
                for absent in ("K PLATBE", "Platba prijatá"):
                    self.assertNotIn(absent, "\n".join(lines))

    def test_a_type_code_without_a_title_is_never_called_an_invoice(self):
        for code, title in ((None, "č.: 2026000123"), ("", "č.: 2026000123"), ("999", "999 č.: 2026000123")):
            with self.subTest(code=code):
                lines = self.one_page("invoice.typ", invoice({"Type code": code}), "typ dokladu")
                self.assertEqual(lines[1], f"{' ' * 22 + title:48}VS :2026000123")
                self.assertNotIn("FAKTÚRA", "\n".join(lines))

    def test_a_seller_outside_vat_prints_no_vat(self):
        for code, expected in (("VATEX-EU-O", ["VATEX-EU-O"]), (None, [])):
            with self.subTest(code=code):
                data = invoice({"Seller vat id": None, "Tax total": None}, einvoice_vat=[tax("O", None, None, code)])
                data["einvoice_lines"][0]["einvoice_lines"]["VAT rate"] = None
                lines = self.one_page("invoice.typ", data, *([] if code else ["dôvod oslobodenia od DPH"]))
                self.assertLines(lines, f"{'Spolu':>43}{'95.00':>13}", *expected)
                for absent in ("Základ", "Spolu s DPH", "platiteľom"):
                    self.assertNotIn(absent, "\n".join(lines))

    def test_every_account_is_printed_once_with_its_own_bic_and_name(self):
        data = invoice({"Payee name": "Faktor, a.s."}, einvoice_accounts=[
            # No XML has a place for the name of a bank, so it never reaches the paper.
            account(IBAN, **{"Account name": "Predajca", "Bank name": "Tatra banka TATRSKBX"}),
            account(IBAN, **{"Account name": "Predajca", "Payment ID": "7"}),
            account(OTHER_IBAN, **{"Account name": "Predajca, s.r.o., pobočka Nitra", "Payment provider ID": "GIBASKBX"}),
            account(OTHER_IBAN),
            account("", **{"Account name": "Predajca", "Payment provider ID": "TATRSKBX"}),
        ])
        for template in ("invoice.typ", "proforma.typ"):
            with self.subTest(template=template):
                lines = self.one_page(template, data)
                # Several accounts can differ in their VS, so each one names its own.
                self.assertBlock(
                    lines,
                    f"č.účtu-IBAN: {IBAN}, VS: 2026000123, účet: Predajca",
                    f"č.účtu-IBAN: {IBAN}, VS: 7, účet: Predajca",
                    f"č.účtu-IBAN: {OTHER_IBAN}, VS: 2026000123, BIC: GIBASKBX",
                    "účet: Predajca, s.r.o., pobočka Nitra",
                    f"č.účtu-IBAN: {OTHER_IBAN}, VS: 2026000123",
                    "VS: 2026000123, BIC: TATRSKBX, účet: Predajca",
                    "Príjemca platby: Faktor, a.s.",
                )
                self.assertNotIn("banka", "\n".join(lines))
        self.one_page("invoice.typ", invoice(einvoice_accounts=[]), "IBAN")
        self.one_page("proforma.typ", invoice(einvoice_accounts=[account("")]), "IBAN")
        for template in ("invoice.typ", "proforma.typ"):
            for means in ("10", "97"):
                self.one_page(template, invoice(einvoice_accounts=[account("", **{"Payment means": means})]))
            self.one_page(template, invoice(einvoice_accounts=[account("", **{"Payment means": "42"})]), "IBAN")

    def test_the_payment_is_the_text_of_the_xml_or_a_word_for_its_code(self):
        def paid(code, text=None):
            return account(IBAN, **{"Payment means": code, "Payment means text": text})

        for accounts, expected in (
            ([paid("10")], "HOTOVOSŤ"), ([paid("30")], "PREVOD"), ([paid("42")], "PREVOD"), ([paid("48")], "KARTA"),
            ([paid("49")], "INKASO"), ([paid("54")], "KARTA"), ([paid("55")], "KARTA"), ([paid("58")], "PREVOD"),
            ([paid("59")], "INKASO"), ([paid("97")], "ZÁPOČET"),
            # No code is left out, also when there is no word for it.
            ([paid("20")], "20"), ([paid("1")], "1"),
            # The text of the invoice is printed exactly as it is written.
            ([paid("10", "Dobierka GLS")], "Dobierka GLS"), ([paid("97", "zápočet FV-15")], "zápočet FV-15"),
            ([paid(None, "Dobierka")], "Dobierka"), ([paid("30", "")], "PREVOD"),
            ([paid("48"), paid("10")], "KARTA, HOTOVOSŤ"), ([paid("30"), paid("58")], "PREVOD"),
        ):
            for template in ("invoice.typ", "proforma.typ"):
                with self.subTest(template=template, expected=expected):
                    lines = self.one_page(template, invoice(einvoice_accounts=accounts))
                    self.assertEqual([line[45:] for line in lines if "spôsob úhrady" in line],
                                     ["spôsob úhrady: " + expected])

    def test_the_contacts_print_their_e_mail_whole(self):
        short, long = "nakup@kupec.sk", "fakturacia.dodavatelia@velkoobchod-kupec.example"
        own, delivery = f"e-mail: {long}", f"{'Poľná 5':22}{'949 05 Nitra':23}Eva Malá, +421900222222"
        for template in ("invoice.typ", "proforma.typ", "delivery_note.typ"):
            with self.subTest(template=template):
                note = template == "delivery_note.typ"
                lines = self.one_page(template, invoice({"Seller email": "predaj@predajca.sk", "Buyer email": short}))
                self.assertLines(
                    lines, "tel.kontakt: +421944111111, " + ("Ján Novák, " if note else "e-mail: ") + "predaj@predajca.sk")
                start = lines.index(delivery)
                self.assertEqual(lines[start + 1], " " * 45 + short)
                # A long address would break in the narrow column.
                lines = self.one_page(template, invoice({"Buyer email": long, "Seller email": long}))
                self.assertEqual(lines[lines.index(delivery) + 1], own)
                self.assertEqual(sum(long in line for line in lines), 2)

    def test_the_terms_the_note_and_the_attachments_stand_below_the_goods(self):
        terms = "Pri platbe do 7 dní zľava 2 %, inak splatné v plnej výške do dátumu splatnosti uvedeného na faktúre"
        files = [
            {"Document ID": "OBJ-7", "Document type code": None, "File name": "objednavka.pdf"},
            {"Document ID": "PROT-1", "Document type code": "", "File name": None},
            # A project and an invoiced object are no attachments. They stand with the other references.
            {"Document ID": "PRJ-1", "Document type code": "50", "File name": None},
            {"Document ID": "OBJEKT-1", "Document type code": "130", "File name": None},
        ]
        for template in ("invoice.typ", "proforma.typ"):
            with self.subTest(template=template):
                lines = self.one_page(template, invoice({"Payment terms": "14 dní", "Note": "Ďakujeme."},
                                                        einvoice_attachments=files))
                start = lines.index("Platobné podmienky: 14 dní")
                self.assertEqual(lines[start - 1:start + 4], [
                    "", "Platobné podmienky: 14 dní", "Ďakujeme.", "Prílohy: objednavka.pdf (OBJ-7), PROT-1", "",
                ])
                self.assertLines(lines, "Projekt: PRJ-1, Fakturovaný objekt: OBJEKT-1")
                lines = self.one_page(template, invoice({"Payment terms": terms}))
                start = next(i for i, line in enumerate(lines) if line.startswith("Platobné podmienky:"))
                self.assertEqual(" ".join(lines[start:start + 2]), "Platobné podmienky: " + terms)
                self.assertNotIn("Prílohy", "\n".join(lines))
        for absent in ("14 dní", "objednavka.pdf"):
            lines = self.one_page("delivery_note.typ", invoice({"Payment terms": "14 dní"}, einvoice_attachments=files))
            self.assertNotIn(absent, "\n".join(lines))

    def test_an_account_alone_names_no_payment_method(self):
        for means in (None, ""):
            data = invoice(einvoice_accounts=[account(IBAN, **{"Payment means": means})])
            for template in ("invoice.typ", "proforma.typ"):
                with self.subTest(template=template, means=means):
                    lines = self.one_page(template, data)
                    self.assertLines(lines, f"č.účtu-IBAN: {IBAN}")
                    self.assertNotIn("spôsob úhrady", "\n".join(lines))

    def test_addresses_name_their_country_once_one_is_abroad(self):
        for template in ("invoice.typ", "proforma.typ", "delivery_note.typ"):
            with self.subTest(template=template):
                self.assertNotIn(" SK\n", "\n".join(self.one_page(template, invoice())))
                lines = self.one_page(template, invoice({"Buyer country": "AT", "Buyer city": "Wien"}))
                self.assertLines(lines, "sídlo: Predajca, s.r.o., Moyzesova 3, 811 05 Bratislava SK")
                self.assertIn("949 01   Wien AT", "\n".join(lines))

    def test_proforma_asks_for_the_payment_without_an_amount_of_vat(self):
        lines = self.one_page("proforma.typ", invoice())
        self.assertEqual(lines[1:3], [" " * 21 + "PREDFAKTÚRA č.: 2026000123 VS :2026000123", "_" * WIDTH])
        self.assertLines(
            lines,
            f"{'Predávajúci:':17}{'IČO:':6}{'12345678':11}Dátum vyhotovenia:28-12-26",
            f"{'DIČ:2120000773':34}Splatná do       :11-01-27 14 dní",
            f"{'IČ DPH:SK2120000773':34}Plánované dodanie:27-12-26",
            f"{'1001 23 Dubová stolička':31}{'ŽLT-01':21}{'KS':11}50.00{'2':>7}",
            f"{'Spolu bez DPH':>43}{'95.00':>13}",
            f"{'| K úhrade':>43}{'100.00':>13} EUR{'|':>11}",
        )
        text = "\n".join(lines)
        for absent in ("21.85", "116.85", "Daňová povinnosť", "Dodací list", "DPH v EUR", "eFaktúra",
                       "daňový doklad", "vystavíme", "vrátane DPH"):
            self.assertNotIn(absent, text)
        self.one_page("proforma.typ", invoice({"Type code": "388"}), "bežná faktúra ako podklad")

    def test_delivery_note_prints_the_goods_without_prices_and_the_receipt(self):
        lines = self.one_page("delivery_note.typ", invoice({"Note": "Zaplaťte 100.00"}))
        self.assertLines(
            lines,
            " " * 17 + "DODACÍ LIST č.: DL-55  Faktúra č.: 2026000123",
            f"{'Dodávateľ :':17}{'IČO:':6}{'12345678':11}Dátum dodania    :27-12-26",
            f"{'DIČ:2120000773':34}Dátum vyhotovenia:28-12-26",
            "tel.kontakt: +421944111111, Ján Novák",
            f"{'Odberateľ :':21}{'IČO:':8}{'87654321':11}|    Poštová adresa odberateľa:",
            f"{'KÓD':6}{'Tovar':30}{'Šarža':30}{'MJ':4}Počet",
            f"{'1001':6}{'Dubová stolička':30}{'ŽLT-01':30}KS{'2':>7}",
            "Viditeľné vady a chýbajúce kusy:",
            f"{'Odovzdal:':40}Prevzal:",
            f"{'(meno, podpis)':40}(meno paličkovým písmom, podpis)",
            f"{'EČ vozidla: ' + '_' * 14:40}Dátum prevzatia: {'_' * 17}",
            f"{'Vodič: ' + '_' * 19:40}Miesto prevzatia: {'_' * 16}",
        )
        text = "\n".join(lines)
        for absent in ("50.00", "100.00", "EUR", "IBAN", "Zľava", "Splatná", "Daňová povinnosť", "KS 0008", "eFaktúra",
                       "prevzatý"):
            self.assertNotIn(absent, text)

    def test_delivery_note_keeps_both_numbers_apart(self):
        # The number of the invoice never becomes the number of the delivery note.
        lines = self.one_page("delivery_note.typ", invoice({"Delivery note": None}), "číslo dodacieho listu")
        self.assertEqual(lines[1], " " * 22 + f"{'DODACÍ LIST č.:':18}Faktúra č.: 2026000123")
        lines = self.one_page("delivery_note.typ", invoice({"Delivery note": "2026000123"}))
        self.assertEqual(lines[1], " " * 12 + "DODACÍ LIST č.: 2026000123  Faktúra č.: 2026000123")
        lines = self.one_page("delivery_note.typ", invoice({"Number": None}))
        self.assertEqual(lines[1], " " * 22 + "DODACÍ LIST č.: DL-55")
        self.assertNotIn("Faktúra č.:", "\n".join(lines))
        number = "DL-" + "9" * 40
        lines = self.one_page("delivery_note.typ", invoice({"Delivery note": number}))
        self.assertEqual(lines[1:3], [" DODACÍ LIST č.: " + number, " " * 22 + "Faktúra č.: 2026000123"])

    def test_long_documents_number_their_pages_and_sign_only_the_last(self):
        data = invoice()
        data["einvoice_lines"] *= 90
        for template, signature in (("invoice.typ", "Pečiatka a podpis"), ("proforma.typ", "Pečiatka a podpis"),
                                    ("delivery_note.typ", "Prevzal:")):
            with self.subTest(template=template):
                pages, warnings = self.printed(template, data)
                self.assertEqual(warnings, [])
                self.assertGreater(len(pages), 1)
                for number, page in enumerate(pages, 1):
                    last = number == len(pages)
                    self.assertTrue(page[1].endswith(f" strana {number}/{len(pages)}"), page[1])
                    self.assertEqual(any(signature in line for line in page), last)
                    self.assertEqual(page[-1].endswith("pokračovanie na ďalšej strane"), not last)


if __name__ == "__main__":
    unittest.main()

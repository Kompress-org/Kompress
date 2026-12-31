"""Print the shipped Typst documents and read every line and warning back from the Typst compiler."""

import copy
import json
from pathlib import Path
import shutil
import subprocess
import tempfile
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
    return {"IBAN": iban.replace(" ", ""), "Payment ID": "2026000123", "Payment means": "30",
            "Payment provider ID": None} | changes


def tax(category, rate, reason=None, code=None):
    return {"VAT category": category, "VAT rate": rate, "Taxable amount": money("95.00"),
            "Tax amount": money("0.00"), "Exemption reason": reason, "Exemption reason code": code}


# Two chairs for 50.00 with a discount of 5.00, 21.85 of VAT and 16.85 already paid.
INVOICE = {
    "einvoices": {
        "Number": "2026000123", "Type code": "380", "Issue date": "2026-12-28", "Tax point date": None,
        "Delivery date": "2026-12-27", "Due date": "2027-01-11", "Order reference": "OBJ-7",
        "Sales order reference": None,
        "Delivery note": "DL-55", "Note": None, "Payee name": None,
        "Seller name": "Predajca, s.r.o.", "Seller street": "Moyzesova 3", "Seller postal code": "811 05",
        "Seller city": "Bratislava", "Seller country": "SK", "Seller registration id": "12345678",
        "Seller vat id": "SK2120000773", "Seller legal information": "Mestský súd Bratislava III, vložka 1/B",
        "Seller telephone": "+421944111111", "Seller contact": "Ján Novák",
        "Seller": {"DIC": "2120000773", "Banka": "Tatra banka TATRSKBX"},
        "Buyer name": "Kupec, a.s.", "Buyer street": "Dlhá 1", "Buyer postal code": "949 01",
        "Buyer city": "Nitra", "Buyer country": "SK", "Buyer registration id": "87654321",
        "Buyer vat id": "SK2020000001", "Buyer telephone": "+421900222222", "Buyer contact": "Eva Malá",
        "Buyer": {"DIC": "2020000001"},
        "Delivery name": "Sklad Nitra", "Delivery street": "Poľná 5", "Delivery postal code": "949 05",
        "Delivery city": "Nitra", "Delivery country": "SK",
        "Tax exclusive total": money("95.00"), "Tax total": money("21.85"), "VAT in EUR": None,
        "Tax inclusive total": money("116.85"), "Prepaid amount": money("16.85"),
        "Rounding amount": money("0.00"), "Payable amount": money("100.00"),
    },
    "einvoice_references": [],
    "einvoice_accounts": rows("einvoice_accounts", account(IBAN)),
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
            f"{'Predávajúci:':17}{'IČO:':6}{'12345678':11}Daňová povinnosť :27-12-26 KS 0008",
            f"{'DIČ:2120000773':34}Dátum vyhotovenia:28-12-26 Splatná  14dní",
            f"{'IČ DPH:SK2120000773':34}Dátum dodania    :27-12-26 do 11-01-27",
            "sídlo: Predajca, s.r.o., Moyzesova 3, 811 05 Bratislava",
            "banka: Tatra banka",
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
            "a toto je jej čitateľná kópia.",
        )
        text = "\n".join(lines)
        self.assertIn("spôsob úhrady: PREVOD", text)
        for absent in ("Mena:", "DPH v EUR", "Zaokrúhlenie", "Príjemca platby"):
            self.assertNotIn(absent, text)

    def test_the_issue_date_never_stands_in_for_another_date(self):
        lines = self.one_page("invoice.typ", invoice({"Delivery date": None}), "dátum dodania")
        text = "\n".join(lines)
        self.assertIn("Daňová povinnosť : ", text)
        self.assertEqual(text.count("28-12-26"), 1)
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

    def test_a_long_delivery_note_number_keeps_its_own_line(self):
        lines = self.one_page("invoice.typ", invoice())
        self.assertLines(lines, f"{'Objednávka: OBJ-7':22}{'Dodací list: DL-55':23}spôsob úhrady: PREVOD")
        lines = self.one_page("invoice.typ", invoice({"Delivery note": "DL-2026001"}))
        self.assertLines(lines, f"{'Objednávka: OBJ-7':45}spôsob úhrady: PREVOD", "Dodací list: DL-2026001")

    def test_the_order_prints_our_number_before_the_number_of_the_customer(self):
        for own, customer, number in (
            ("120", "PO-5", "120/PO-5"), ("120", "N/A", "120"), ("120", "n/a", "120"), ("120", None, "120"),
            (None, "PO-5", "PO-5"), ("PO-5", "PO-5", "PO-5"), (None, "N/A", ""), (None, None, ""),
        ):
            order = "Objednávka: " + number
            for template, expected in {
                "invoice.typ": f"{order:22}{'Dodací list: DL-55':23}spôsob úhrady: PREVOD",
                "proforma.typ": f"{order:45}spôsob úhrady: PREVOD",
                "delivery_note.typ": order.rstrip(),
            }.items():
                with self.subTest(template=template, own=own, customer=customer):
                    lines = self.one_page(template, invoice({
                        "Sales order reference": own, "Order reference": customer}))
                    self.assertEqual([line.rstrip() for line in lines if line.startswith("Objednávka:")], [expected])
                    self.assertNotIn("N/A", "\n".join(lines).upper())

    def test_two_long_order_numbers_stay_clear_of_the_payment(self):
        data = invoice({"Sales order reference": "ZAKAZKA-2026-000120", "Order reference": "PO-2026-12-0000005"})
        number = "ZAKAZKA-2026-000120/PO-2026-12-0000005"
        for template in ("invoice.typ", "proforma.typ"):
            with self.subTest(template=template):
                lines = self.one_page(template, data)
                start = lines.index(f"{'Objednávka:':45}spôsob úhrady: PREVOD")
                self.assertEqual(lines[start + 1], number)
        self.assertLines(self.one_page("delivery_note.typ", data), "Objednávka: " + number)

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
        sentence = "Vyhotovenie faktúry odberateľom."
        for note, expected in ((None, sentence), ("VYHOTOVENIE FAKTÚRY ODBERATEĽOM podľa dohody.",) * 2):
            with self.subTest(note=note):
                lines = self.one_page("invoice.typ", invoice({"Type code": "389", "Note": note}))
                said = [line for line in lines if "vyhotovenie faktúry odberateľom" in line.lower()]
                self.assertEqual(said, [expected])
                self.assertLines(
                    lines,
                    f"{'Vyhotovil: Eva Malá':33}|{'_' * 36}|",
                    " " * 42 + "Pečiatka a podpis odberateľa:",
                )

    def test_exempt_supplies_say_why_exactly_once(self):
        reverse, exempt = "Prenesenie daňovej povinnosti.", "Dodanie je oslobodené od dane."
        own = "Dodanie tovaru je oslobodené od dane podľa § 43 zákona o DPH."
        for row, label, expected in (
            (tax("AE", "0.00"), "0% AE", [reverse]),
            (tax("AE", "0.00", "Reverse charge"), "0% AE", ["Reverse charge", reverse]),
            (tax("AE", "0.00", "PRENESENIE DAŇOVEJ POVINNOSTI"), "0% AE", ["PRENESENIE DAŇOVEJ POVINNOSTI"]),
            (tax("K", "0.00"), "0% K", [exempt]),
            (tax("K", "0.00", own), "0% K", [own]),
            (tax("G", "0.00", "Vývoz"), "0% G", ["Vývoz", exempt]),
            (tax("E", "0.00", None, "VATEX-EU-132"), "0% E", [exempt]),
            (tax("E", "0.00", "Poistenie"), "0% E", ["Poistenie"]),
        ):
            with self.subTest(label=label, expected=expected):
                lines = self.one_page("invoice.typ", invoice(einvoice_vat=[row]))
                start = lines.index(expected[0])
                self.assertEqual(lines[start - 1:start + len(expected) + 1], ["", *expected, ""])
                self.assertLines(lines, f"{label:>43}{'95.00':>13}{'0.00':>13}")
        lines = self.one_page("invoice.typ", invoice(einvoice_vat=[tax("E", "0.00")]), "dôvod oslobodenia od DPH")
        self.assertNotIn("oslobodené", "\n".join(lines))
        self.one_page("invoice.typ", invoice({"Buyer vat id": None}, einvoice_vat=[tax("K", "0.00")]), "IČ DPH kupujúceho")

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
        lines = self.one_page("invoice.typ", invoice(einvoice_references=[reference("advance")]))
        self.assertLines(lines, " " * 22 + "Záloha, faktúra č.: 2026000100 zo dňa 01-12-26")
        for code in ("381", "384", "261", "396"):
            self.one_page("invoice.typ", invoice({"Type code": code}), "číslo pôvodnej faktúry")
        # Money goes back with a dobropis, so it needs no due date and no account.
        for code in ("381", "261", "396"):
            self.one_page("invoice.typ", invoice({"Type code": code, "Due date": None}, einvoice_accounts=[],
                                                 einvoice_references=[reference("change")]))

    def test_an_advance_invoice_names_the_day_of_the_payment(self):
        advance = {"Type code": "388", "Delivery date": None, "Tax point date": "2026-12-20"}
        lines = self.one_page("invoice.typ", invoice(advance))
        self.assertLines(
            lines,
            " " * 16 + "FAKTÚRA K PLATBE č.: 2026000123 VS :2026000123",
            f"{'IČ DPH:SK2120000773':34}Platba prijatá   :20-12-26 do 11-01-27",
        )
        self.assertNotIn("Dátum dodania", "\n".join(lines))
        lines = self.one_page("invoice.typ", invoice({"Type code": "388"}))
        self.assertLines(lines, " " * 22 + "FAKTÚRA č.: 2026000123    VS :2026000123")

    def test_a_seller_outside_vat_prints_no_vat(self):
        data = invoice({"Seller vat id": None, "Tax total": None}, einvoice_vat=[tax("O", None)])
        data["einvoice_lines"][0]["einvoice_lines"]["VAT rate"] = None
        lines = self.one_page("invoice.typ", data)
        self.assertLines(lines, "Dodávateľ nie je platiteľom DPH.", f"{'Spolu':>43}{'95.00':>13}")
        for absent in ("Základ", "Spolu s DPH"):
            self.assertNotIn(absent, "\n".join(lines))

    def test_every_account_is_printed_once_with_its_own_bic(self):
        data = invoice({"Seller": {"DIC": "2120000773", "Banka": "SBERBANK"}, "Payee name": "Faktor, a.s."},
                       einvoice_accounts=[
            account(IBAN, **{"Payment means": None}), account(IBAN),
            account(OTHER_IBAN, **{"Payment provider ID": "GIBASKBX"}),
        ])
        for template in ("invoice.typ", "proforma.typ"):
            with self.subTest(template=template):
                lines = self.one_page(template, data)
                start = lines.index(f"banka: SBERBANK, č.účtu-IBAN: {IBAN}")
                self.assertEqual(lines[start + 1:start + 3], [
                    f"č.účtu-IBAN: {OTHER_IBAN}, BIC: GIBASKBX", "Príjemca platby: Faktor, a.s."])
                self.assertIn("spôsob úhrady: PREVOD", "\n".join(lines))
        self.one_page("invoice.typ", invoice(einvoice_accounts=[]), "IBAN")
        self.one_page("proforma.typ", invoice(einvoice_accounts=[account("")]), "IBAN")
        for template in ("invoice.typ", "proforma.typ"):
            self.one_page(template, invoice(einvoice_accounts=[account("", **{"Payment means": "10"})]))

    def test_addresses_name_their_country_once_one_is_abroad(self):
        for template in ("invoice.typ", "proforma.typ", "delivery_note.typ"):
            with self.subTest(template=template):
                self.assertNotIn(" SK\n", "\n".join(self.one_page(template, invoice())))
                lines = self.one_page(template, invoice({"Buyer country": "AT", "Buyer city": "Wien"}))
                self.assertLines(lines, "sídlo: Predajca, s.r.o., Moyzesova 3, 811 05 Bratislava SK")
                self.assertIn("949 01   Wien AT", "\n".join(lines))

    def test_proforma_asks_for_the_payment_without_an_amount_of_vat(self):
        lines = self.one_page("proforma.typ", invoice())
        self.assertEqual(lines[1:4], [
            " " * 21 + "PREDFAKTÚRA č.: 2026000123 VS :2026000123",
            "Toto je výzva na úhradu, nie daňový doklad.",
            "Faktúru vystavíme po prijatí platby alebo po dodaní.",
        ])
        self.assertLines(
            lines,
            f"{'Predávajúci:':17}{'IČO:':6}{'12345678':11}Dátum vyhotovenia:28-12-26",
            f"{'DIČ:2120000773':34}Splatná do       :11-01-27 14 dní",
            f"{'IČ DPH:SK2120000773':34}Plánované dodanie:27-12-26",
            f"{'1001 23 Dubová stolička':31}{'ŽLT-01':21}{'KS':11}50.00{'2':>7}",
            f"{'Spolu bez DPH':>43}{'95.00':>13}",
            f"{'| K úhrade':>43}{'100.00':>13} EUR{'|':>11}",
            " " * 33 + "Suma na úhradu je vrátane DPH.",
        )
        text = "\n".join(lines)
        for absent in ("21.85", "116.85", "Daňová povinnosť", "Dodací list", "DPH v EUR", "eFaktúra"):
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
            "Tovar prevzatý v uvedenom množstve. Viditeľné vady a chýbajúce kusy:",
            f"{'Odovzdal:':40}Prevzal:",
            f"{'(meno, podpis)':40}(meno paličkovým písmom, podpis)",
            f"{'EČ vozidla: ' + '_' * 14:40}Dátum prevzatia: {'_' * 17}",
            f"{'Vodič: ' + '_' * 19:40}Miesto prevzatia: {'_' * 16}",
        )
        text = "\n".join(lines)
        for absent in ("50.00", "100.00", "EUR", "IBAN", "Zľava", "Splatná", "Daňová povinnosť", "KS 0008", "eFaktúra"):
            self.assertNotIn(absent, text)

    def test_delivery_note_keeps_both_numbers_apart(self):
        lines = self.one_page("delivery_note.typ", invoice({"Delivery note": None}))
        self.assertLines(lines, " " * 22 + "DODACÍ LIST č.: 2026000123")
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

"""Compare every shipped invoice form with the server's actual outgoing UBL mappings."""

import json
from pathlib import Path
import re
import unittest


SALES = Path(__file__).resolve().parent
ROOT = SALES.parents[1]
PRESET = Path("src/modules/einvoicing/presets/sk_efaktura_peppol_bis3.json")

# A nested list belongs to a particular parent row. A column with the same
# name on a different repeat (e.g. VAT rate) is a different business value.
SCOPES = {
    (): ("einvoices", None),
    ("accounts",): ("einvoice_accounts", "Invoice"),
    ("items",): ("einvoice_lines", "Invoice"),
    ("items", "properties"): ("einvoice_line_properties", "Line"),
    ("rates",): ("einvoice_vat", "Invoice"),
}


def scope_for(aliases):
    return tuple(SCOPES[tuple(aliases[:i])] for i in range(1, len(aliases) + 1))


def outgoing():
    # Separate worktrees place the server beside the parent checkout.
    server = ROOT / "server"
    if not (server / PRESET).is_file():
        server = ROOT.with_name(ROOT.name + "-server")
    preset = json.loads((server / PRESET).read_text(encoding="utf-8"))
    tables = {t["name"]: {c["name"]: c for c in t["columns"]} for t in preset["tables"]}
    mappings = [m for m in preset["profile"]["xml_mappings"] if m["table"] == "einvoices"]
    return tables, mappings


def xml_fields(tables, mapping):
    """Resolve each exported leaf to its owning tables, links and field."""
    routes = {}
    nodes = [node for node in mapping["nodes"] if node.get("direction") != "import"]
    repeats = {n["path"]: n for n in nodes if "repeat_table" in n}
    for node in nodes:
        if "column" not in node or "repeat_table" in node:
            continue
        path = node["path"].removeprefix("parent::").split("/")
        prefixes = ("/".join(path[:i]) for i in range(1, len(path)))
        parents = [repeats[p] for p in prefixes if p in repeats]
        if node["path"].startswith("parent::"):
            parents.pop()
        if any("via_column" in repeat for repeat in parents):
            continue
        scope = tuple((n["repeat_table"], n["column"]) for n in parents)
        table = scope[-1][0] if scope else mapping["table"]
        column = node["column"]
        # Equivalent UBL paths have different names on a credit note. Its
        # header due date is written on the first payment.
        route = node["path"]
        if mapping["root"] == "CreditNote":
            route = (route.replace("cac:CreditNoteLine", "cac:InvoiceLine")
                     .replace("cbc:CreditedQuantity", "cbc:InvoicedQuantity")
                     .replace("cbc:CreditNoteTypeCode", "cbc:InvoiceTypeCode")
                     .replace("parent::cac:PaymentMeans/cbc:PaymentDueDate", "cbc:DueDate"))
        if "via_column" in node:
            # The line's VAT fields are live projections through its VAT row.
            # The XML must follow that same link to that same source column.
            for name, field in tables[table].items():
                linked = field.get("linked_value")
                if linked == {"link_column": node["via_column"], "source_column": column}:
                    routes.setdefault((scope, name), set()).add(route)
        else:
            routes.setdefault((scope, column), set()).add(route)
    return routes


def template_fields(name):
    """The paths a Typst template asks for, in the order it declares them."""
    source = (SALES / name).read_text(encoding="utf-8")
    declared = source.split("#let kompress_fields = (\n", 1)[1].split("\n)\n", 1)[0]
    return re.findall(r'"([^"]+)"', declared)


class InvoiceParity(unittest.TestCase):
    def fields(self, source):
        fields = set()
        stack = []
        for token in re.findall(r"\{\{\s*([^{}]+?)\s*\}\}", source):
            if token.startswith("#"):
                stack.append(token[1:].strip())
                self.assertIn(tuple(stack), SCOPES)
            elif token.startswith("/"):
                self.assertEqual(stack.pop(), token[1:].strip())
            else:
                field = re.sub(r":\d+$", "", token)
                table, column = field.split(".", 1)
                self.assertEqual(table, SCOPES[tuple(stack)][0], field)
                fields.add((scope_for(stack), column))
        self.assertFalse(stack)
        return fields

    def test_every_invoice_form_uses_only_the_matching_outgoing_xml_sources(self):
        tables, mappings = outgoing()
        self.assertCountEqual([m["name"] for m in mappings], [
            "Peppol invoice", "Peppol credit note",
            "Peppol self-billing invoice", "Peppol self-billing credit note",
        ])
        routes = {m["name"]: xml_fields(tables, m) for m in mappings}
        invoice = routes["Peppol invoice"]
        forms = sorted(SALES.glob("faktura*.txt"))
        self.assertTrue({"faktura.txt", "faktura_eu.txt", "faktura_eu2.txt"} <= {p.name for p in forms})
        for path in forms:
            with self.subTest(form=path.name):
                fields = self.fields(path.read_text(encoding="utf-8"))
                for name, mapping in routes.items():
                    with self.subTest(mapping=name):
                        self.assertEqual(fields - mapping.keys(), set())
                        for field in fields:
                            self.assertEqual(mapping[field], invoice[field], field)

                # Deleting a field or replacing its placeholder with literal text
                # must fail even if all the remaining fields still match the XML.
                required = {
                    (): {
                        "Number", "Type code", "Issue date", "Tax point date", "Due date",
                        "Delivery date", "Period start", "Period end", "Currency code", "Note",
                        "Delivery name", "Delivery street", "Delivery postal code", "Delivery city",
                        "Delivery country", "Delivery note", "Sales order reference", "Order reference",
                        "Buyer reference", "Seller contact", "Seller telephone", "Seller legal information",
                        "Payee name", "Payment terms", "Line total", "Discount total", "Charge total",
                        "Tax exclusive total", "Tax total", "Tax inclusive total", "VAT currency code",
                        "VAT in EUR", "Prepaid amount", "Rounding amount", "Payable amount",
                    },
                    ("accounts",): {"IBAN", "Payment ID", "Payment provider ID", "Account name", "Payment means"},
                    ("items",): {
                        "Line ID", "VAT rate", "VAT category", "Item", "Seller item ID", "Quantity",
                        "Unit", "Unit price", "Price base quantity", "Line amount", "Description", "Line note",
                    },
                    ("items", "properties"): {"Name", "Value"},
                    ("rates",): {
                        "VAT rate", "VAT category", "Taxable amount", "Tax amount",
                        "Exemption reason code", "Exemption reason",
                    },
                }
                for party in ("Seller", "Buyer"):
                    required[()].update(f"{party} {column}" for column in (
                        "registration id", "vat id", "electronic address", "electronic address scheme",
                        "name", "street", "postal code", "city", "country",
                    ))
                for aliases, columns in required.items():
                    scope = scope_for(aliases)
                    actual = {column for owner, column in fields if owner == scope}
                    self.assertEqual(columns - actual, set(), f"{path.name} {aliases}: {columns - actual}")

    def test_every_typst_template_reads_only_columns_of_the_invoice_tables(self):
        tables, _ = outgoing()
        templates = sorted(path.name for path in SALES.glob("*.typ"))
        self.assertEqual(templates, ["delivery_note.typ", "invoice.typ", "proforma.typ"])
        for name in templates:
            fields = template_fields(name)
            self.assertCountEqual(fields, set(fields), name)
            for field in fields:
                with self.subTest(template=name, field=field):
                    # Every list hangs on the table before it through a link.
                    *lists, column = field.split("[].")
                    parent = "einvoices"
                    for table in lists:
                        self.assertIn(f"link({parent})", {c.get("field_type") for c in tables[table].values()})
                        parent = table
                    # A path through a link, such as Seller.DIC, is no column of the invoice table.
                    table, column = column.split(".", 1)
                    self.assertEqual(table, parent)
                    self.assertIn(column, tables[table])

    def test_every_typst_field_is_written_to_every_outgoing_xml(self):
        tables, mappings = outgoing()
        self.assertEqual(len(mappings), 4)
        for mapping in mappings:
            written = xml_fields(tables, mapping)
            for name in ("invoice.typ", "proforma.typ", "delivery_note.typ"):
                fields = template_fields(name)
                self.assertTrue(fields)
                for field in fields:
                    with self.subTest(mapping=mapping["name"], template=name, field=field):
                        *lists, column = field.split("[].")
                        # The templates attach the lists of a line via Line and all others via Invoice.
                        parents = ["einvoices", *lists]
                        scope = tuple((table, "Line" if parent == "einvoice_lines" else "Invoice")
                                      for parent, table in zip(parents, lists))
                        table, column = column.split(".", 1)
                        self.assertEqual(table, parents[-1])
                        self.assertIn((scope, column), written)

    def test_typst_tax_ids_and_accounts_have_no_print_only_columns(self):
        tables, _ = outgoing()
        self.assertEqual(tables["einvoices"]["Seller tax id"]["linked_value"],
                         {"link_column": "Seller", "source_column": "DIC"})
        account = {"IBAN", "Payment ID", "Payment means", "Payment means text", "Payment provider ID", "Account name"}
        for name, columns in (("invoice.typ", account), ("proforma.typ", account), ("delivery_note.typ", set())):
            with self.subTest(template=name):
                fields = template_fields(name)
                self.assertIn("einvoices.Seller tax id", fields)
                for party in ("Seller", "Buyer"):
                    self.assertIn(f"einvoices.{party} electronic address", fields)
                    self.assertIn(f"einvoices.{party} electronic address scheme", fields)
                prefix = "einvoice_accounts[].einvoice_accounts."
                self.assertEqual({field.removeprefix(prefix) for field in fields if field.startswith(prefix)}, columns)
                source = (SALES / name).read_text(encoding="utf-8")
                # A column that is read but not declared would only be missing on the paper.
                for absent in ("Buyer tax id", "Bank name", "banka:", '"Purpose"'):
                    self.assertNotIn(absent, source)
                self.assertNotRegex(source, r'part\(invoice, "(Seller|Buyer)"\)')

    def test_the_templates_read_the_contacts_the_terms_and_the_attachments(self):
        attachments = {"Document ID", "Document type code", "File name"}
        prefix = "einvoice_attachments[].einvoice_attachments."
        for name, terms, files in (("invoice.typ", True, attachments), ("proforma.typ", True, attachments),
                                   ("delivery_note.typ", False, set())):
            with self.subTest(template=name):
                fields = template_fields(name)
                for party in ("Seller", "Buyer"):
                    self.assertIn(f"einvoices.{party} email", fields)
                self.assertEqual("einvoices.Payment terms" in fields, terms)
                self.assertEqual({field.removeprefix(prefix) for field in fields if field.startswith(prefix)}, files)

    def test_the_templates_add_no_sentence_of_their_own(self):
        # Whatever the law wants on the paper has to come from the invoice, as in its XML.
        for name in ("invoice.typ", "proforma.typ", "delivery_note.typ"):
            source = re.sub(r"//[^\n]*", "", (SALES / name).read_text(encoding="utf-8"))
            with self.subTest(template=name):
                for sentence in ("prenesenie daňovej povinnosti", "oslobodené od dane", "vyhotovenie faktúry",
                                 "platiteľom", "daňový doklad", "vystavíme", "vrátane DPH", "čitateľná kópia",
                                 "v uvedenom množstve"):
                    self.assertNotIn(sentence.lower(), source.lower())
                self.assertNotRegex(source, r'"[^"\n]*\w{3}\."')

    def test_what_the_order_sends_is_written_to_every_outgoing_xml(self):
        tables, mappings = outgoing()
        connections = json.loads((SALES / "sklad_a_predaj2.kompress-connections.json").read_text(encoding="utf-8"))
        rule, = [r for r in connections["table_connections"] if r["name"] == "Faktúra zo Zákazky"]
        supplied = {(t["table"]["name"], p["column"]["name"])
                    for g in rule["groups"] for t in g["targets"] for p in t.get("pairs", [])}
        scopes = {
            "einvoices": (), "einvoice_accounts": (("einvoice_accounts", "Invoice"),),
            "einvoice_vat": (("einvoice_vat", "Invoice"),), "einvoice_references": (("einvoice_references", "Invoice"),),
            "einvoice_lines": (("einvoice_lines", "Invoice"),),
            "einvoice_line_codes": (("einvoice_lines", "Invoice"), ("einvoice_line_codes", "Line")),
            "einvoice_line_properties": (("einvoice_lines", "Invoice"), ("einvoice_line_properties", "Line")),
        }
        for mapping in mappings:
            written = xml_fields(tables, mapping)
            for table, column in (
                ("einvoices", "Buyer reference"), ("einvoices", "Note"), ("einvoices", "Payment terms"),
                ("einvoice_accounts", "Account name"), ("einvoice_accounts", "Payment provider ID"),
                ("einvoice_vat", "Exemption reason code"), ("einvoice_vat", "Exemption reason"),
                ("einvoice_lines", "Origin country"), ("einvoice_line_codes", "Code"), ("einvoice_line_codes", "Scheme"),
                ("einvoice_line_properties", "Name"), ("einvoice_line_properties", "Value"),
            ):
                with self.subTest(mapping=mapping["name"], table=table, column=column):
                    self.assertIn((table, column), supplied)
                    self.assertIn((scopes[table], column), written)
            # The number and the date of the original come with its link.
            for column, source in (("Original invoice number", "Number"), ("Original issue date", "Issue date")):
                with self.subTest(mapping=mapping["name"], column=column):
                    linked = tables["einvoice_references"][column]["linked_value"]
                    self.assertEqual((linked["link_column"], linked["source_column"]), ("Original invoice", source))
                    self.assertIn((scopes["einvoice_references"], column), written)
        self.assertIn(("einvoice_references", "Original invoice"), supplied)
        # A reference without a purpose would be refused with the whole order.
        self.assertTrue(tables["einvoice_references"]["Purpose"]["required"])
        self.assertIn(("einvoice_references", "Purpose"), supplied)

    def test_proforma_and_delivery_note_never_ask_for_what_they_must_not_print(self):
        tables, _ = outgoing()
        proforma, note = template_fields("proforma.typ"), template_fields("delivery_note.typ")
        for table in ("einvoice_vat", "einvoice_references"):
            self.assertFalse([field for field in proforma + note if table in field])
        for column in ("Tax total", "Tax inclusive total", "VAT in EUR", "Tax point date", "Delivery note"):
            self.assertNotIn(f"einvoices.{column}", proforma)
        for column in ("Note", "Type code", "Due date", "Tax point date"):
            self.assertNotIn(f"einvoices.{column}", note)
        self.assertFalse([field for field in note if "einvoice_accounts" in field or "discounts" in field])
        amounts = {(table, column) for table, columns in tables.items() for column, declared in columns.items()
                   if declared.get("field_type") == "money"}
        for field in note:
            table, column = field.split("[].")[-1].split(".", 1)
            self.assertNotIn((table, column), amounts)

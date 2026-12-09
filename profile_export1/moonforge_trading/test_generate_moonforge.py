"""Artifact-free checks for the Moonforge demo's cross-module contracts."""

import hashlib
import json
import re
import unittest
from collections import defaultdict
from decimal import Decimal

from generate_moonforge import OUTPUT, build_tables, dataset, document_contract, pricing
from bootstrap_moonforge import Bootstrap


class MoonforgeTests(unittest.TestCase):
    def setUp(self):
        self.tables = {t["name"]: t for t in build_tables()}
        self.data = {t["table"]: t["rows"] for t in dataset()["tables"]}

    def test_fixtures_are_self_contained_and_references_arrive_before_use(self):
        available = {"price_lists": {"catalogue"}, "ledger_accounts": set()}
        for batch in dataset()["tables"]:
            name = batch["table"]
            seen = set()
            columns = {c["display_name"] for c in self.tables[name]["columns"]}
            for row in batch["rows"]:
                self.assertNotIn(row["key"], seen)
                seen.add(row["key"])
                self.assertLessEqual(set(row["data"]), columns)
                for value in row["data"].values():
                    if isinstance(value, dict) and "ref" in value:
                        table, key = value["ref"]
                        self.assertIn(key, available.get(table, set()), f"{name}: {table}/{key}")
            available[name] = seen
            if name == "accounts":
                available["ledger_accounts"] = seen
        self.assertEqual(len(self.data["products"]), 10)
        self.assertEqual(len(self.data["customers"]), 10)

    def test_all_journals_balance_and_receipts_match_customer_payments(self):
        balances = defaultdict(Decimal)
        receipts = {}
        for row in self.data["journal"]:
            data = row["data"]
            debit = Decimal(data["Debit"]["amount"])
            credit = Decimal(data["Credit"]["amount"])
            self.assertFalse(debit and credit)
            balances[data["Journal"]] += debit - credit
            if data["Account"]["ref"] == ["ledger_accounts", "221"]:
                receipts[data["Reference"]] = debit
        self.assertEqual(len(balances), 30)
        self.assertTrue(all(value == 0 for value in balances.values()))
        self.assertEqual(receipts, {r["data"]["Reference"]: Decimal(r["data"]["Amount"]["amount"]) for r in self.data["payments"]})

    def test_line_totals_and_partial_payments_are_consistent(self):
        for name in ["quotes_lines", "orders_lines", "invoices_lines", "purchases_lines"]:
            for row in self.data[name]:
                data = row["data"]
                net = Decimal(data["Unit price"]["amount"]) * Decimal(data["Quantity"])
                self.assertEqual(net, Decimal(data["Net"]["amount"]))
                self.assertEqual(net + Decimal(data["VAT"]["amount"]), Decimal(data["Total"]["amount"]))
        for invoice, payment in zip(self.data["invoices_lines"], self.data["payments"]):
            self.assertLessEqual(abs(Decimal(invoice["data"]["Total"]["amount"]) - 2*Decimal(payment["data"]["Amount"]["amount"])), Decimal("0.01"))
        for rows in self.data.values():
            for row in rows:
                for value in row["data"].values():
                    if isinstance(value, dict) and "amount" in value:
                        self.assertEqual(value["currency"], "EUR")
                        self.assertRegex(value["amount"], r"^-?\d+\.\d{2}$")

    def test_templates_have_exact_bindings_and_pinned_source_hashes(self):
        contract, fields = document_contract(list(self.tables.values()), OUTPUT)
        self.assertEqual(len(contract["templates"]), 2)
        for template in contract["templates"]:
            source = template["source_code"]
            self.assertTrue(source.startswith("#let kompress_fields = ("))
            self.assertIn("#let kompress_render(data)", source)
            declaration = source.split(")", 1)[0]
            paths = re.findall(r'"([^"]+)"', declaration)
            self.assertEqual(set(paths), set(fields))
            self.assertEqual(len(paths), len(set(paths)))
            self.assertEqual(hashlib.sha256(source.encode()).hexdigest(), template["source_sha256"])
            bindings = [b for b in contract["invoice_bindings"] if b["template_name"] == template["name"]]
            self.assertEqual({b["field_path"] for b in bindings}, set(paths))
            for binding in bindings:
                self.assertIn(binding["column"], {c["physical_name"] for c in self.tables[binding["table"]]["columns"]})

    def test_pricing_roles_resolve_and_demonstrate_three_selection_cases(self):
        config = pricing()
        for source in config["sources"] + config["bindings"]:
            for ref in source["columns"].values():
                self.assertIn(ref["alias"], {c["display_name"] for c in self.tables[ref["table"]["name"]]["columns"]})
        wrench = [r["data"] for r in self.data["price_entries"] if r["data"]["Product"]["ref"][1] == "MF-001"]
        self.assertEqual({r["Unit price"]["amount"] for r in wrench}, {"65.00", "61.00", "59.00"})
        self.assertTrue(any("Customer" in r for r in wrench))
        self.assertTrue(any(Decimal(r["Minimum quantity"]) == 10 for r in wrench))

    def test_scripts_and_document_family_use_physical_columns(self):
        for table in self.tables.values():
            physical = {c["physical_name"] for c in table["columns"]}
            for script in table["scripts"]:
                self.assertIn(script["target_column"], physical)
                for owner, column in re.findall(r'\(steel_get_column "([^"]+)" "([^"]+)"\)', script["script"]):
                    self.assertIn(column, {c["physical_name"] for c in self.tables[owner]["columns"]})
                for link, column in re.findall(r'\(quantity-add "([^"]+)" "([^"]+)"', script["script"]):
                    target = next(l["target_table"] for l in table["links"] if l["physical_column"] == link)
                    self.assertTrue(next(c["quantity_ledger"] for c in self.tables[target]["columns"] if c["physical_name"] == column))
        self.assertEqual(self.tables["invoices_lines"]["root_table"], "invoices")
        exported = json.loads((OUTPUT / "moonforge_trading.kompress-profile.json").read_text())
        self.assertEqual(exported["version"], 4)
        self.assertTrue(all(t["create"] and not t["global"] for t in exported["tables"]))
        self.assertEqual(exported["tables"], list(self.tables.values()))

    def test_loader_preserves_typed_money_and_module_reference_paths(self):
        loader = Bootstrap.__new__(Bootstrap)
        loader.state = {"rows": {"customers": {"aurora": "42"}}}
        fields = [
            dict(name="Amount", acceptedKinds=["CELL_KIND_MONEY"]),
            dict(name="Customer", acceptedKinds=["CELL_KIND_LINK", "CELL_KIND_TEXT"]),
            dict(name="Account", moduleReference=True, acceptedKinds=["CELL_KIND_TEXT"]),
            dict(name="Date", acceptedKinds=["CELL_KIND_TEMPORAL"]),
        ]
        loader.descriptor = lambda _table: dict(fields=fields)
        encoded = loader.encode("test", {"Amount": {"amount": "10.5", "currency": "EUR"},
            "Customer": {"ref": ["customers", "aurora"]},
            "Account": {"ref": ["ledger_accounts", "311/001"]}, "Date": "2026-10-01"})
        self.assertEqual(encoded["Amount"], {"money": {"amount": "10.5", "currency": "EUR"}})
        self.assertEqual(encoded["Customer"], {"link": {"id": "42"}})
        self.assertEqual(encoded["Account"], {"text": "311/001"})
        self.assertEqual(encoded["Date"], {"temporal": "2026-10-01"})


if __name__ == "__main__":
    unittest.main()

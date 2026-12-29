"""Contract between the shipped sales profiles and Connected Tables."""

import json
from pathlib import Path
import unittest


class WarehouseReservations(unittest.TestCase):
    def test_only_manual_issues_consume_the_matching_order_and_card(self):
        for name in ("sklad_a_predaj", "sklad_a_predaj2"):
            with self.subTest(profile=name):
                path = Path(__file__).with_name(f"{name}.kompress-profile.json")
                profile = json.loads(path.read_text(encoding="utf-8"))
                tables = {t["name"]: t for t in profile["tables"]}
                targets = [
                    (rule, target)
                    for rule in profile["profile"]["table_connections"] if rule.get("follow")
                    for group in rule["groups"] for target in group["targets"]
                ]
                self.assertFalse(any(t["table"]["name"] == "Vydaj" for _, t in targets))
                (rule, hold), = [(r, t) for r, t in targets if t["table"]["name"] == "Rezervacia"]
                self.assertEqual(rule["source"]["name"], "Tovar")
                state, = rule["conditions"]
                self.assertEqual(state["column"]["name"], "Stav")
                self.assertCountEqual(state["values"], ["p", "v", "k", "fs", "fv"])
                pairs = {p["column"]["name"]: p["value"]["kind"] for p in hold["pairs"]}
                remaining = pairs["Pocet_MJ"]["Remaining"]
                self.assertEqual(remaining["owner"], pairs["Zakazka"]["Source"])
                self.assertEqual(remaining["item"], pairs["Karta"]["Source"])
                for key, table, column, kind in [
                    ("owner", "Tovar", "C.Zakazky", "link(Zakazka)"),
                    ("item", "Tovar", "C.Karty", "link(Skladova_karta)"),
                    ("amount", "Tovar", "PocetMJ", "numeric"),
                    ("via", "Vydaj", "Zakazka", "link(Zakazka)"),
                    ("used_item", "Vydaj", "Karta", "link(Skladova_karta)"),
                    ("used_amount", "Vydaj", "Pocet_MJ", "numeric"),
                ]:
                    self.assertEqual(remaining[key], {"table": {"name": table}, "name": column})
                    field = next(c for c in tables[table]["columns"] if c["name"] == column)
                    self.assertEqual(field["field_type"], kind)
                    if table == "Vydaj":
                        self.assertEqual(field.get("required", False), key != "via")

                policy = tables["Skladova_karta"]["lifecycle_policy"]
                self.assertTrue({"Volne", "Rezervovane", "Pocet_MJ"}.issubset(policy["nonnegative_ledger_columns"]))
                for table, postings in [
                    ("Rezervacia", [("Rezervovane", "add"), ("Volne", "subtract")]),
                    ("Vydaj", [("Pocet_MJ", "subtract"), ("Volne", "subtract")]),
                ]:
                    quantity = next(c for c in tables[table]["columns"] if c["name"] == "Pocet_MJ")
                    self.assertCountEqual(
                        [(p["link_column"], p["target_column"], p.get("direction", "add"))
                         for p in quantity["ledger_postings"]],
                        [("Karta", target, direction) for target, direction in postings],
                    )


if __name__ == "__main__":
    unittest.main()

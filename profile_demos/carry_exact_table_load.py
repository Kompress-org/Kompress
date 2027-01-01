#!/usr/bin/env python3
"""Load the same books through visible ACCOUNTING source rows, never PostJournal."""
import argparse
import json
import sys
import uuid
from datetime import datetime, timezone
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import carry_exact_sk_load as base

OLD, NEW = "test_carry_exact_2025", "test_carry_exact_2026"
STATE = HERE / "carry_exact_table_state.json"
OUT = HERE / "carry_exact_table_results"
TABLE = "uctovne_doklady"


def configure():
    base.OLD, base.NEW, base.STATE, base.OUT = OLD, NEW, STATE, OUT


def require_permissions(api):
    result = api.auth("ListRolePermissions", {"role": "accountant"}, api.admin)
    grants = {(p["object"], p["action"]) for p in result.get("effectivePermissions", [])}
    missing = []
    for profile in (OLD, NEW):
        for obj, wildcard in ((f"data:{profile}/*", "data:*"),
                              (f"journal:{profile}", "journal:*")):
            for action in ("read", "insert", "update", "delete"):
                granted = f"PERMISSION_ACTION_{action.upper()}"
                if (obj, granted) not in grants and (wildcard, granted) not in grants:
                    missing.append(f"{obj} {action}")
    if missing:
        raise RuntimeError("Missing accountant grants; no rows written:\n" + "\n".join(missing))
    print("Accountant permissions cover both profiles", flush=True)


class Loader(base.Loader):
    def profile(self, name, modules, grants):
        super().profile(name, modules, grants)
        self.once(f"documents:{name}", lambda: self.api.td("PostTableDefinition", {
            "profile_name": name, "table_name": TABLE, "accounting_currency": "EUR",
            "columns": [{"name": "accounting", "field_type": "ACCOUNTING", "currency": "EUR"},
                        {"name": "popis", "field_type": "TEXT"}],
            "row_display_columns": ["name", "popis", "tax_point_date", "account", "debit", "credit"],
        }) and True)

    def journals(self, profile, books):
        for journal in books.journals:
            journal_ids = set()
            for index, (side, account, amount) in enumerate(journal.lines, 1):
                def post(side=side, account=account, amount=amount):
                    payload = {"row": {"profile_name": profile, "table_name": TABLE, "data": base.value_writes({
                        "name": base.text(journal.name), "popis": base.text(journal.description),
                        "tax_point_date": {"temporal": journal.day.isoformat()},
                        "account": base.text(account),
                        "debit" if side == "D" else "credit": {
                            "money": {"amount": str(amount), "currency": "EUR"}},
                    })}}
                    key = uuid.uuid5(uuid.NAMESPACE_URL, f"{profile}/{TABLE}/{journal.name}/{index}")
                    return self.api.call("tables_data.proto",
                        "kompress.tables_data.TablesData/PostAccountingTableData", payload,
                        headers=[f"idempotency-key: {key}",
                                 f"operation-created-at: {datetime.now(timezone.utc).isoformat().replace('+00:00', 'Z')}"])
                row = self.once(f"row:{profile}:{journal.name}:{index}", post)
                refs = [r for r in row.get("moduleRecords", [])
                        if r["moduleId"] == "accounting" and r["tableName"] == "journal_books"]
                if len(refs) != 1:
                    raise RuntimeError(f"Missing journal reference: {row}")
                journal_ids.add(int(refs[0]["recordId"]))
            if len(journal_ids) != 1:
                raise RuntimeError(f"Document {journal.name} produced multiple journals: {journal_ids}")
            journal_id = journal_ids.pop()
            self.once(f"journal:{profile}:{journal.name}", lambda: journal_id)
            self.once(f"closed:{profile}:{journal.name}", lambda: self.api.acc(
                "CloseJournal", {"profile_name": profile, "journal_id": str(journal_id)}) and True)
        print(f"{profile}: {len(books.journals)} documents posted as source rows and closed", flush=True)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--server", default="[::1]:50051")
    parser.add_argument("--admin", default="admin")
    parser.add_argument("--admin-password", default="")
    args = parser.parse_args()
    configure()
    api = base.Api(args.server)
    api.admin = api.auth("Login", {"identifier": args.admin, "password": args.admin_password}, "")["accessToken"]
    require_permissions(api)
    api.token = api.auth("Login", {"identifier": "filipko", "password": ""}, "")["accessToken"]
    Loader(api, ("filipko", "", False)).run()


if __name__ == "__main__":
    main()

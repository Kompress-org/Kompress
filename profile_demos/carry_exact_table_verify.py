#!/usr/bin/env python3
"""Verify carry balances and every source-linked document against the original books."""
import json
import sys
from collections import Counter
from decimal import Decimal
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import carry_exact_table_load as table
import carry_exact_sk_verify as carry


def main():
    table.configure()
    carry.OLD, carry.NEW, carry.STATE = table.OLD, table.NEW, table.STATE
    result = carry.main()
    parser = carry.argparse.ArgumentParser()
    parser.add_argument("--server", default="[::1]:50051")
    parser.add_argument("--accountant", default="filipko")
    parser.add_argument("--accountant-password", default="")
    args = parser.parse_args()
    api = table.base.Api(args.server)
    api.token = api.auth("Login", {"identifier": args.accountant, "password": args.accountant_password}, "")["accessToken"]
    state = json.loads(table.STATE.read_text())
    old, profit, tax = table.base.data.year_2025()
    closing = {a: v for a, v in table.base.data.balances(old.journals).items()
               if table.base.data.CLASS.get(a) not in ("N", "V") and a not in ("701", "702", "710")}
    new = table.base.data.year_2026(closing, tax, profit - tax)
    for profile, books in ((table.OLD, old), (table.NEW, new)):
        failures = []
        for expected in books.journals:
            journal = api.acc("GetJournal", {"profile_name": profile,
                "journal_id": str(state[f"journal:{profile}:{expected.name}"])})
            lines = [line for line in journal.get("lines", []) if not line.get("deleted")]
            actual = Counter(("D" if line["side"] == "JOURNAL_SIDE_DEBIT" else "C",
                              line["account"], Decimal(line["amount"]["amount"])) for line in lines)
            source_ids = {int(state[f"row:{profile}:{expected.name}:{i}"]["insertedId"])
                          for i in range(1, len(expected.lines) + 1)}
            if (not journal.get("closed") or journal.get("journalName") != expected.name
                    or actual != Counter(expected.lines)
                    or {int(line.get("sourceRecordId", 0)) for line in lines} != source_ids
                    or any(line.get("sourceTableName") != table.TABLE
                           or line.get("postingDate") != expected.day.isoformat()
                           or line["amount"]["currency"] != "EUR" for line in lines)):
                failures.append(expected.name)
        count = int(api.call("tables_data.proto", "kompress.tables_data.TablesData/GetTableDataCount",
                             {"profile_name": profile, "table_name": table.TABLE}).get("count", 0))
        expected_count = sum(len(j.lines) for j in books.journals)
        ok = not failures and count == expected_count
        print(f"{'OK  ' if ok else 'FAIL'} {profile}: {len(books.journals)} closed documents, "
              f"{count}/{expected_count} source rows; amounts, accounts, dates and source links")
        if not ok:
            print(f"     mismatched documents: {failures}")
            result = 1
    return result


if __name__ == "__main__":
    sys.exit(main())

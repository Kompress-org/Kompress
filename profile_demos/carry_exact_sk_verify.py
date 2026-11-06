#!/usr/bin/env python3
"""Check the carried 2026 opening against the 2025 books, as the server reports them.

    python3 -I profile_demos/carry_exact_sk_verify.py [--accountant filipko --accountant-password '']
"""
import argparse
import sys
from decimal import Decimal
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))
import carry_exact_sk_data as data  # noqa: E402
from carry_exact_sk_load import NEW, OLD, STATE, Api  # noqa: E402
import json  # noqa: E402


def journal_totals(api, profile, ids):
    totals, dates = {}, set()
    for journal_id in ids:
        journal = api.acc("GetJournal", {"profile_name": profile, "journal_id": str(journal_id)})
        for line in journal.get("lines", []):
            if line.get("deleted"):
                continue
            amount = Decimal(line["amount"]["amount"])
            sign = 1 if line["side"] == "JOURNAL_SIDE_DEBIT" else -1
            totals[line["account"]] = totals.get(line["account"], Decimal(0)) + sign * amount
            dates.add(line.get("postingDate"))
    return totals, dates


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--server", default="[::1]:50051")
    parser.add_argument("--accountant", default="filipko")
    parser.add_argument("--accountant-password", default="")
    args = parser.parse_args()
    api = Api(args.server)
    api.token = api.auth("Login", {"identifier": args.accountant, "password": args.accountant_password}, "")["accessToken"]
    state = json.loads(STATE.read_text())
    old_period, new_period = state["period:2025"], state["period:2026"]

    carry = api.acc("ListCarryAccounts", {"target_period_id": str(new_period)})
    opening, opening_dates = journal_totals(api, NEW, carry["openingJournalIds"])
    closing, closing_dates = journal_totals(api, OLD, carry["closingJournalIds"])

    books, profit, tax = data.year_2025()
    expected = {account: value for account, value in data.balances(books.journals).items()
                if value and data.CLASS.get(account) not in ("N", "V") and account not in ("701", "702", "710")}
    expected["431001"] = -(profit - tax)
    carried = {account: value for account, value in opening.items() if account != "701" and value}

    snapshot = api.acc("ListPeriodBalances", {"period_id": str(old_period)})["balances"]
    result_left = [row["account"] for row in snapshot
                   if data.CLASS.get(row["account"]) in ("N", "V") and Decimal(row["closingBalance"]["amount"])]

    checks = [
        ("carry preview has no issues", not carry.get("issues")),
        ("closing entries dated 2025-12-31", closing_dates == {"2025-12-31"}),
        ("opening entries dated 2026-01-01", opening_dates == {"2026-01-01"}),
        ("702 nets to zero", closing.get("702", Decimal(0)) == 0),
        ("701 nets to zero", opening.get("701", Decimal(0)) == 0),
        ("every analytical balance opens unchanged", carried == expected),
        ("profit after tax opens on 431001", carried.get("431001") == -(profit - tax)),
        ("overpayment 311001 opens as credit 100.00", carried.get("311001") == Decimal("-100.00")),
        ("no expense or revenue balance left in 2025", not result_left),
    ]
    for name, ok in checks:
        print(("OK   " if ok else "FAIL ") + name)
    for account in sorted(set(carried) | set(expected)):
        if carried.get(account) != expected.get(account):
            print(f"     {account}: opened {carried.get(account)}, expected {expected.get(account)}")
    return 0 if all(ok for _, ok in checks) else 1


if __name__ == "__main__":
    sys.exit(main())

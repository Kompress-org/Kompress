#!/usr/bin/env python3
"""Build the Demo s.r.o. year-close demo on a running server over gRPC.

demo_sro_2025 is opened from 2024 balances, booked for the whole year and
closed. Closing it runs carry_exact, which opens demo_sro_2026. Q1 2026 is then
booked on top of the carried balances.

    python3 -I profile_demos/carry_exact_sk_load.py [--server [::1]:50051]

The state file next to this script makes reruns resume instead of duplicating.
"""
import argparse
import json
import subprocess
import sys
import uuid
from datetime import datetime, timezone
from decimal import Decimal
from pathlib import Path

HERE = Path(__file__).resolve().parent
sys.path.insert(0, str(HERE))
import carry_exact_sk_data as data  # noqa: E402

PROTO = HERE.parent / "common" / "proto"
OLD, NEW = "demo_sro_2025", "demo_sro_2026"
CHART_TABLE = "uctovy_rozvrh"
STATE = HERE / "carry_exact_sk_state.json"
OUT = HERE / "carry_exact_sk_results"
# Accounting calls that need struct:accounting (admin); the rest run as the accountant.
STRUCTURAL = {"ConfigureAccountingPeriod", "CloseAccountingPeriod", "ReopenAccountingPeriod"}


class Api:
    """Admin token for structure (profiles, tables, users), accountant token for data."""

    def __init__(self, server):
        self.server, self.admin, self.token = server, "", ""

    def call(self, proto, method, payload, token=None, headers=()):
        token = self.token if token is None else token
        command = ["grpcurl", "-plaintext", "-import-path", str(PROTO), "-proto", proto, "-d", "@"]
        if token:
            command += ["-H", f"authorization: Bearer {token}"]
        for header in headers:
            command += ["-H", header]
        command += [self.server, method]
        done = subprocess.run(command, input=json.dumps(payload, ensure_ascii=False),
                              text=True, capture_output=True)
        if done.returncode:
            raise RuntimeError(f"{method} {json.dumps(payload, ensure_ascii=False)[:300]}\n"
                               f"{done.stderr.strip() or done.stdout.strip()}")
        return json.loads(done.stdout or "{}")

    def td(self, method, payload):
        return self.call("table_definition.proto", f"kompress.table_definition.TableDefinition/{method}", payload, self.admin)

    def auth(self, method, payload, token=None):
        return self.call("auth.proto", f"kompress.auth.AuthService/{method}", payload, token)

    def acc(self, method, payload):
        token = self.admin if method in STRUCTURAL else None
        return self.call("accounting.proto", f"kompress.accounting.Accounting/{method}", payload, token)

    def insert(self, profile, table, values):
        payload = {"profile_name": profile, "table_name": table, "data": value_writes(values)}
        # The same row always sends the same key, so a retried insert cannot duplicate it.
        key = uuid.uuid5(uuid.NAMESPACE_URL, json.dumps(payload, ensure_ascii=False, sort_keys=True))
        return int(self.call("tables_data.proto", "kompress.tables_data.TablesData/PostTableData",
                             payload, headers=[f"idempotency-key: {key}",
                                               f"operation-created-at: {datetime.now(timezone.utc):%Y-%m-%dT%H:%M:%SZ}"])["insertedId"])


def value_writes(values):
    return {name: {"value": cell} for name, cell in values.items()}


def text(value):
    return {"text": value}


def integer(value):
    return {"integer": str(value)}


class Loader:
    def __init__(self, api, user):
        self.api, self.user = api, user
        self.state = json.loads(STATE.read_text()) if STATE.exists() else {}

    def save(self):
        STATE.write_text(json.dumps(self.state, ensure_ascii=False, indent=1))

    def once(self, key, action):
        if key not in self.state:
            self.state[key] = action()
            self.save()
        return self.state[key]

    def accountant(self, user, password, create):
        """Admins may not write rows; books are written by an accountant with grants on both years."""
        if create:
            self.once(f"user:{user}", lambda: self.api.auth("Register", {
                "username": user, "password": password, "password_confirmation": password,
                "timezone": "Europe/Bratislava", "phone_country": "SK"}, "") and True)
            self.once(f"role:{user}", lambda: self.api.auth(
                "AssignUserRole", {"username": user, "role": "accountant"}, self.api.admin) and True)
            for profile in (OLD, NEW):
                for obj in (f"data:{profile}/*", f"journal:{profile}"):
                    for action in ("read", "insert", "update", "delete"):
                        self.once(f"grant:{obj}:{action}", lambda: self.api.auth("GrantPermission", {
                            "role": "accountant", "object": obj,
                            "action": f"PERMISSION_ACTION_{action.upper()}"}, self.api.admin) and True)
        self.api.token = self.api.auth("Login", {"identifier": user, "password": password}, "")["accessToken"]

    def profile(self, name, modules, grants):
        self.once(f"profile:{name}", lambda: self.api.td(
            "CreateProfile", {"profile_name": name, "accounting_currency": "EUR"}) and True)
        self.once(f"modules:{name}", lambda: self.api.td("SetModuleConfiguration", {
            "scope": {"profile_name": name}, "enabled_modules": modules,
            "data_access_updates": grants}) and True)
        self.once(f"table:{name}", lambda: self.api.td("PostTableDefinition", {
            "profile_name": name, "table_name": CHART_TABLE, "accounting_currency": "EUR",
            "columns": [
                {"name": "Účet", "field_type": "account", "required": True},
                {"name": "Názov", "field_type": "TEXT"},
                {"name": "Druh", "field_type": "account_statement_class"},
                {"name": "Strana", "field_type": "account_balance_side"},
            ],
            "row_display_columns": ["Účet", "Názov"],
        }) and True)

    def chart(self, name):
        for number, title, kind, side in data.CHART:
            values = {"Účet": text(number), "Názov": text(title), "Strana": text(side)}
            if kind:
                values["Druh"] = text(kind)
            self.once(f"account:{name}:{number}", lambda: self.api.insert(name, CHART_TABLE, values))

    def ledger_id(self, profile, number):
        """Rows in the chart create ledger accounts; find the one with this number."""
        def find():
            for position in range(1, len(data.CHART) + 1):
                row = self.api.call("tables_data.proto", "kompress.tables_data.TablesData/GetTableDataByPosition",
                                    {"profile_name": profile, "table_name": "ledger_accounts", "position": position,
                                     "navigation_mode": "ROW_NAVIGATION_MODE_POSITION"})
                if row["data"]["number"] == number:
                    return int(row["data"]["id"])
            raise RuntimeError(f"No ledger account {number} in {profile}")
        return self.once(f"ledger:{profile}:{number}", find)

    def journals(self, profile, books):
        for journal in books.journals:
            def post(journal=journal):
                return int(self.api.acc("PostJournal", {
                    "profile_name": profile, "currency": "EUR", "journal_name": journal.name,
                    "description": journal.description, "accounting_date": journal.day.isoformat(),
                    "lines": [{"side": "JOURNAL_SIDE_DEBIT" if side == "D" else "JOURNAL_SIDE_CREDIT",
                               "account": account, "amount": {"amount": str(amount), "currency": "EUR"}}
                              for side, account, amount in journal.lines],
                })["id"])
            journal_id = self.once(f"journal:{profile}:{journal.name}", post)
            self.once(f"closed:{profile}:{journal.name}", lambda: self.api.acc(
                "CloseJournal", {"profile_name": profile, "journal_id": str(journal_id)}) and True)

    def write(self, name, payload):
        OUT.mkdir(exist_ok=True)
        (OUT / name).write_text(json.dumps(payload, ensure_ascii=False, indent=1))

    def run(self):
        grant = [{"requesting_module": "carry_exact",
                  "export_id": {"providing_module": "accounting", "name": "period_balances", "version": 1},
                  "decision": "MODULE_DATA_ACCESS_DECISION_ALLOW"}]
        self.profile(OLD, ["accounting"], [])
        self.profile(NEW, ["accounting", "carry_exact"], grant)
        self.accountant(*self.user)
        self.chart(OLD)
        self.chart(NEW)

        year = "ACCOUNTING_PERIOD_TYPE_YEAR"
        old_period = self.once("period:2025", lambda: int(self.api.acc("ConfigureAccountingPeriod", {
            "profile_name": OLD, "period_start": "2025-01-01", "period_type": year})["id"]))
        new_period = self.once("period:2026", lambda: int(self.api.acc("ConfigureAccountingPeriod", {
            "profile_name": NEW, "period_start": "2026-01-01", "period_type": year,
            "previous_period_id": str(old_period)})["id"]))

        # Náklady a výnosy sa uzatvárajú na 710.
        result = self.ledger_id(OLD, "710")
        self.once("pl_rule:2025", lambda: self.api.insert(OLD, "pl_rules", {"result_account": {"link": {"id": str(result)}}}))

        # Prenos zostatkov: súvahové účty cez 702 / 701, výsledok 710 otvára na 431001.
        settings = self.once("carry:settings", lambda: self.api.insert(NEW, "carry_account_settings", {
            "target_period_id": integer(new_period),
            "closing_account": integer(self.ledger_id(OLD, "702")),
            "opening_account": integer(self.ledger_id(NEW, "701")),
            "root_level": integer(3),
        }))
        # 343 DPH can be on either side, so it has no A/P class and is selected by number.
        for key, field, value in (("A", "account_type", "A"), ("P", "account_type", "P"),
                                  ("343", "account_number", "343"), ("710", "account_number", "710")):
            self.once(f"carry:select:{key}", lambda: self.api.insert(NEW, "carry_account_closing_rules", {
                "settings_id": integer(settings), field: text(value), "action": text("include")}))
        self.once("carry:rule:710", lambda: self.api.insert(NEW, "carry_account_rules", {
            "settings_id": integer(settings), "source_root": text("710"), "target_root": text("431001")}))

        books_2025, profit, tax = data.year_2025()
        self.journals(OLD, books_2025)

        if "closed:2025" not in self.state:
            preview = self.api.acc("ListCarryAccounts", {"target_period_id": str(new_period)})
            self.write("1_preview_before_close.json", preview)
            if preview.get("issues"):
                raise RuntimeError(f"Carry preview has issues, not closing 2025: {preview['issues']}")
            self.write("2_balances_2025_before_close.json", self.api.acc("ListPeriodBalances", {"period_id": str(old_period)}))
        self.once("closed:2025", lambda: self.api.acc("CloseAccountingPeriod", {"period_id": str(old_period)}) and True)
        self.write("3_carry_after_close.json", self.api.acc("ListCarryAccounts", {"target_period_id": str(new_period)}))

        closing = data.balances(books_2025.journals)
        closing = {a: v for a, v in closing.items() if data.CLASS.get(a) not in ("N", "V") and a not in ("701", "702", "710")}
        books_2026 = data.year_2026(closing, tax, profit - tax)
        self.journals(NEW, books_2026)
        print(f"2025: {len(books_2025.journals)} journals, profit {profit} EUR, tax {tax} EUR, "
              f"after tax {profit - tax} EUR")
        print(f"2026: {len(books_2026.journals)} journals; results in {OUT}")


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--server", default="[::1]:50051")
    parser.add_argument("--admin", default="admin")
    parser.add_argument("--admin-password", default="")
    parser.add_argument("--accountant", default="demo_uctovnik")
    parser.add_argument("--accountant-password", default="demo_uctovnik")
    parser.add_argument("--create-accountant", action="store_true",
                        help="register the accountant and grant the accountant role access to both demo profiles")
    args = parser.parse_args()
    api = Api(args.server)
    api.admin = api.auth("Login", {"identifier": args.admin, "password": args.admin_password}, "")["accessToken"]
    Loader(api, (args.accountant, args.accountant_password, args.create_accountant)).run()


if __name__ == "__main__":
    main()

#!/usr/bin/env python3
"""Install Moonforge through the existing ERP API, in small resumable steps.

No builds, migrations, dependencies, other profiles, or background servers are
started. Credentials and checkpoints stay in ignored, owner-readable files.
"""

from __future__ import annotations

import argparse
import base64
from datetime import datetime, timezone
import hashlib
import json
import os
import re
from pathlib import Path
from decimal import Decimal
import secrets
import subprocess
import uuid
from urllib.parse import unquote, urlparse

from generate_moonforge import OUTPUT, PROFILE, ROOT, money, PRODUCTS, document_contract, build_tables


AUTH = "komp_ac.auth.AuthService/"
TD = "komp_ac.table_definition.TableDefinition/"
ROWS = "komp_ac.tables_data.TablesData/"
STRUCT = "komp_ac.table_structure.TableStructureService/"
PRICING = "komp_ac.pricing.Pricing/"


def private_json(path, content):
    temporary = path.with_suffix(path.suffix + ".tmp")
    descriptor = os.open(temporary, os.O_CREAT | os.O_WRONLY | os.O_TRUNC, 0o600)
    with os.fdopen(descriptor, "w") as file:
        json.dump(content, file, indent=2)
        file.write("\n")
    temporary.replace(path)


class Bootstrap:
    def __init__(self, args):
        self.args = args
        self.output = args.directory
        self.blueprint = (self.output / "moonforge_trading.komp-ac-profile.json").read_text()
        self.data = json.loads((self.output / "demo-data.json").read_text())
        self.digest = hashlib.sha256((self.blueprint + json.dumps(self.data, sort_keys=True)).encode()).hexdigest()
        self.state_path = self.output / "bootstrap-state.local.json"
        self.state = json.loads(self.state_path.read_text()) if self.state_path.exists() else {}
        self.descriptors = {}
        self.dirty = False
        self.new_credentials = None
        self.token = None
        identity = self.call(AUTH + "GetServerIdentity", {})["instanceId"]
        self.check_active_database(identity)
        if self.state and (self.state.get("profile") != args.profile or self.state.get("identity") != identity):
            raise RuntimeError("Checkpoint belongs to a different profile or database")
        self.state = self.state or dict(profile=args.profile, identity=identity, digest=self.digest, rows={}, steps={})
        login = self.call(AUTH + "Login", dict(identifier=args.admin_user, password=os.environ.get("MOONFORGE_ADMIN_PASSWORD", "")))
        self.token = login["accessToken"]
        self.admin_token = self.token
        if self.state.get("digest") != self.digest:
            tree = self.call(TD + "GetProfileTree", {})
            exists = any(p["name"] == args.profile for p in tree.get("profiles", []))
            if self.state["steps"].get("create") or exists:
                raise RuntimeError("Blueprint/data changed after installation started; use a fresh output directory and profile")
            self.state["digest"] = self.digest

    def check_active_database(self, identity):
        lines = (ROOT / ".env").read_text().splitlines()
        url = next(line.split("=", 1)[1].strip().strip('"').strip("'")
                   for line in lines if line.startswith("DATABASE_URL="))
        database = urlparse(url)
        result = subprocess.run(["psql", "-X", "-Atc", "SELECT instance_id FROM public.server_identity"],
            env=dict(os.environ, PGDATABASE=unquote(database.path.lstrip("/")),
                PGHOST=database.hostname or "localhost", PGPORT=str(database.port or 5432),
                PGUSER=unquote(database.username or ""), PGPASSWORD=unquote(database.password or ""), PGCONNECT_TIMEOUT="3"),
            text=True, capture_output=True, timeout=4)
        if result.returncode or result.stdout.strip() != identity:
            raise RuntimeError("The running API must use exactly the active database in the repository .env")

    def call(self, method, data, operation=None):
        timeout = self.args.import_timeout if method == TD + "ImportProfileBlueprint" else 4
        command = ["grpcurl", "-plaintext", "-max-time", str(timeout)]
        if self.token:
            command += ["-H", "authorization: Bearer " + self.token]
        if operation:
            key = str(uuid.uuid5(uuid.NAMESPACE_URL, self.state["identity"] + "/" + self.args.profile + "/" + operation))
            command += ["-H", "idempotency-key: " + key,
                        "-H", "operation-created-at: " + datetime.now(timezone.utc).isoformat()]
        command += ["-d", "@", self.args.server, method]
        result = subprocess.run(command, input=json.dumps(data), text=True,
                                capture_output=True, timeout=timeout+1)
        if result.returncode:
            raise RuntimeError(method + ": " + result.stderr.strip())
        return json.loads(result.stdout or "{}")

    def save(self):
        self.dirty = True

    def flush(self):
        if self.new_credentials is not None:
            private_json(self.output / "operator-credentials.local.json", self.new_credentials)
        if self.dirty:
            private_json(self.state_path, self.state)

    def plan(self, blueprint=None):
        plan = self.call(TD + "PlanProfileBlueprintImport", dict(
            targetProfileName=self.args.profile, blueprintJson=blueprint or self.blueprint))
        conflicts = [a for a in plan.get("actions", []) if a["action"] == "conflict"]
        print(json.dumps(dict(can_import=plan.get("canImport", False), actions=len(plan.get("actions", [])), conflicts=conflicts), indent=2))
        if not plan.get("canImport"):
            raise RuntimeError("Blueprint import plan is not executable")
        return plan

    def create(self):
        tree = self.call(TD + "GetProfileTree", {})
        exists = any(p["name"] == self.args.profile for p in tree.get("profiles", []))
        if exists and not self.state_path.exists():
            raise RuntimeError("Destination already exists without this loader's checkpoint; refusing to modify it")
        if self.state["steps"].get("structure"):
            print("Profile structure already installed; continue with --step scripts")
            return
        structure = json.loads(self.blueprint)
        for table in structure["tables"]:
            table["scripts"] = []
        structure = json.dumps(structure)
        plan = self.plan(structure)
        self.save()
        result = self.call(TD + "ImportProfileBlueprint", dict(targetProfileName=self.args.profile,
            blueprintJson=structure, expectedPlanSha256=plan["planSha256"]))
        self.state["steps"]["structure"] = True
        self.save()
        print(json.dumps(result))

    def scripts(self):
        if not self.state["steps"].get("structure"):
            raise RuntimeError("Create the profile structure first")
        tables = {t["name"]: t for t in json.loads(self.blueprint)["tables"]}
        def alias(table, physical):
            return next(c["display_name"] for c in tables[table]["columns"] if c["physical_name"] == physical)
        count = 0
        for name, table in tables.items():
            for script in table["scripts"]:
                marker = name+"/"+script["target_column"]
                if marker in self.state.get("scripts", []):
                    continue
                expression = re.sub(r'\(steel_get_column "([^"]+)" "([^"]+)"\)',
                    lambda m: f'(steel_get_column "{m[1]}" "{alias(m[1], m[2])}")', script["script"])
                expression = re.sub(r'\(steel_related_aggregate "([^"]+)" "([^"]+)" "([^"]+)"',
                    lambda m: f'(steel_related_aggregate "{m[1]}" "{m[2]}" "{alias(m[2], m[3])}"', expression)
                def quantity_alias(match):
                    target = next(link["target_table"] for link in table["links"] if link["physical_column"] == match[1])
                    return f'(quantity-add "{alias(name, match[1])}" "{alias(target, match[2])}"'
                expression = re.sub(r'\(quantity-add "([^"]+)" "([^"]+)"', quantity_alias, expression)
                self.call("komp_ac.table_script.TableScript/PostTableScript", dict(
                    tableDefinitionId=self.descriptor(name)["tableId"], targetColumn=alias(name, script["target_column"]),
                    script=expression, description=script["description"]))
                self.state.setdefault("scripts", []).append(marker)
                self.save()
                count += 1
                if count >= self.args.limit:
                    print(f"Installed {len(self.state['scripts'])} calculation scripts; continue --step scripts")
                    return
        self.state["steps"]["create"] = True
        self.save()
        print("All calculation scripts installed; ready for --step operator and --step seed")

    def operator(self):
        if not self.state["steps"].get("create"):
            raise RuntimeError("Create the demo profile first")
        path = self.output / "operator-credentials.local.json"
        if path.exists():
            credentials = json.loads(path.read_text())
        else:
            credentials = dict(username="moonforge_operator", password=secrets.token_urlsafe(24), role="moonforge_demo")
            users = self.call(AUTH + "ListUsers", {}).get("users", [])
            if any(u["username"] == credentials["username"] for u in users):
                raise RuntimeError("Demo operator already exists without matching local credentials")
            self.new_credentials = credentials
        if not self.state["steps"].get("operator"):
            roles = self.call(AUTH + "ListRoles", {}).get("roles", [])
            if not any(r["name"] == credentials["role"] for r in roles):
                self.call(AUTH + "AddRole", dict(name=credentials["role"]))
            users = self.call(AUTH + "ListUsers", {}).get("users", [])
            if not any(u["username"] == credentials["username"] for u in users):
                self.call(AUTH + "Register", dict(username=credentials["username"],
                    email="operator@moonforge.example", password=credentials["password"],
                    passwordConfirmation=credentials["password"], timezone="Europe/Bratislava", phoneCountry="SK"))
            self.call(AUTH + "AssignUserRole", dict(username=credentials["username"], role=credentials["role"]))
            for action in ["read", "insert", "update", "delete", "import"]:
                self.call(AUTH + "GrantPermission", dict(role=credentials["role"],
                    object=f"data:{self.args.profile}/*", action=action))
            for action in ["read", "insert", "update"]:
                self.call(AUTH + "GrantPermission", dict(role=credentials["role"],
                    object=f"journal:{self.args.profile}", action=action))
            self.state["steps"]["operator"] = True
            self.save()
        result = self.call(AUTH + "Login", dict(identifier=credentials["username"], password=credentials["password"]))
        self.token = result["accessToken"]

    def descriptor(self, table):
        if table not in self.descriptors:
            self.descriptors[table] = self.call(STRUCT + "GetTableImportDescriptor",
                dict(profileName=self.args.profile, tableName=table))
        return self.descriptors[table]

    def row_id(self, table, key):
        return self.state["rows"][table][key]

    def encode(self, table, data):
        fields = {f["name"]: f for f in self.descriptor(table)["fields"]}
        result = {}
        for alias, raw in data.items():
            field = fields[alias]
            kinds = field.get("acceptedKinds", [])
            if isinstance(raw, dict) and "ref" in raw:
                target, key = raw["ref"]
                if field.get("moduleReference"):
                    result[alias] = {"text": key}
                else:
                    raw = self.row_id(target, key)
                    result[alias] = {"link": {"id": str(raw)}}
            elif isinstance(raw, dict) and "currency" in raw:
                result[alias] = {"money": raw}
            elif isinstance(raw, bool):
                result[alias] = {"boolean": raw}
            elif "CELL_KIND_INTEGER" in kinds:
                result[alias] = {"integer": str(raw)}
            elif "CELL_KIND_DECIMAL" in kinds:
                result[alias] = {"decimal": str(raw)}
            elif "CELL_KIND_TEMPORAL" in kinds:
                result[alias] = {"temporal": str(raw)}
            elif "CELL_KIND_TEXT" in kinds:
                result[alias] = {"text": str(raw)}
            else:
                raise ValueError(f"Unsupported input kind for {table}.{alias}: {kinds}")
        return result

    def insert(self, table, key, data, priced=False):
        if key in self.state["rows"].get(table, {}):
            if table == "accounts" and key not in self.state["rows"].get("ledger_accounts", {}):
                self.remember_account(key, data["Account"])
            return self.row_id(table, key)
        row = dict(profileName=self.args.profile, tableName=table, data=self.encode(table, data))
        operation = table+"/"+key
        pending = self.state.get("pending", {}).get(operation)
        if pending:
            method, request = pending["method"], pending["request"]
        elif priced:
            preview = self.call(PRICING + "PreviewPricing", row)
            prices = preview.get("prices", [])
            if not prices or any(p.get("outcome") != "PRICING_OUTCOME_SUGGESTED" for p in prices):
                raise RuntimeError(f"Missing published price for {table}/{key}")
            method, request = PRICING + "PostPricedRecord", dict(row=row, choices=[dict(
                bindingId=p["bindingId"], kind="PRICING_CHOICE_KIND_SUGGESTION", fingerprint=p["fingerprint"])
                for p in prices])
        else:
            method, request = ROWS + "PostTableData", row
        self.state.setdefault("pending", {})[operation] = dict(method=method, request=request)
        self.save()
        result = self.call(method, request, operation)
        identifier = result["insertedId"]
        self.state["rows"].setdefault(table, {})[key] = identifier
        for reference in result.get("moduleRecords", []):
            self.state["rows"].setdefault(reference["tableName"], {})[key] = reference["recordId"]
        if table == "accounts":
            self.remember_account(key, data["Account"])
        self.state["pending"].pop(operation, None)
        self.save()
        return identifier

    def remember_account(self, key, path):
        generated = self.call(ROWS + "GetLastTableData", dict(profileName=self.args.profile, tableName="ledger_accounts"))
        if generated.get("row", {}).get("data", {}).get("full_path") != path:
            raise RuntimeError(f"Generated ledger account does not match {path!r}")
        self.state["rows"].setdefault("ledger_accounts", {})[key] = generated["lastId"]
        self.state.setdefault("pending", {}).pop("accounts/"+key, None)
        self.save()

    def update(self, table, key, data):
        revision = self.read(table, key)["row_revision"]
        target = dict(profileName=self.args.profile, tableName=table, id=self.row_id(table, key))
        impact = self.call(ROWS + "GetTableUpdateImpact", target).get("affectedProfiles", [])
        if any(profile != self.args.profile for profile in impact):
            raise RuntimeError("Refusing an update referenced by a profile outside this Moonforge installation")
        request = dict(**target, expectedRevision=revision, data=self.encode(table, data))
        if impact:
            return self.call(ROWS + "PutTableDataConfirmed", dict(update=request, expectedAffectedProfiles=impact))
        return self.call(ROWS + "PutTableData", request)

    def seed(self):
        if not self.state["steps"].get("create"):
            raise RuntimeError("Finish installing calculation scripts before seeding")
        self.operator()
        if "catalogue" not in self.state["rows"].get("price_lists", {}):
            last = self.call(ROWS + "GetLastTableData", dict(profileName=self.args.profile, tableName="price_lists"))
            self.state["rows"]["price_lists"] = {"catalogue": last["lastId"]}
            self.save()
        for row in self.data["tables"][0]["rows"]:
            if row["key"] in self.state["rows"].get("accounts", {}) and row["key"] not in self.state["rows"].get("ledger_accounts", {}):
                self.remember_account(row["key"], row["data"]["Account"])
        count = 0
        for batch in self.data["tables"]:
            table = batch["table"]
            if table == "journal":
                self.configure_period()
            if table == "stock_receipts" and not self.state["steps"].get("inventory"):
                self.inventory()
            if table == "quotes" and not self.state["steps"].get("published"):
                self.update("price_lists", "catalogue", {"publication": "published"})
                self.state["steps"]["published"] = True
                self.save()
            for row in batch["rows"]:
                if row["key"] in self.state["rows"].get(table, {}):
                    continue
                self.insert(table, row["key"], row["data"], priced=table in ["quotes_lines", "orders_lines", "invoices_lines"])
                count += 1
                if count >= self.args.limit:
                    print(f"Inserted {count} rows; continue with --step seed")
                    return
        self.state["steps"]["seed"] = True
        self.save()
        print(f"Seed complete: {sum(len(v) for k,v in self.state['rows'].items() if k in [t['table'] for t in self.data['tables']])} business rows")

    def column_id(self, table, alias):
        return next(f["columnId"] for f in self.descriptor(table)["fields"] if f["name"] == alias)

    def read(self, table, key):
        return self.call(ROWS + "GetTableData", dict(profileName=self.args.profile,
            tableName=table, id=self.row_id(table, key)))["data"]

    def totals(self):
        self.operator()
        processed = 0
        for table in ["quotes", "orders", "invoices", "purchases"]:
            batch = next(b for b in self.data["tables"] if b["table"] == table)
            for i, row in enumerate(batch["rows"], 1):
                key = row["key"]
                marker = table+"/"+key
                if marker in self.state.get("totals", []):
                    continue
                line = self.read(table+"_lines", key+"-1")
                paid = Decimal(self.read("payments", f"PAY-{i:03}")["Amount"]) if table == "invoices" else Decimal("0")
                values = {alias: money(line[alias]) for alias in ["Net", "VAT", "Total"]}
                values.update(Paid=money(paid), Due=money(Decimal(line["Total"])-paid))
                self.update(table, key, values)
                saved = self.read(table, key)
                if any(Decimal(saved[alias]) != Decimal(value["amount"]) for alias, value in values.items()):
                    raise RuntimeError("Document totals did not persist as calculated")
                self.state.setdefault("totals", []).append(marker)
                self.save()
                processed += 1
                if processed >= self.args.limit:
                    print(f"Reconciled {len(self.state['totals'])}/40 document totals; continue --step totals")
                    return
        self.state["steps"]["totals"] = True
        self.save()
        print("All document totals and invoice payment balances reconciled")

    def inventory(self):
        self.operator()
        self.insert("inventory_settings", "fifo", dict(name="Moonforge FIFO", currency="EUR",
            costing_policy="fifo", temporal_precision="date", cutover_date="2026-01-01",
            provisional_closure="block", closed_period_treatment="require_choice",
            sales_enabled=False, accounting_enabled=False))
        self.insert("inventory_bindings", "receipts", dict(name="Moonforge goods receipts",
            source_table_id=self.descriptor("stock_receipts")["tableId"], effect="receipt",
            posting_trigger="row_write", amount_semantics="unit_cost", ownership="profile_owned",
            base_unit="unit", input_unit="unit", unit_numerator="1", unit_denominator="1", enabled=True,
            **{role: self.column_id("stock_receipts", alias) for role, alias in [
                ("item_column_id", "Product"), ("quantity_column_id", "Quantity"),
                ("date_column_id", "Date"), ("amount_column_id", "Unit cost")]}))
        processed = 0
        for sku, _name, _unit, _cost, _price in PRODUCTS:
            if sku in self.state.get("pools", {}):
                continue
            record = dict(tableId=self.descriptor("products")["tableId"], rowId=self.row_id("products", sku))
            pool = self.call("komp_ac.inventory_valuation.InventoryValuation/CreatePool", dict(
                profileName=self.args.profile, requestKey=str(uuid.uuid5(uuid.NAMESPACE_URL, self.state["identity"]+self.args.profile+"/pool/"+sku)),
                item=record, unit="unit", ledgerName="Moonforge stock", existingQuantity="0",
                reason="Adopt synthetic demo stock", quantityType="STOCK_QUANTITY_TYPE_DECIMAL",
                columnTarget=dict(record=record, columnId=self.column_id("products", "Stock"))))
            self.state.setdefault("pools", {})[sku] = pool["id"]
            self.save()
            processed += 1
            if processed >= self.args.limit:
                print(f"Configured {len(self.state['pools'])}/10 inventory pools; continue --step inventory")
                return
        workspace = self.call("komp_ac.inventory_valuation.InventoryValuation/RefreshInventory", dict(profileName=self.args.profile))
        if workspace.get("warnings"):
            raise RuntimeError(json.dumps(workspace["warnings"]))
        self.state["steps"]["inventory"] = True
        self.save()
        print("FIFO inventory configured and refreshed for ten products")

    def stock(self):
        self.operator()
        processed = 0
        for row in next(b["rows"] for b in self.data["tables"] if b["table"] == "stock_receipts"):
            key = row["key"]
            if key in self.state.get("stock_contributions", []):
                continue
            saved = self.read("stock_receipts", key)
            if not saved.get("Stock contributed"):
                self.update("stock_receipts", key, {"Stock contributed": saved["Quantity"]})
            self.state.setdefault("stock_contributions", []).append(key)
            self.save()
            processed += 1
            if processed >= self.args.limit:
                print(f"Checked {len(self.state['stock_contributions'])}/10 receipt quantity contributions; continue --step stock")
                return
        self.state["steps"]["stock"] = True
        self.save()
        print("All receipt quantity contributions checked")

    def bank(self):
        self.operator()
        bank = "komp_ac.bank_reconciliation.BankReconciliation/"
        if not self.state.get("bank_binding"):
            def source(table, kind, amount, date, reference, counterparty, account=None, credit=None):
                result = dict(kind=kind, tableId=self.descriptor(table)["tableId"],
                    amountColumnId=self.column_id(table, amount), dateColumnId=self.column_id(table, date),
                    referenceColumnId=self.column_id(table, reference),
                    counterpartyColumnId=self.column_id(table, counterparty), flow=4 if credit else 2)
                if account:
                    result["accountColumnId"] = self.column_id(table, account)
                if credit:
                    result["creditColumnId"] = self.column_id(table, credit)
                return result
            binding = dict(name="Moonforge EUR bank reconciliation", bank=1,
                accountTableId=self.descriptor("bank_accounts")["tableId"],
                accountRowId=self.row_id("bank_accounts", "operating"),
                ibanColumnId=self.column_id("bank_accounts", "IBAN"),
                currencyColumnId=self.column_id("bank_accounts", "Currency"),
                accountLinkColumnId=self.column_id("bank_accounts", "Ledger account"),
                ledgerStartDate="2026-01-01", ledgerOpeningBalance=money("0"), sources=[
                    source("payments", 1, "Amount", "Date", "Reference", "Customer", "Bank account"),
                    source("invoices", 2, "Total", "Date", "Reference", "Party"),
                    source("journal", 3, "Debit", "Date", "Reference", "Customer", "Account", "Credit")])
            result = self.call(bank + "SaveConfiguration", dict(profileName=self.args.profile, binding=binding))
            self.state["bank_binding"] = result["bindingId"]
            self.save()
        if not self.state["steps"].get("bank_import"):
            contents = (self.output / "bank-statement.xml").read_bytes()
            preview = self.call(bank + "PreviewImport", dict(profileName=self.args.profile,
                bindingId=self.state["bank_binding"], filename="moonforge-demo-camt053.xml",
                contents=base64.b64encode(contents).decode(), format=1))
            if not preview.get("canCommit"):
                raise RuntimeError(json.dumps(preview.get("issues", [])))
            result = self.call(bank + "CommitImport", dict(profileName=self.args.profile, token=preview["token"]))
            self.state["steps"]["bank_import"] = True
            self.state["bank_statements"] = result.get("statementIds", [])
            self.save()
        print("Bank account, payment/invoice/ledger mappings, and ten statement entries installed")

    def posting(self):
        self.operator()
        template_id = self.insert("posting_templates", "receipt", dict(name="Moonforge customer receipt",
            target_table_id=self.descriptor("journal")["tableId"], active=False))
        self.insert("posting_template_inputs", "amount", dict(template_id={"ref": ["posting_templates", "receipt"]},
            ordinal=0, key="amount", label="Receipt amount in EUR", kind="money", required=True))
        for index, (key, label) in enumerate([("bank_account", "Bank account (221)"), ("receivable_account", "Receivable account (311)")], 1):
            self.insert("posting_template_inputs", key, dict(template_id={"ref": ["posting_templates", "receipt"]},
                ordinal=index, key=key, label=label, kind="account", required=True))
        for index, (account, side) in enumerate([("bank_account", "debit"), ("receivable_account", "credit")]):
            self.insert("posting_template_lines", side, dict(template_id={"ref": ["posting_templates", "receipt"]},
                ordinal=index, account_input=account, side=side, amount="(money-mul $amount 1)"))
        if not self.state["steps"].get("posting"):
            self.update("posting_templates", "receipt", {"active": True})
            self.state["steps"]["posting"] = True
            self.save()
        preview = self.call("komp_ac.posting_templates.PostingTemplates/PreviewPostingTemplate", dict(
            profileName=self.args.profile, templateId=template_id, document="TEST-001", date="2026-10-21",
            inputs={"amount": "100.00", "bank_account": "221", "receivable_account": "311"}))
        print(json.dumps({k: preview.get(k) for k in ["totalDebit", "totalCredit"]}))

    def accounting(self):
        accounting = "komp_ac.accounting.Accounting/"
        self.module_access()
        self.configure_period()
        self.operator()
        journals = self.call(accounting + "SearchJournals", dict(profileName=self.args.profile, pageSize=100))
        count = 0
        for journal in journals.get("journals", []):
            key = journal["journalId"]
            if key in self.state.get("closed_journals", []):
                continue
            self.call(accounting + "CloseJournal", dict(profileName=self.args.profile, journalId=key))
            self.state.setdefault("closed_journals", []).append(key)
            self.save()
            count += 1
            if count >= self.args.limit:
                print(f"Closed {len(self.state['closed_journals'])}/30 balanced journals; continue --step accounting")
                return
        balance = self.call(accounting + "GetTrialBalance", dict(periodId=self.state["period"]))
        private_json(self.output / "trial-balance.local.json", balance)
        self.state["steps"]["accounting"] = True
        self.save()
        print("Accounting year remains open; balanced demo journals are included in financial reports")

    def module_access(self):
        if self.state["steps"].get("module_access"):
            return
        previous_token = self.token
        self.token = self.admin_token
        scope = dict(profileName=self.args.profile)
        config = self.call(TD + "GetModuleConfiguration", dict(scope=scope))
        updates = [dict(requestingModule=request["requestingModule"], exportId=request["dataExport"]["id"], decision=1)
            for request in config.get("dataAccessRequests", [])
            if request["requestingModule"] == "financial_reports_basic" and not request.get("granted")]
        if updates:
            self.call(TD + "SetModuleConfiguration", dict(scope=scope,
                enabledModules=config["selectedModules"], dataAccessUpdates=updates))
        self.token = previous_token
        self.state["steps"]["module_access"] = True
        self.save()

    def configure_period(self):
        if not self.state.get("period"):
            previous_token = self.token
            self.token = self.admin_token
            period = self.call("komp_ac.accounting.Accounting/ConfigureAccountingPeriod", dict(profileName=self.args.profile,
                periodStart="2026-01-01", periodType="ACCOUNTING_PERIOD_TYPE_YEAR"))
            self.token = previous_token
            self.state["period"] = period["id"]
            self.save()

    def documents(self):
        self.operator()
        templates = self.call("komp_ac.document_data.DocumentDataService/ListEnabledDocumentTemplates",
            dict(profileName=self.args.profile)).get("templates", [])
        contract, fields = document_contract(build_tables(), self.output)
        count = 0
        for i in range(1, 11):
            key = f"INV-2026-{i:03}"
            invoice = self.read("invoices", key)
            line = self.read("invoices_lines", key+"-1")
            parties = {"company": self.read("company", "moonforge"), "customers": self.read("customers", f"C{i:03}")}
            data, item = {}, {}
            for path, (table, alias, source, source_alias) in fields.items():
                value = parties[source][source_alias] if source else (line if table == "invoices_lines" else invoice)[alias]
                if path.startswith("items[]."):
                    item[path.removeprefix("items[].")] = value
                elif "." in path:
                    prefix, field = path.split(".")
                    data.setdefault(prefix, {})[field] = value
                else:
                    data[path] = value
            data["items"] = [item]
            records = [dict(profileName=self.args.profile, tableName=t,
                tableDefId=self.descriptor(t)["tableId"], recordId=self.row_id(t, k))
                for t, k in [("invoices", key), ("invoices_lines", key+"-1")]]
            for template in templates:
                marker = key + "/" + template["templateName"]
                if marker in self.state.get("documents", {}):
                    continue
                saved = self.call("komp_ac.document_data.DocumentDataService/SaveDocument", dict(
                    profileName=self.args.profile, sourceRecords=records, templateName=template["templateName"],
                    expectedTemplateVersionId=template["id"], dataJson=json.dumps(data)))
                self.state.setdefault("documents", {})[marker] = saved["documentId"]
                self.save()
                count += 1
                if count >= self.args.limit:
                    print(f"Saved {len(self.state['documents'])}/20 document drafts; continue --step documents")
                    return
        self.state["steps"]["documents"] = True
        self.save()
        print("Ten invoices and ten delivery notes saved as document drafts")

    def verify(self):
        if not self.state["steps"].get("seed"):
            raise RuntimeError("Finish seeding first")
        checks = {}
        for batch in self.data["tables"]:
            table = batch["table"]
            count = int(self.call(ROWS + "GetTableDataCount", dict(profileName=self.args.profile, tableName=table)).get("count", 0))
            expected = len(batch["rows"])
            if count != expected:
                raise RuntimeError(f"{table}: expected {expected} rows, got {count}")
            checks[table] = count
        for table in ["quotes", "orders", "invoices", "purchases"]:
            batch = next(b for b in self.data["tables"] if b["table"] == table)
            for i, row in enumerate(batch["rows"], 1):
                header = self.read(table, row["key"])
                line = self.read(table+"_lines", row["key"]+"-1")
                for amount in ["Net", "VAT", "Total"]:
                    if Decimal(header[amount]) != Decimal(line[amount]):
                        raise RuntimeError(f"Incorrect {amount} in {table}/{row['key']}")
                paid = Decimal(self.read("payments", f"PAY-{i:03}")["Amount"]) if table == "invoices" else Decimal("0")
                if Decimal(header["Paid"]) != paid or Decimal(header["Due"]) != Decimal(header["Total"])-paid:
                    raise RuntimeError("Incorrect payment balance")
        prices = {}
        for label, customer, quantity, expected in [("standard", 2, "1", "65.00"),
                ("bulk", 2, "10", "59.00"), ("customer", 1, "1", "61.00")]:
            request = dict(profileName=self.args.profile, tableName="quotes_lines", data=self.encode("quotes_lines", {
                "Document": {"ref": ["quotes", f"Q-2026-{customer:03}"]},
                "Product": {"ref": ["products", "MF-001"]}, "Quantity": quantity}))
            result = self.call(PRICING + "PreviewPricing", request).get("prices", [])
            if len(result) != 1 or result[0].get("suggestedPrice") != money(expected):
                raise RuntimeError(f"Unexpected {label} pricing: {result}")
            prices[label] = result[0]["suggestedPrice"]
        sale = self.call("komp_ac.sales.Sales/GetSetup", dict(profileName=self.args.profile))
        if len(sale.get("bindings", [])) != 2:
            raise RuntimeError("Missing quote/order workflows")
        inventory = self.call("komp_ac.inventory_valuation.InventoryValuation/GetWorkspace", dict(profileName=self.args.profile))
        if not inventory.get("configured") or inventory.get("warnings") or len(inventory.get("pools", [])) != 10:
            raise RuntimeError("Inventory is not fully configured")
        for sku, _name, _unit, _cost, _price in PRODUCTS:
            if Decimal(self.read("products", sku)["Stock"]) != 20:
                raise RuntimeError("Incorrect goods receipt quantity")
        bank = self.call("komp_ac.bank_reconciliation.BankReconciliation/GetWorkspace", dict(profileName=self.args.profile))
        if len(bank.get("statements", [])) != 1:
            raise RuntimeError("Missing synthetic bank statement")
        statement = self.call("komp_ac.bank_reconciliation.BankReconciliation/GetStatement", dict(
            profileName=self.args.profile, statementId=self.state["bank_statements"][0]))
        if len(statement.get("entries", [])) != 10:
            raise RuntimeError("Incorrect bank entry count")
        documents = self.call("komp_ac.document_data.DocumentDataService/GetDocuments", dict(profileName=self.args.profile, limit=100))
        if len(documents.get("documents", [])) != 20:
            raise RuntimeError("Expected ten invoice and ten delivery-note drafts")
        if len(self.state.get("closed_journals", [])) != 30:
            raise RuntimeError("Finish the accounting step")
        report = dict(profile=self.args.profile, row_counts=checks, business_rows=sum(checks.values()),
            document_totals_checked=40, pricing=prices, inventory_products=10,
            bank_entries=10, document_drafts=20, balanced_closed_journals=30)
        private_json(self.output / "verification.local.json", report)
        print(json.dumps(report, indent=2))


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--step", choices=["plan", "create", "scripts", "operator", "seed", "totals", "stock", "inventory", "bank", "posting", "accounting", "documents", "verify"], default="plan")
    parser.add_argument("--directory", type=Path, default=OUTPUT)
    parser.add_argument("--profile", default=PROFILE)
    parser.add_argument("--server", default="[::1]:50051")
    parser.add_argument("--admin-user", default="superadmin")
    parser.add_argument("--limit", type=int, default=10)
    parser.add_argument("--import-timeout", type=int, default=8, help="API import deadline in seconds (1–60)")
    arguments = parser.parse_args()
    if arguments.limit < 1:
        parser.error("--limit must be positive")
    if not 1 <= arguments.import_timeout <= 60:
        parser.error("--import-timeout must be between 1 and 60 seconds")
    runner = None
    try:
        runner = Bootstrap(arguments)
        getattr(runner, arguments.step)()
    except (RuntimeError, ValueError, KeyError, subprocess.TimeoutExpired) as error:
        raise SystemExit(str(error))
    finally:
        if runner is not None:
            runner.flush()

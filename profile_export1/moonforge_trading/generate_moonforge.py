#!/usr/bin/env python3
"""Generate Moonforge's portable blueprint and deterministic synthetic data."""

from __future__ import annotations

import argparse
import hashlib
import json
from decimal import Decimal, ROUND_HALF_UP
from pathlib import Path
from xml.sax.saxutils import escape


ROOT = Path(__file__).resolve().parents[2]
OUTPUT = ROOT / "profile_export1" / "moonforge_trading"
PROFILE = "moonforge_trading"
MODULES = ["sales", "bank_reconciliation", "companies", "companies_sk_cz", "pricing",
           "inventory_valuation", "accounting", "exchange_rates", "documents_typst",
           "financial_reports_basic", "posting_templates"]


def money(value):
    value = Decimal(value)
    if value != value.quantize(Decimal("0.01")):
        raise ValueError("Money padding must not round")
    return {"amount": format(value, ".2f"), "currency": "EUR"}


def table(name, specs, display, root=None):
    result = dict(name=name, global_=False, create=True, root_table=root,
                  columns_json=[], indexes_json=[], row_display_columns=[display],
                  default_currency="EUR", columns=[], links=[], projections=[],
                  validations=[], scripts=[])
    result["global"] = result.pop("global_")
    for ordinal, spec in enumerate(specs, 1):
        alias, kind, *flags = spec
        required = "required" in flags
        ledger = "ledger" in flags
        currency = "EUR" if kind == "money" else None
        rounding = "half_up" if kind == "money" else "none"
        physical = str(ordinal)
        result["columns_json"].append(dict(name=alias, field_type=kind,
            required=required, rounding=1 if kind == "money" else 0,
            currency=currency or "", quantity_ledger=ledger, boolean_ledger=0,
            linked_value=None))
        result["columns"].append(dict(ordinal=ordinal, physical_name=physical,
            display_name=alias, field_type=kind, rounding=rounding, currency=currency,
            generated_from_physical_column=None, generated_role=None,
            hidden_from_forms=False, invoice_template_managed=False,
            quantity_ledger=ledger, boolean_ledger=0, option_aliases=[]))
        result["validations"].append(dict(data_key=physical, locked=False,
            config=dict(data_key=physical, required=required, locked=False,
                        external_validation_enabled=False, allowed_values=None,
                        limits=None, mask=None, pattern=None)))
        if kind.startswith("link("):
            result["links"].append(dict(physical_column=physical,
                target_global=False, target_table=kind[5:-1]))
    return result


def physical(t, alias):
    return next(c["physical_name"] for c in t["columns"] if c["display_name"] == alias)


def script(t, alias, expression, description):
    t["scripts"].append(dict(target_column=physical(t, alias),
        target_column_type=next(c["field_type"] for c in t["columns"] if c["display_name"] == alias),
        script=expression, description=description))


def get(t, alias):
    return f'(steel_get_column "{t["name"]}" "{physical(t, alias)}")'


PARTY = [("Name", "text", "required"), ("Street", "text"), ("City", "text"),
         ("Postal code", "text"), ("Country", "text"), ("Company ID", "text"),
         ("Tax ID", "text"), ("VAT ID", "text"), ("Email", "text"),
         ("IBAN", "text"), ("BIC", "text"), ("Registry", "text")]
PRODUCTS = [
    ("MF-001", "Lunar torque wrench", "pcs", "40", "65"),
    ("MF-002", "Orbit drill set", "set", "24", "39"),
    ("MF-003", "Nova safety goggles", "pcs", "6", "12"),
    ("MF-004", "Comet work gloves", "pair", "4", "8"),
    ("MF-005", "Eclipse socket kit", "set", "50", "85"),
    ("MF-006", "Meteor measuring tape", "pcs", "7", "14"),
    ("MF-007", "Aurora LED work light", "pcs", "18", "32"),
    ("MF-008", "Nebula toolbox", "pcs", "30", "55"),
    ("MF-009", "Titan clamp pack", "pack", "10", "19"),
    ("MF-010", "Starlight fastener kit", "box", "8", "16"),
]
CUSTOMERS = ["Aurora Workshop", "Orbit Maintenance", "Comet Fabrication", "Nova Studios",
             "Eclipse Engineering", "Lunar Repairs", "Meteor Logistics", "Nebula Design",
             "Titan Assembly", "Starlight Services"]


def build_tables():
    tables = [table("company", PARTY, "Name"), table("customers", PARTY, "Name"),
              table("suppliers", PARTY, "Name"),
              table("products", [("SKU", "text", "required"), ("Name", "text", "required"),
                    ("Unit", "text"), ("Purchase price", "money"), ("List price", "money"),
                    ("VAT percent", "numeric"), ("Stock", "numeric", "ledger")], "SKU"),
              table("warehouses", [("Code", "text", "required"), ("Name", "text")], "Code"),
              table("bank_accounts", [("Name", "text", "required"), ("IBAN", "text"),
                    ("Currency", "text"), ("BIC", "text"),
                    ("Ledger account", "link(ledger_accounts)")], "Name")]
    for name, party in [("quotes", "customers"), ("orders", "customers"),
                         ("invoices", "customers"), ("purchases", "suppliers")]:
        header_specs = [("Number", "text", "required"), ("Date", "date", "required"),
            ("Supply date", "date"), ("Due date", "date"), ("State", "text", "required"),
            ("Party", f"link({party})", "required"), ("Seller", "link(company)", "required"),
            ("Net", "money"), ("VAT", "money"), ("Total", "money"),
            ("Reference", "text"), ("Notes", "text"), ("Paid", "money"), ("Due", "money")]
        if name == "orders":
            header_specs.append(("Source quote", "link(quotes)"))
        if name == "invoices":
            header_specs.append(("Source order", "link(orders)"))
        header = table(name, header_specs, "Number")
        lines = table(name + "_lines", [("Document", f"link({name})", "required"),
            ("Product", "link(products)", "required"), ("Description", "text"),
            ("Quantity", "numeric", "required"), ("Unit", "text"),
            ("Unit price", "money", "required"), ("VAT percent", "numeric"),
            ("Net", "money"), ("VAT", "money"), ("Total", "money")], "Description", root=name)
        script(lines, "Net", f'(money-mul {get(lines, "Unit price")} {get(lines, "Quantity")})', "Quantity × price")
        script(lines, "VAT", f'(money-div (money-mul {get(lines, "Net")} {get(lines, "VAT percent")}) 100)', "Line VAT")
        script(lines, "Total", f'(money-add {get(lines, "Net")} {get(lines, "VAT")})', "Line gross amount")
        for alias in ["Net", "VAT", "Total"]:
            expression = f'(money-add (steel_related_aggregate "sum" "{lines["name"]}" "{physical(lines, alias)}" "{name}") (money-new "EUR" 0))'
            script(header, alias, expression, "Sum of document lines")
        script(header, "Due", f'(money-sub {get(header, "Total")} {get(header, "Paid")})', "Outstanding amount")
        tables.extend([header, lines])
    tables.extend([
        table("price_entries", [("List", "link(price_lists)", "required"),
            ("Product", "link(products)", "required"), ("Customer", "link(customers)"),
            ("Minimum quantity", "numeric", "required"), ("Unit price", "money", "required"),
            ("Valid from", "date"), ("Valid until", "date")], "Product"),
        table("customer_price_lists", [("Customer", "link(customers)", "required"),
            ("List", "link(price_lists)", "required"), ("Valid from", "date"),
            ("Valid until", "date")], "Customer"),
        table("payments", [("Reference", "text", "required"), ("Date", "date", "required"),
            ("Invoice", "link(invoices)", "required"), ("Customer", "link(customers)", "required"),
            ("Bank account", "link(bank_accounts)", "required"), ("Amount", "money", "required")], "Reference"),
        table("stock_receipts", [("Reference", "text", "required"), ("Date", "date", "required"),
            ("Product", "link(products)", "required"), ("Warehouse", "link(warehouses)"),
            ("Quantity", "numeric", "required"), ("Unit cost", "money", "required"),
            ("Stock contributed", "numeric")], "Reference"),
        table("accounts", [("Account", "account", "required"), ("Currency", "account_currency", "required"),
            ("Name", "text", "required"), ("Side", "account_balance_side"),
            ("Class", "account_statement_class")], "Account"),
        table("journal", [("Journal", "text", "required"), ("Date", "date", "required"),
            ("Account", "link(ledger_accounts)", "required"), ("Debit", "money"), ("Credit", "money"),
            ("Description", "text"), ("Customer", "link(customers)"), ("Reference", "text")], "Journal"),
    ])
    journal = next(t for t in tables if t["name"] == "journal")
    journal["accounting"] = {k: physical(journal, v) for k, v in
        [("name", "Journal"), ("tax_point_date", "Date"), ("account", "Account"),
         ("debit", "Debit"), ("credit", "Credit")]}
    invoice = next(t for t in tables if t["name"] == "invoices")
    payments = next(t for t in tables if t["name"] == "payments")
    script(invoice, "Paid", f'(money-add (steel_related_aggregate "sum" "payments" "{physical(payments, "Amount")}" "invoices") (money-new "EUR" 0))', "Sum of customer payments")
    receipts = next(t for t in tables if t["name"] == "stock_receipts")
    products = next(t for t in tables if t["name"] == "products")
    script(receipts, "Stock contributed", f'(quantity-add "{physical(receipts, "Product")}" "{physical(products, "Stock")}" {get(receipts, "Quantity")})', "Goods receipt quantity contribution")
    for t in tables:
        if t["name"] in ["invoices", "invoices_lines"]:
            unbound = {"State", "Source order"} if t["name"] == "invoices" else {"Document", "Product"}
            for column in t["columns"]:
                column["invoice_template_managed"] = column["display_name"] not in unbound
        t["links"].sort(key=lambda item: (item["physical_column"], item["target_global"], item["target_table"]))
        t["validations"].sort(key=lambda item: item["data_key"])
        t["scripts"].sort(key=lambda item: item["target_column"])
    return tables


def pricing():
    def ref(name):
        return {"name": name, "global": False}
    def col(name, alias):
        return {"table": ref(name), "alias": alias}
    source = dict(key=1, name="Moonforge EUR catalogue", entries=ref("price_entries"),
        assignments=ref("customer_price_lists"), columns={})
    for role, alias in [("list", "List"), ("item", "Product"), ("customer", "Customer"),
                        ("quantity", "Minimum quantity"), ("price", "Unit price"),
                        ("valid_from", "Valid from"), ("valid_until", "Valid until")]:
        source["columns"][role + "_column_id"] = col("price_entries", alias)
    for role, alias in [("customer", "Customer"), ("list", "List"),
                        ("from", "Valid from"), ("until", "Valid until")]:
        source["columns"]["assignment_" + role + "_column_id"] = col("customer_price_lists", alias)
    bindings = []
    for header in ["quotes", "orders", "invoices"]:
        lines = header + "_lines"
        columns = {role + "_column_id": col(lines, alias) for role, alias in
                   [("item", "Product"), ("quantity", "Quantity"), ("price", "Unit price")]}
        columns.update(customer_link_column_id=col(lines, "Document"),
            customer_column_id=col(header, "Party"), date_link_column_id=col(lines, "Document"),
            date_column_id=col(header, "Date"))
        bindings.append(dict(name="Moonforge " + header, source=1, policy=1,
            default_list=1, sales=ref(lines), columns=columns, enabled=True))
    return dict(version=1, sources=[source], policies=[dict(key=1, name="Moonforge fair pricing",
        policy=dict(selection="customer_then_quantity", missing="require_match", manual="allowed",
                    require_manual_reason=True, rounding="half_up"))],
        lists=[dict(key=1, name="Moonforge EUR 2026", source=1,
                    valid_from="2026-01-01", valid_until="2026-12-31")], bindings=bindings)


def document_contract(tables, output):
    by_name = {t["name"]: t for t in tables}
    fields = {}
    for key, alias in [("number", "Number"), ("issued", "Date"), ("supplied", "Supply date"),
                       ("due_date", "Due date"), ("reference", "Reference"), ("notes", "Notes"),
                       ("net", "Net"), ("vat", "VAT"), ("total", "Total"),
                       ("paid", "Paid"), ("due", "Due")]:
        fields[key] = ("invoices", alias, None, None)
    for prefix, link, source in [("seller", "Seller", "company"), ("buyer", "Party", "customers")]:
        for alias, _kind, *_flags in PARTY:
            fields[prefix + "." + alias.lower().replace(" ", "_")] = ("invoices", link, source, alias)
    for key, alias in [("description", "Description"), ("quantity", "Quantity"),
                       ("unit", "Unit"), ("unit_price", "Unit price"),
                       ("vat_percent", "VAT percent"), ("net", "Net"),
                       ("vat", "VAT"), ("total", "Total")]:
        fields["items[]." + key] = ("invoices_lines", alias, None, None)
    contract = dict(templates=[], enabled_templates=[], invoice_bindings=[])
    for filename, name in [("invoice.typ", "Moonforge Commercial Invoice"),
                           ("delivery_note.typ", "Moonforge Delivery Note")]:
        source = (output / filename).read_text()
        digest = hashlib.sha256(source.encode()).hexdigest()
        contract["templates"].append(dict(name=name, input_table_name="invoices", source_code=source,
            source_sha256=digest, renderer_version="typst 0.14.2"))
        contract["enabled_templates"].append(dict(template_name=name, template_source_sha256=digest,
            root_table="invoices", input_table_name="invoices"))
        for ordinal, (path, (table_name, alias, source_table, source_alias)) in enumerate(fields.items()):
            contract["invoice_bindings"].append(dict(template_name=name,
                template_source_sha256=digest, field_path=path, ordinal=ordinal, table=table_name,
                column=physical(by_name[table_name], alias), source_table=source_table,
                source_column=physical(by_name[source_table], source_alias) if source_table else None,
                source_global=False, module_role=None))
    return contract, fields


def party(name, index):
    return {"Name": name, "Street": f"Demo workshop {index}", "City": "Bratislava",
        "Postal code": "811 01", "Country": "SK", "Company ID": f"9900{index:04}",
        "Tax ID": f"299900{index:04}", "VAT ID": f"SK299900{index:04}",
        "Email": f"office{index}@moonforge.example", "IBAN": "SK3112000000198742637541",
        "BIC": "SUBASKBX", "Registry": "Fictional company — experimental ERP dataset"}


def link(table_name, key):
    return {"ref": [table_name, key]}


def dataset():
    data = []
    def add(name, rows):
        data.append(dict(table=name, rows=[dict(key=k, data=v) for k, v in rows]))
    add("company", [("moonforge", party("Moonforge Trading s.r.o.", 1))])
    add("customers", [(f"C{i:03}", party(name + " s.r.o.", 100+i)) for i, name in enumerate(CUSTOMERS, 1)])
    add("suppliers", [(f"S{i:03}", party(name + " s.r.o.", 200+i)) for i, name in
        enumerate(["Iron Moon Supply", "Copper Comet Wholesale", "Orbit Safety"], 1)])
    add("products", [(sku, {"SKU": sku, "Name": name, "Unit": unit,
        "Purchase price": money(cost), "List price": money(price), "VAT percent": "23"})
        for sku, name, unit, cost, price in PRODUCTS])
    add("warehouses", [("MAIN", {"Code": "MAIN", "Name": "Moonforge central warehouse"}),
                        ("SERVICE", {"Code": "SERVICE", "Name": "Service workshop"})])
    add("bank_accounts", [("operating", {"Name": "Moonforge EUR operating", "IBAN": "SK3112000000198742637541",
        "Currency": "EUR", "BIC": "SUBASKBX", "Ledger account": link("ledger_accounts", "221")})])
    add("price_entries", [(sku, {"List": link("price_lists", "catalogue"), "Product": link("products", sku),
        "Minimum quantity": "1", "Unit price": money(price), "Valid from": "2026-01-01",
        "Valid until": "2026-12-31"}) for sku, _name, _unit, _cost, price in PRODUCTS] + [
        ("bulk-wrench", {"List": link("price_lists", "catalogue"), "Product": link("products", "MF-001"),
            "Minimum quantity": "10", "Unit price": money("59"), "Valid from": "2026-01-01"}),
        ("aurora-wrench", {"List": link("price_lists", "catalogue"), "Product": link("products", "MF-001"),
            "Customer": link("customers", "C001"), "Minimum quantity": "1", "Unit price": money("61"),
            "Valid from": "2026-01-01"})])
    add("customer_price_lists", [(f"C{i:03}", {"Customer": link("customers", f"C{i:03}"),
        "List": link("price_lists", "catalogue"), "Valid from": "2026-01-01"}) for i in range(1,11)])
    for header, prefix in [("quotes", "Q"), ("orders", "SO"), ("invoices", "INV"), ("purchases", "PI")]:
        headers, lines = [], []
        for i, (sku, name, unit, cost, price) in enumerate(PRODUCTS, 1):
            key = f"{prefix}-2026-{i:03}"
            purchase = header == "purchases"
            qty = Decimal(20 if purchase else i+1)
            unit_price = Decimal(cost if purchase else "61" if i == 1 else price)
            net = qty * unit_price
            vat = (net * Decimal("0.23")).quantize(Decimal("0.01"), rounding=ROUND_HALF_UP)
            headers.append((key, {"Number": key, "Date": f"2026-10-{i:02}",
                "Supply date": f"2026-10-{i:02}", "Due date": f"2026-10-{i+14:02}",
                "State": "draft", "Party": link("suppliers", f"S{(i-1)%3+1:03}") if purchase else link("customers", f"C{i:03}"),
                "Seller": link("company", "moonforge"), "Net": money("0"), "VAT": money("0"),
                "Total": money("0"), "Paid": money("0"), "Due": money("0"), "Reference": f"2026{i:06}",
                "Notes": "Synthetic demonstration. Bank transfer, 14 days. Thank you for building with Moonforge."}))
            if header == "orders":
                headers[-1][1]["Source quote"] = link("quotes", f"Q-2026-{i:03}")
            if header == "invoices":
                headers[-1][1]["Source order"] = link("orders", f"SO-2026-{i:03}")
            lines.append((key+"-1", {"Document": link(header, key), "Product": link("products", sku),
                "Description": name, "Quantity": str(qty), "Unit": unit, "Unit price": money(unit_price),
                "VAT percent": "23", "Net": money(net), "VAT": money(vat), "Total": money(net+vat)}))
        add(header, headers)
        add(header+"_lines", lines)
    add("payments", [(f"PAY-{i:03}", {"Reference": f"2026{i:06}", "Date": f"2026-10-{i+10:02}",
        "Invoice": link("invoices", f"INV-2026-{i:03}"), "Customer": link("customers", f"C{i:03}"),
        "Bank account": link("bank_accounts", "operating"),
        "Amount": money((Decimal("61" if i == 1 else price) * (i+1) * Decimal("1.23") / 2).quantize(Decimal("0.01"), rounding=ROUND_HALF_UP))})
        for i, (_sku, _name, _unit, _cost, price) in enumerate(PRODUCTS, 1)])
    add("stock_receipts", [(f"GRN-{i:03}", {"Reference": f"GRN-{i:03}", "Date": "2026-10-01",
        "Product": link("products", sku), "Warehouse": link("warehouses", "MAIN"),
        "Quantity": "20", "Unit cost": money(cost), "Stock contributed": "20"}) for i, (sku, _name, _unit, cost, _price) in enumerate(PRODUCTS, 1)])
    accounts = [("132", "Inventory", "debit", "A"), ("211", "Cash", "debit", "A"),
        ("221", "Bank", "debit", "A"), ("311", "Receivables", "debit", "A"),
        ("321", "Payables", "credit", "P"), ("343", "VAT", "either", None),
        ("411", "Capital", "credit", "P"), ("504", "Cost of goods", "debit", "N"),
        ("518", "Services", "debit", "N"), ("604", "Sales", "credit", "V")]
    add("accounts", [(code, {"Account": code, "Currency": "EUR", "Name": name, "Side": side,
        **({"Class": cls} if cls else {})}) for code, name, side, cls in accounts])
    data.insert(0, data.pop())
    journal_rows = []
    for name, prefix in [("invoices", "S"), ("purchases", "P")]:
        lines = next(t["rows"] for t in data if t["table"] == name+"_lines")
        for i, line in enumerate(lines, 1):
            amounts = line["data"]
            postings = [("311", "D", "Total"), ("604", "C", "Net"), ("343", "C", "VAT")] if name == "invoices" else [
                ("132", "D", "Net"), ("343", "D", "VAT"), ("321", "C", "Total")]
            for code, side, amount in postings:
                row = {"Journal": f"{prefix}{i:03}", "Date": f"2026-10-{i:02}",
                    "Account": link("ledger_accounts", code),
                    "Debit": money(amounts[amount]["amount"] if side == "D" else "0"),
                    "Credit": money(amounts[amount]["amount"] if side == "C" else "0"),
                    "Description": "Customer invoice" if name == "invoices" else "Supplier invoice",
                    "Reference": f"2026{i:06}"}
                if name == "invoices":
                    row["Customer"] = link("customers", f"C{i:03}")
                journal_rows.append((f"{prefix}{i:03}-{code}", row))
    add("journal", [(f"J{i:03}-{side}", {"Journal": f"J{i:03}", "Date": f"2026-10-{i+10:02}",
        "Account": link("ledger_accounts", code), "Debit": money(amount if side == "D" else "0"),
        "Credit": money(amount if side == "C" else "0"), "Description": "Customer bank receipt",
        "Customer": link("customers", f"C{i:03}"), "Reference": f"2026{i:06}"})
        for i, payment in enumerate(next(t["rows"] for t in data if t["table"] == "payments"), 1)
        for amount in [payment["data"]["Amount"]["amount"]] for side, code in [("D", "221"), ("C", "311")]])
    data[-1]["rows"] = [dict(key=key, data=row) for key, row in journal_rows] + data[-1]["rows"]
    return dict(format="moonforge-demo-data", version=1, profile=PROFILE, tables=data)


def generate(output=OUTPUT):
    tables = build_tables()
    documents, fields = document_contract(tables, output)
    blueprint = dict(format="komp-ac-profile-blueprint", version=4, source_profile=PROFILE,
        profile=dict(description="Moonforge Trading: fictional tools distributor and ERP feature laboratory.",
            is_active=True, accounting_currency="EUR", enabled_rate_sources=["ecb"],
            foreign_currency_sources=[], foreign_currency_defaults=[], pricing=pricing(),
            sales_bindings=[dict(table=n, state_column="State", customer_column="Party", total_column="Total",
                kind=kind, lines=[dict(table=n+"_lines", parent_column="Document")])
                for n, kind in [("quotes", "Quote"), ("orders", "Order")]], documents_typst=documents),
        tables=tables, reports=[], modules=MODULES, module_tables=[])
    payload = dataset()
    for filename, content in [("moonforge_trading.komp-ac-profile.json", blueprint), ("demo-data.json", payload)]:
        (output / filename).write_text(json.dumps(content, ensure_ascii=False, indent=2)+"\n")
    invoice = next(t["rows"][0]["data"] for t in payload["tables"] if t["table"] == "invoices")
    line = next(t["rows"][0]["data"] for t in payload["tables"] if t["table"] == "invoices_lines")
    sample = {}
    parties = {"company": party("Moonforge Trading s.r.o.", 1), "customers": party(CUSTOMERS[0]+" s.r.o.", 101)}
    for path, (name, alias, source, source_alias) in fields.items():
        if path.startswith("items[]."):
            continue
        if source:
            prefix, key = path.split(".")
            sample.setdefault(prefix, {})[key] = parties[source][source_alias]
        else:
            sample[path] = line[alias] if alias in ["Net", "VAT", "Total"] else invoice[alias]
    sample["paid"] = next(t["rows"][0]["data"]["Amount"] for t in payload["tables"] if t["table"] == "payments")
    sample["due"] = money(Decimal(sample["total"]["amount"]) - Decimal(sample["paid"]["amount"]))
    sample["items"] = [{path.removeprefix("items[]."): line[alias]
        for path, (name, alias, _source, _source_alias) in fields.items() if name == "invoices_lines"}]
    (output / "invoice-preview.json").write_text(json.dumps(sample, ensure_ascii=False, indent=2)+"\n")
    payments = next(t["rows"] for t in payload["tables"] if t["table"] == "payments")
    closing = money(sum(Decimal(r["data"]["Amount"]["amount"]) for r in payments))["amount"]
    entries = []
    for i, row in enumerate(payments, 1):
        payment = row["data"]
        entries.append(f'<Ntry><Amt Ccy="EUR">{payment["Amount"]["amount"]}</Amt><CdtDbtInd>CRDT</CdtDbtInd><Sts>BOOK</Sts>'
            f'<BookgDt><Dt>{payment["Date"]}</Dt></BookgDt><ValDt><Dt>{payment["Date"]}</Dt></ValDt>'
            f'<AcctSvcrRef>MF-BANK-{i:03}</AcctSvcrRef><NtryDtls><TxDtls><Refs><EndToEndId>{payment["Reference"]}</EndToEndId></Refs>'
            f'<RltdPties><Dbtr><Nm>{escape(CUSTOMERS[i-1])} s.r.o.</Nm></Dbtr></RltdPties>'
            f'<RmtInf><Ustrd>INV-2026-{i:03}</Ustrd></RmtInf></TxDtls></NtryDtls></Ntry>')
    xml = '<?xml version="1.0" encoding="UTF-8"?>\n<Document xmlns="urn:iso:std:iso:20022:tech:xsd:camt.053.001.02"><BkToCstmrStmt><Stmt>'
    xml += '<Id>MOONFORGE-DEMO-2026-10</Id><FrToDt><FrDtTm>2026-10-01T00:00:00</FrDtTm><ToDtTm>2026-10-31T23:59:59</ToDtTm></FrToDt>'
    xml += '<Acct><Id><IBAN>SK3112000000198742637541</IBAN></Id><Ccy>EUR</Ccy></Acct>'
    for kind, amount in [("OPBD", "0.00"), ("CLBD", closing)]:
        day = "2026-10-01" if kind == "OPBD" else "2026-10-31"
        xml += f'<Bal><Tp><CdOrPrtry><Cd>{kind}</Cd></CdOrPrtry></Tp><Amt Ccy="EUR">{amount}</Amt><CdtDbtInd>CRDT</CdtDbtInd><Dt><Dt>{day}</Dt></Dt></Bal>'
    xml += "\n".join(entries) + '</Stmt></BkToCstmrStmt></Document>\n'
    (output / "bank-statement.xml").write_text(xml)
    return blueprint, payload


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--output", type=Path, default=OUTPUT)
    args = parser.parse_args()
    blueprint, data = generate(args.output)
    print(f"Generated {len(blueprint['tables'])} tables, {len(MODULES)} modules, "
          f"{sum(len(t['rows']) for t in data['tables'])} synthetic rows and 2 Typst templates in {args.output}")

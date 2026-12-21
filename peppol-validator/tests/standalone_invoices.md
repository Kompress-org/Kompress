# Verifying the Slovak invoice tables

The test starts with rows for eight synthetic domestic type 380 invoices. Their declared totals are independent of the desktop calculator. The test uses the real preset and mapping, synthetic column IDs, the server XML writer and outgoing content review. It does not write to a database or send an invoice.

## Run in a complete Kompress checkout

Use the normal server development environment with working SQLx metadata. Run from the repository root with the desktop and server revisions pinned by this change. Use a fresh directory so a failed run cannot leave old XML in the sample set. Node needs TypeScript stripping. The last step runs Python with its own matching packages. On NixOS expose the system C++ runtime to the binary wheels.

```sh
set -e
export KOMPRESS_INVOICE_CASES="$(mktemp -d)"
export KOMPRESS_PEPPOL_RULES="$KOMPRESS_INVOICE_CASES/rules"
node --experimental-strip-types --test client-gui2/src/modules/einvoicing/erp/standard/standalone.test.ts
cargo test -p server --lib sk_invoice_ -- --include-ignored
sh peppol-validator/fetch-rules.sh "$KOMPRESS_PEPPOL_RULES"
if [ -n "${NIX_LD_LIBRARY_PATH:-}" ]; then
  export LD_LIBRARY_PATH="$NIX_LD_LIBRARY_PATH${LD_LIBRARY_PATH:+:$LD_LIBRARY_PATH}"
fi
uv run --no-project --python 3.13 --with lxml==6.2.1 python peppol-validator/tests/test_standalone_reports.py
uv run --no-project --python 3.13 --with lxml==6.2.1 --with saxonche==13.1.1 python peppol-validator/tests/standalone_invoices.py "$KOMPRESS_INVOICE_CASES" "$KOMPRESS_PEPPOL_RULES"
```

With the assets already available, set `KOMPRESS_PEPPOL_RULES` to that directory and skip the download. The [manifest](../peppol-rules.json) pins six URLs and SHA-256 digests. The validator verifies them before processing any invoices.

## Related regression tests

The server command above includes the non-ignored outgoing VAT, payment, document kind and accounting currency tests as well as the XML writer and the fixture test. The additional desktop and server tests below use the same checkout. They require the usual desktop dependencies.

```sh
cargo test -p server --lib reconciles_fractional_prices_and_signed_quantities_without_rounding_unit_prices
cargo test -p server --lib checks_signed_vat_midpoints_and_rejects_lost_precision
cargo test --manifest-path client-gui2/src-tauri/Cargo.toml --lib invoice_reservation_excludes_competing_imports_until_drop
node --experimental-strip-types --test client-gui2/src/modules/einvoicing/erp/labels.test.ts
node --experimental-strip-types --test --test-name-pattern='draft access follows|mapped currency and translations|invoice review rejects noncanonical|empty optional links|Slovak party addresses|binds every XML source' client-gui2/src/modules/einvoicing/erp/erp.test.ts
```

## Expected results

* The XML writer omits absent prepaid and rounding amounts, retains an explicit zero and preserves elements that only have attributes.
* Server review accepts eight cases. These cover standard VAT, price and line adjustments together, reverse charge, exemption, outside the scope of VAT, zero rating, prepayment with rounding, and a USD invoice with a second EUR tax total.
* Server review must reject twelve cases for their expected rule or monetary field. They cover missing terms or due date, account or mandate, incorrect payable amount, missing exemption reason or buyer identifier, inconsistent line adjustment, missing or mismatched adjustment reason, mismatched VATEX code, missing Slovak reverse charge wording and malformed VAT ID.
* Each accepted XML must pass the UBL 2.1 Invoice XSD and both EN 16931 and Peppol Schematrons for releases 3.0.22 and 3.1.0. Review warnings separately. The table bindings use 3.0.22.

For a separate deployment test, install the standalone setup on a disposable profile. Enter the same sample values, including the line link on each adjustment. Compare the saved totals, the Text or Typst rendering and the reviewed XML. Changing a declared total by 0.01 EUR should block issue. Verify the provider separately with authorized sandbox participants. The synthetic identities in these tests are for local validation only.

## Sources by implementation decision

| Decision | Source |
| --- | --- |
| Slovak terms, cardinalities and legal conditions | [Financial Administration workbook v1.13](https://www.financnasprava.sk/_img/pfsedit/Dokumenty_PFS/Podnikatelia/Dan_z_pridanej_hodnoty/efaktura/2026/2026.10.29_Peppol_Bis3_v1_13.xlsx), [archived copy](https://web.archive.org/web/20261202040706id_/https://www.financnasprava.sk/_img/pfsedit/Dokumenty_PFS/Podnikatelia/Dan_z_pridanej_hodnoty/efaktura/2026/2026.10.29_Peppol_Bis3_v1_13.xlsx), visible sheet columns M, P and R |
| Reverse charge wording | [Slovak VAT Act, §74(1)(k), version effective 1 January 2027](https://static.slov-lex.sk/static/SK/ZZ/2004/222/20270101.print.html) |
| XML order, names, multiplicity and code lists | [OpenPeppol invoice tree](https://docs.peppol.eu/poacc/billing/3.0/syntax/ubl-invoice/tree/), [pinned 3.0.22 source](https://github.com/OpenPEPPOL/peppol-bis-invoice-3/tree/38d693d71d28d813781323a6ca97324edcc4d239/structure), [OASIS UBL 2.1 schema archive](https://docs.oasis-open.org/ubl/os-UBL-2.1/UBL-2.1.zip) |
| Empty elements, price discounts, line pricing and percentage adjustments | [R008](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-peppol/PEPPOL-EN16931-R008/), [R046](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-peppol/PEPPOL-EN16931-R046/), [R120](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-peppol/PEPPOL-EN16931-R120/), [R040](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-peppol/PEPPOL-EN16931-R040/) |
| Adjustment reasons and code lists | [BR-42](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-42/), [BR-44](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-44/), [BR-CL-19](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-CL-19/), [BR-CL-20](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-CL-20/) |
| VAT identities and reasons | [BR-AE-02](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-AE-02/), [BR-AE-10](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-AE-10/), [BR-E-10](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-E-10/), [BR-O-02](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-O-02/), [BR-O-11](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-O-11/) |
| Payable amount, due date, account and mandate | [BR-CO-16](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-CO-16/), [BR-CO-25](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-CO-25/), [BR-61](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-61/), [R061](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-peppol/PEPPOL-EN16931-R061/) |
| Shared server rules beyond the domestic preset | [BR-IC-02](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-IC-02/), [BR-IC-11](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-IC-11/), [BR-G-02](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-G-02/), [IGIC](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-IG-10/), [IPSI](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-tc434/BR-IP-10/), [R055](https://docs.peppol.eu/poacc/billing/3.0/rules/ubl-peppol/PEPPOL-EN16931-R055/). The [pinned Schematron](https://github.com/OpenPEPPOL/peppol-bis-invoice-3/blob/38d693d71d28d813781323a6ca97324edcc4d239/rules/sch/CEN-EN16931-UBL.sch) uses BR-AF and BR-AG for IGIC and IPSI. |

The workbook SHA-256 is `002a65e6da9debd9af5131e213d6ad1bbc2adc47641b62a9311924ecc7b4cfc9`. The table layout and links are Kompress implementation decisions. When changing releases, update the two server UNCL lists from the same BIS code list and rule intersection as the desktop importer.

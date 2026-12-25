// SPDX-License-Identifier: MPL-2.0
use serde_json::Value;
use std::io::Write;
use std::process::{Command, Output, Stdio};

const SAMPLE: &str = include_str!("invoice.xml");
const RELEASES: [&str; 2] = ["3.0.22", "3.1.0"];

fn invoke(version: &str, xml: &str) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_kompress-peppol-check"))
        .env_clear()
        .arg(version)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(xml.as_bytes())
        .unwrap();
    child.wait_with_output().unwrap()
}

fn issues(version: &str, xml: &str) -> Vec<Value> {
    let result = invoke(version, xml);
    assert!(result.status.success(), "{result:?}");
    assert!(result.stderr.is_empty(), "{result:?}");
    let report: Value = serde_json::from_slice(&result.stdout).unwrap();
    assert_eq!(report["version"], version);
    report["issues"].as_array().unwrap().clone()
}

fn credit_note() -> String {
    SAMPLE.replace("<cbc:DueDate>2027-03-15</cbc:DueDate>", "")
        .replace("InvoiceTypeCode>380", "InvoiceTypeCode>381")
        .replace("InvoicedQuantity", "CreditedQuantity")
        .replace("Invoice", "CreditNote")
        .replace("<cac:AccountingSupplierParty>", "<cac:BillingReference><cac:InvoiceDocumentReference><cbc:ID>Demo-18</cbc:ID><cbc:IssueDate>2027-02-20</cbc:IssueDate></cac:InvoiceDocumentReference></cac:BillingReference><cac:AccountingSupplierParty>")
        .replace("</cbc:PaymentMeansCode>", "</cbc:PaymentMeansCode><cbc:PaymentDueDate>2027-03-15</cbc:PaymentDueDate>")
}

#[test]
fn invoice_and_credit_note_pass_both_releases() {
    let credit = credit_note();
    for version in RELEASES {
        assert_eq!(issues(version, SAMPLE), Vec::<Value>::new());
        assert_eq!(issues(version, &credit), Vec::<Value>::new());
    }
}

#[test]
fn self_billing_checks_the_document_type_against_its_own_profile() {
    let self_billed = |xml: &str| xml.replace("poacc:billing:", "poacc:selfbilling:");
    let invoice = self_billed(SAMPLE);
    let credit = self_billed(&credit_note());
    for version in RELEASES {
        for code in ["389", "527"] {
            let xml = invoice.replace(">380<", &format!(">{code}<"));
            assert!(issues(version, &xml).is_empty());
        }
        assert!(issues(version, &credit.replace(">381<", ">261<")).is_empty());
        for (xml, expected) in [(&invoice, "PEPPOL-EN16931-P0100"), (&credit, "PEPPOL-EN16931-P0101")] {
            let found = issues(version, xml);
            assert!(found.iter().any(|issue| issue["rule_id"] == expected && issue["severity"] == "error"), "{found:?}");
        }
    }
}

#[test]
fn slovak_correction_reference_is_a_warning_only_on_the_newer_release() {
    let corrected = SAMPLE
        .replace("InvoiceTypeCode>380", "InvoiceTypeCode>384")
        .replace(">Demo-19<", ">Demo-20<")
        .replace("IssueDate>2027-03-01", "IssueDate>2027-03-02")
        .replace(">81101<", ">81102<");
    let linked = corrected.replace(
        "<cac:AccountingSupplierParty>",
        concat!(
            "<cac:BillingReference><cac:InvoiceDocumentReference>",
            "<cbc:ID>Demo-19</cbc:ID><cbc:IssueDate>2027-03-01</cbc:IssueDate>",
            "</cac:InvoiceDocumentReference></cac:BillingReference><cac:AccountingSupplierParty>"
        ),
    );
    for version in RELEASES {
        assert!(issues(version, &linked).is_empty());
    }
    assert!(issues("3.0.22", &corrected).is_empty());
    let found = issues("3.1.0", &corrected);
    assert_eq!(found.len(), 1);
    assert_eq!(found[0]["rule_id"], "SK-R-001");
    assert_eq!(found[0]["severity"], "warning");
}

#[test]
fn detects_schema_errors_without_mistaking_them_for_processor_failures() {
    let invalid = SAMPLE.replace("2027-03-01", "2027-13-01");
    let found = issues("3.1.0", &invalid);
    assert_eq!(found[0]["layer"], "xsd");
    assert_eq!(found[0]["severity"], "error");
    assert_eq!(found[0]["location"], "line 6");
    assert!(found[0]["rule_id"].as_str().unwrap().starts_with("XSD-"));
}

#[test]
fn admin_probe_accepts_sample_and_flags_missing_reference() {
    let missing = SAMPLE.replace("<cbc:BuyerReference>Order-42</cbc:BuyerReference>", "");
    for version in RELEASES {
        assert!(issues(version, SAMPLE).is_empty());
        let found = issues(version, &missing);
        assert!(
            found.iter().any(|issue| issue["layer"] == "peppol"
                && issue["severity"] == "error"
                && issue["rule_id"] == "PEPPOL-EN16931-R003"),
            "{found:?}"
        );
    }
}

#[test]
fn errors_from_both_schematrons_and_order_reference_alternative() {
    let buyer = "<cbc:BuyerReference>Order-42</cbc:BuyerReference>";
    let missing = SAMPLE
        .replace(buyer, "")
        .replace("<cbc:RegistrationName>Test A</cbc:RegistrationName>", "");
    let order = SAMPLE.replace(
        buyer,
        "<cac:OrderReference><cbc:ID>42</cbc:ID></cac:OrderReference>",
    );
    for version in RELEASES {
        let found = issues(version, &missing);
        for (layer, id) in [("en16931", "BR-06"), ("peppol", "PEPPOL-EN16931-R003")] {
            assert!(
                found.iter().any(|issue| issue["layer"] == layer
                    && issue["severity"] == "error"
                    && issue["rule_id"] == id),
                "{found:?}"
            );
        }
        assert!(issues(version, &order).is_empty());
    }
}

#[test]
fn slovak_postcode_warning_tracks_release() {
    let missing = SAMPLE.replace("<cbc:PostalZone>81101</cbc:PostalZone>", "");
    assert!(issues("3.0.22", &missing).is_empty());
    let found = issues("3.1.0", &missing);
    assert!(
        found
            .iter()
            .any(|issue| issue["rule_id"] == "SK-R-004" && issue["severity"] == "warning"),
        "{found:?}"
    );
}

#[test]
fn dtd_is_rejected_before_native_parsing() {
    let xml = r#"<!DOCTYPE Invoice [<!ENTITY x SYSTEM "file:///missing">]><Invoice>&x;</Invoice>"#;
    assert_eq!(issues("3.1.0", xml)[0]["rule_id"], "XML-DTD");
}

#[test]
fn unsupported_release_and_limits_produce_no_report() {
    for output in [
        invoke("latest", ""),
        invoke("3.1.0", &format!("<r>{}</r>", "<e/>".repeat(50_000))),
    ] {
        assert!(!output.status.success());
        assert!(output.stdout.is_empty());
    }
}

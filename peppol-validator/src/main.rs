// SPDX-License-Identifier: MPL-2.0
//! Offline UBL 2.1, EN 16931 and Peppol BIS review for a single document.
mod native;

use std::ffi::CString;
use std::io::{Read, Write, stdin, stdout};
use std::process::ExitCode;

use roxmltree::{Document, ParsingOptions};
use serde::Serialize;

const MAX_XML: u64 = 100 * 1024 * 1024;
const MAX_ISSUES: usize = 100;
const SVRL: &str = "http://purl.oclc.org/dsdl/svrl";

// Err means no complete report is available. The caller can try another
// validator. Invoice errors are successful reports with findings.
type Validation<T> = Result<T, ()>;

#[derive(Clone, Copy, Serialize)]
enum Release {
    #[serde(rename = "3.0.22")]
    Bis3022,
    #[serde(rename = "3.1.0")]
    Bis310,
}

#[derive(Clone, Copy)]
enum Profile {
    Billing,
    SelfBilling,
}

impl Profile {
    fn of(root: roxmltree::Node<'_, '_>) -> Self {
        const CBC: &str = "urn:oasis:names:specification:ubl:schema:xsd:CommonBasicComponents-2";
        const SELF_BILLING: &str = "urn:cen.eu:en16931:2017#compliant#urn:fdc:peppol.eu:2017:poacc:selfbilling:3.0";
        let customization = root.children().find(|child| child.has_tag_name((CBC, "CustomizationID")));
        match customization.and_then(|node| node.text()).map(str::trim) {
            Some(SELF_BILLING) => Self::SelfBilling,
            _ => Self::Billing,
        }
    }
}

impl Release {
    fn rules(self, profile: Profile) -> (&'static str, &'static str) {
        macro_rules! pinned {
            ($en:literal, $bis:literal) => {
                (
                    include_str!(concat!(env!("OUT_DIR"), "/", $en, "-en16931.sch")),
                    include_str!(concat!(env!("OUT_DIR"), "/", $bis, "-peppol.sch")),
                )
            };
        }
        match (self, profile) {
            (Self::Bis3022, Profile::Billing) => pinned!("3.0.22", "3.0.22"),
            (Self::Bis310, Profile::Billing) => pinned!("3.1.0", "3.1.0"),
            // The May 2026 releases distribute byte-identical CEN rules.
            (Self::Bis3022, Profile::SelfBilling) => pinned!("3.0.22", "self-billing-3.0.2"),
            (Self::Bis310, Profile::SelfBilling) => pinned!("self-billing-3.1.0", "self-billing-3.1.0"),
        }
    }
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum Layer {
    Xsd,
    En16931,
    Peppol,
}

#[derive(Clone, Copy, Serialize)]
#[serde(rename_all = "lowercase")]
enum Severity {
    Error,
    Warning,
}

#[derive(Serialize)]
struct Issue {
    layer: Layer,
    severity: Severity,
    rule_id: String,
    location: String,
    message: String,
}

fn limited(text: &str) -> String {
    let mut out = String::new();
    for word in text.split_whitespace() {
        if out.len() >= 512 {
            break;
        }
        if !out.is_empty() {
            out.push(' ');
        }
        let end = word.floor_char_boundary((512 - out.len()).min(word.len()));
        out.push_str(&word[..end]);
        if end != word.len() {
            break;
        }
    }
    out
}

impl Issue {
    fn xml(id: &str, location: &str, message: &str) -> Issue {
        Self {
            layer: Layer::Xsd,
            severity: Severity::Error,
            rule_id: id.to_owned(),
            location: limited(location),
            message: limited(message),
        }
    }
}

#[derive(Serialize)]
struct Report {
    version: Release,
    issues: Vec<Issue>,
}

#[derive(Default)]
struct Findings {
    errors: Vec<Issue>,
    warnings: Vec<Issue>,
}

impl Findings {
    fn read(&mut self, layer: Layer, svrl: &str) -> Validation<()> {
        let document = Document::parse(svrl).map_err(|_| ())?;
        let root = document.root_element();
        if !root.has_tag_name((SVRL, "schematron-output"))
            || root.attribute("phase") != Some("#ALL")
            || !root
                .children()
                .any(|e| e.has_tag_name((SVRL, "fired-rule")))
        {
            return Err(());
        }
        for node in root
            .descendants()
            .filter(|n| n.tag_name().namespace() == Some(SVRL))
        {
            match node.tag_name().name() {
                "error" | "skipped-assert" => return Err(()),
                "failed-assert" => (),
                _ => continue,
            }
            let (severity, bucket) = match node.attribute("flag") {
                Some("fatal") => (Severity::Error, &mut self.errors),
                Some("warning") => (Severity::Warning, &mut self.warnings),
                _ => return Err(()),
            };
            let id = node.attribute("id").ok_or(())?;
            let text = node
                .children()
                .find(|e| e.has_tag_name((SVRL, "text")))
                .ok_or(())?;
            let message: String = text
                .descendants()
                .filter(|e| e.is_text())
                .filter_map(|e| e.text())
                .collect();
            if id.trim().is_empty() || id.len() > 128 || message.trim().is_empty() {
                return Err(());
            }
            if bucket.len() < MAX_ISSUES {
                // SchXslt emits fn:path() with a namespace URI on every component.
                let path = node.attribute("location").unwrap_or("");
                let location = path
                    .split('/')
                    .map(|segment| {
                        if segment.starts_with("Q{urn:oasis:names:specification:ubl:schema:xsd:") {
                            segment.split_once('}').map_or(segment, |(_, local)| local)
                        } else {
                            segment
                        }
                    })
                    .collect::<Vec<_>>()
                    .join("/");
                bucket.push(Issue {
                    layer,
                    severity,
                    rule_id: id.to_owned(),
                    location: limited(&location),
                    message: limited(&message),
                });
            }
        }
        Ok(())
    }

    fn finish(self) -> Vec<Issue> {
        self.errors
            .into_iter()
            .chain(self.warnings)
            .take(MAX_ISSUES)
            .collect()
    }
}

fn validate(input: &str, release: Release) -> Validation<Vec<Issue>> {
    let options = ParsingOptions {
        allow_dtd: false,
        nodes_limit: 200_000,
        ..Default::default()
    };
    let parsed = match Document::parse_with_options(input, options) {
        Ok(doc) => doc,
        Err(roxmltree::Error::DtdDetected) => {
            return Ok(vec![Issue::xml(
                "XML-DTD",
                "/",
                "Document types are prohibited.",
            )]);
        }
        Err(roxmltree::Error::NodesLimitReached) => return Err(()),
        Err(error) => {
            return Ok(vec![Issue::xml(
                "XML",
                &format!("line {}", error.pos().row),
                "Invalid XML.",
            )]);
        }
    };
    if parsed.descendants().filter(|e| e.is_element()).count() > 50_000 {
        return Err(());
    }
    let root = parsed.root_element();
    let schema = match (root.tag_name().namespace(), root.tag_name().name()) {
        (Some("urn:oasis:names:specification:ubl:schema:xsd:Invoice-2"), "Invoice") => {
            c"file:///xsdrt/maindoc/UBL-Invoice-2.1.xsd"
        }
        (Some("urn:oasis:names:specification:ubl:schema:xsd:CreditNote-2"), "CreditNote") => {
            c"file:///xsdrt/maindoc/UBL-CreditNote-2.1.xsd"
        }
        _ => {
            return Ok(vec![Issue::xml(
                "UBL-ROOT",
                "/",
                "Expected a UBL Invoice or CreditNote.",
            )]);
        }
    };
    // Omit the transport encoding declaration and any top-level processing instructions.
    let first_line = parsed.text_pos_at(root.range().start).row;
    let xml = CString::new(&input[root.range()]).map_err(|_| ())?;
    let profile = Profile::of(root);
    drop(parsed);
    let errors = native::schema(&xml, schema, first_line)?;
    if !errors.is_empty() {
        return Ok(errors);
    }
    let (en, bis) = release.rules(profile);
    let reports = native::Reports::run(&xml, en, bis)?;
    let mut findings = Findings::default();
    findings.read(Layer::En16931, reports.get(0)?)?;
    findings.read(Layer::Peppol, reports.get(1)?)?;
    Ok(findings.finish())
}

fn run() -> Validation<()> {
    let mut args = std::env::args_os().skip(1);
    let version = match (args.next().as_deref().and_then(|v| v.to_str()), args.next()) {
        (Some("3.0.22"), None) => Release::Bis3022,
        (Some("3.1.0"), None) => Release::Bis310,
        _ => return Err(()),
    };
    let mut input = String::new();
    if stdin()
        .lock()
        .take(MAX_XML + 1)
        .read_to_string(&mut input)
        .map_err(|_| ())? as u64
        > MAX_XML
    {
        return Err(());
    }
    let report = Report {
        version,
        issues: validate(&input, version)?,
    };
    let bytes = serde_json::to_vec(&report).map_err(|_| ())?;
    if bytes.len() > 512 * 1024 {
        return Err(());
    }
    stdout().lock().write_all(&bytes).map_err(|_| ())
}

fn main() -> ExitCode {
    if run().is_ok() {
        ExitCode::SUCCESS
    } else {
        ExitCode::FAILURE
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn svrl(content: &str) -> String {
        format!(
            r##"<schematron-output xmlns="{SVRL}" phase="#ALL"><fired-rule/>{content}</schematron-output>"##
        )
    }

    #[test]
    fn late_errors_take_priority_over_earlier_warnings() {
        let warning =
            r#"<failed-assert id="W" flag="warning"><text>Warning</text></failed-assert>"#;
        let error = r#"<failed-assert id="E" flag="fatal"><text>Failure</text></failed-assert>"#;
        let mut findings = Findings::default();
        findings
            .read(Layer::En16931, &svrl(&warning.repeat(120)))
            .unwrap();
        findings.read(Layer::Peppol, &svrl(error)).unwrap();
        let issues = findings.finish();
        assert_eq!(issues.len(), MAX_ISSUES);
        assert_eq!(issues[0].rule_id, "E");
    }

    #[test]
    fn incomplete_native_reports_never_count_as_success() {
        for xml in [
            svrl("<skipped-assert/>"),
            svrl("<error/>"),
            svrl("<failed-assert/>"),
            svrl("").replace("<fired-rule/>", ""),
        ] {
            assert!(Findings::default().read(Layer::En16931, &xml).is_err());
        }
    }
}

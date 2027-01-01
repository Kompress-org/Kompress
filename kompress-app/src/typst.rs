use common::proto::kompress::document_data::DocumentTemplateRevision;
pub use common::typst_contract::{TypstContract, TypstContractError};

/// Parses the first meaningful declaration from stored Typst source for the
/// admin mapping workflow. It must be the literal `kompress_fields` tuple;
/// only whitespace and comments may precede it. The server independently runs
/// the same shared parser before accepting a submitted mapping.
pub fn parse_contract(source: &str) -> Result<TypstContract, TypstContractError> {
    common::typst_contract::parse(source)
}

/// Parses the source carried by an immutable template revision response. Admin
/// workflows should retain `revision.id` separately and send it back when they
/// submit the reviewed table mapping.
pub fn parse_template_revision(
    revision: &DocumentTemplateRevision,
) -> Result<TypstContract, TypstContractError> {
    parse_contract(&revision.source_code)
}

#[cfg(test)]
mod tests {
    use super::{parse_contract, parse_template_revision};
    use common::proto::kompress::document_data::DocumentTemplateRevision;

    #[test]
    fn exposes_typst_fields_to_client_workflows() {
        let contract =
            parse_contract(r#"#let kompress_fields = ("invoice.number", "items[].quantity")"#)
                .unwrap();

        assert_eq!(contract.field_paths, ["invoice.number", "items[].quantity"]);

        let revision = DocumentTemplateRevision {
            id: 42,
            source_code: r#"#let kompress_fields = ("invoice.number",)"#.to_string(),
            ..Default::default()
        };
        assert_eq!(
            parse_template_revision(&revision).unwrap().field_paths,
            ["invoice.number"]
        );
    }
}

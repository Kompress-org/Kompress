//! What a later rename of the contract must not change by accident.
use prost::Message;
use prost_types::field_descriptor_proto::Type;
use prost_types::{DescriptorProto, EnumDescriptorProto, FieldDescriptorProto, FileDescriptorSet};

use crate::proto::kompress::FILE_DESCRIPTOR_SET;
use crate::proto::kompress::common::{CellValue, LinkValue, cell_value::Kind};

struct Contract {
    messages: Vec<(String, DescriptorProto)>,
    enums: Vec<(String, EnumDescriptorProto)>,
}

impl Contract {
    fn load() -> Self {
        let set = FileDescriptorSet::decode(FILE_DESCRIPTOR_SET).unwrap();
        let mut contract = Self { messages: Vec::new(), enums: Vec::new() };
        for file in set.file {
            if let Some(scope) = file.package().strip_prefix("kompress.") {
                contract.add(scope, file.message_type.clone(), file.enum_type.clone());
            }
        }
        contract
    }

    fn add(&mut self, scope: &str, messages: Vec<DescriptorProto>, enums: Vec<EnumDescriptorProto>) {
        for item in enums {
            self.enums.push((format!("{scope}.{}", item.name()), item));
        }
        for mut message in messages {
            let name = format!("{scope}.{}", message.name());
            let (nested, enums) =
                (std::mem::take(&mut message.nested_type), std::mem::take(&mut message.enum_type));
            self.add(&name, nested, enums);
            self.messages.push((name, message));
        }
    }

    fn message(&self, name: &str) -> &DescriptorProto {
        &self.messages.iter().find(|(known, _)| known == name).unwrap_or_else(|| panic!("no message {name}")).1
    }

    fn fields(&self) -> impl Iterator<Item = (String, &FieldDescriptorProto)> {
        self.messages.iter().flat_map(|(name, message)| {
            message.field.iter().map(move |field| (format!("{name}.{}", field.name()), field))
        })
    }
}

fn is_integer(field: &FieldDescriptorProto) -> bool {
    matches!(field.r#type(), Type::Int32 | Type::Int64 | Type::Uint32 | Type::Uint64)
}

#[test]
fn renamed_fields_keep_the_number_of_their_meaning() {
    let contract = Contract::load();
    for (message, field, number) in [
        ("tables_data.PostTableDataResponse", "record_revision", 4),
        ("tables_data.PutTableDataResponse", "record_revision", 4),
        ("tables_data.RecordStatus", "record_revision", 9),
        ("tables_data.RetiredRecord", "record_revision", 2),
        ("tables_data.VersionMember", "record_revision", 10),
        ("tables_data.AuditEvent", "record_revision", 7),
        ("tables_data.StageTableDataImportRequest", "expected_import_revision", 4),
        ("tables_data.ResolvedLinkValues", "source_revision", 5),
        ("tables_data.ResolvedTableLinkUpdate", "source_revision", 5),
        ("tables_data.ResolvedTableLink", "effective", 2),
        ("tables_data.ResolvedTableLink", "available_update", 4),
        ("tables_data.ResolvedTableLink", "accepted", 5),
        ("tables_data.RecordVersionPolicy", "revision", 4),
        ("table_definition.TableDeletionPlan", "deletes_profile", 6),
        ("table_definition.TableDeletionPlan", "version_policy_count", 7),
        ("document_data.DocumentTemplateDeletionTable", "table_revision", 5),
        ("document_data.DocumentTemplateDeletionTable", "review_token", 7),
        ("document_data.Document", "document_revision", 7),
        ("document_data.DocumentRevisionRef", "document_revision", 3),
        ("document_data.DocumentTemplateRevision", "template_version", 4),
        ("document_data.GetDocumentTemplateRevisionRequest", "document_revision", 4),
        ("document_data.IssueDocumentRequest", "expected_revision", 1),
        ("legal_archive.StoreDocumentRequest", "document_revision", 3),
        ("posting_templates.PostingTemplateDescription", "template_revision", 2),
        ("posting_templates.PostingTemplatePreview", "template_revision", 2),
        ("einvoicing.LocalValidatorSettings", "settings_token", 5),
        ("einvoicing.SetLocalValidatorSettingsRequest", "settings_token", 3),
        ("einvoicing.InvoiceAnswers", "answer_token", 5),
        ("einvoicing.ResolveInvoiceAnswerRequest", "answer_token", 2),
        ("analytics.ReportAssetSummary", "retired", 7),
        ("analytics.ExecuteReportDatasetRequest", "inline_definition", 8),
        ("single_entry_accounting.Category", "retired", 5),
        ("exchange_rates.ExchangeRateSelection", "custom_rate_revision", 7),
        ("accounting.JournalLine", "source_record_revision", 12),
        ("bank_reconciliation.ImportPreview", "problems", 4),
        ("accounting.FinancialReportBundle", "problems", 6),
    ] {
        let found = contract.message(message).field.iter().find(|item| item.name() == field);
        assert_eq!(found.map(FieldDescriptorProto::number), Some(number), "{message}.{field}");
    }
}

#[test]
fn retired_numbers_and_names_are_never_used_again() {
    let contract = Contract::load();
    for (message, number, name) in [
        ("common.LinkValue", 2, "revision"),
        ("common.LinkValue", 2, "version"),
        ("table_definition.DeleteTableRequest", 3, "expected_table_revision"),
        ("table_definition.TableDeletionPlan", 3, "table_revision"),
        ("document_data.Document", 19, "history"),
        ("analytics.ExecuteReportDatasetRequest", 2, "version"),
    ] {
        let descriptor = contract.message(message);
        assert!(
            descriptor.reserved_range.iter().any(|range| (range.start()..range.end()).contains(&number)),
            "{message} {number}"
        );
        assert!(descriptor.reserved_name.iter().any(|reserved| reserved == name), "{message} {name}");
    }
}

#[test]
fn a_reviewed_operation_carries_its_own_precondition() {
    let contract = Contract::load();
    for (message, field, kind) in [
        ("table_definition.DeleteTableRequest", "table_id", Type::Int64),
        ("table_definition.DeleteTableRequest", "review_token", Type::String),
        ("document_data.DocumentTemplateDeletionTable", "review_token", Type::String),
        ("tables_data.StageTableDataImportRequest", "table_id", Type::Int64),
        ("posting_templates.ApplyPostingTemplateRequest", "review_token", Type::String),
        ("common.AcceptLink", "reviewed_revision", Type::Int64),
    ] {
        let found = contract.message(message).field.iter().find(|item| item.name() == field);
        assert_eq!(found.map(FieldDescriptorProto::r#type), Some(kind), "{message}.{field}");
    }
    // A preview proves nothing yet, so it has nothing to hand in.
    let preview = contract.message("posting_templates.PreviewPostingTemplateRequest");
    assert!(preview.field.iter().all(|field| field.name() != "review_token"));
    // A retained table loses nothing, so there is no removal to review.
    let retained = contract.message("document_data.DocumentTemplateRetainedTable");
    assert!(retained.field.iter().all(|field| field.name() != "review_token"));
}

/// A counter that refuses a stale change is a revision, and says so.
#[test]
fn an_expected_number_is_a_revision() {
    for (name, field) in Contract::load().fields() {
        let short = field.name();
        if is_integer(field) && short.starts_with("expected_") && !short.ends_with("_id") && !short.ends_with("_ids") {
            assert!(short.ends_with("_revision"), "{name}");
        }
    }
}

/// Every version is a state somebody issued or published, or belongs to a
/// format, a calculation or a program.
#[test]
fn a_version_number_belongs_to_something_issued_published_or_external() {
    let known = [
        "accounting.FinancialReportBundle.calculation_version",
        "accounting.FinancialReportSummary.calculation_version",
        "analytics.ExecuteReportDatasetRequest.published_version",
        "analytics.GetReportAssetRequest.version",
        "analytics.ReportAsset.version",
        "analytics.ReportAssetSummary.published_version",
        "analytics.ReportDatasetSnapshot.version",
        "analytics.ReportDatasetVersionRef.version",
        "analytics.ReportDefinition.schema_version",
        "analytics.ReportPersonalView.report_version",
        "analytics.ReportVersionSummary.version",
        "analytics.RestoreReportDraftRequest.version",
        "auth.ServerIdentity.connection_management_version",
        "document_data.Document.document_version",
        "document_data.DocumentDraft.prospective_version",
        "document_data.DocumentTemplateRevision.template_version",
        "document_data.IssuedDocumentVersion.document_version",
        "document_data.IssuedDocumentVersion.template_version",
        "table_definition.ModuleDataExportId.version",
    ];
    for (name, field) in Contract::load().fields() {
        let version = field.name() == "version" || field.name().ends_with("_version");
        assert!(!version || !is_integer(field) || known.contains(&name.as_str()), "{name}");
    }
}

/// An omitted choice must not pass for a real one. The exceptions have a zero
/// value that is right when nothing is said.
#[test]
fn an_omitted_choice_is_unspecified() {
    let meaningful = [
        "auth.SecurityPolicyScope",
        "common.ProviderWarning.Code",
        "common.ProviderWarning.Severity",
        "search2.FilterType",
        "table_definition.ColumnTypeSpelling",
        "table_definition.LedgerPostingDirection",
        "table_definition.LinkMode",
        "table_definition.MoneyRounding",
        "table_script.ScriptEnforcement",
        "table_validation.MaskStorageMode",
        "tables_data.ImportReferenceMatch",
        "tables_data.RecordDelivery",
        "tables_data.ResolvedTableLinkStatus",
        "tables_data.RowIdDirection",
        "tables_data.RowNavigationMode",
        "tables_data.VersionRounding",
    ];
    for (name, item) in &Contract::load().enums {
        let zero = item.value.iter().find(|value| value.number() == 0).unwrap();
        assert!(
            zero.name().ends_with("UNSPECIFIED") || meaningful.contains(&name.as_str()),
            "{name} starts with {}", zero.name()
        );
    }
}

/// Saved links of earlier records have a revision under number 2. Reading one
/// gives the same record.
#[test]
fn a_link_saved_with_a_revision_still_names_its_record() {
    let saved = [0x42, 4, 0x08, 7, 0x10, 2];
    assert_eq!(
        CellValue::decode(saved.as_slice()).unwrap().kind,
        Some(Kind::Link(LinkValue { id: 7 }))
    );
}

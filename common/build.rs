fn main() -> Result<(), Box<dyn std::error::Error>> {
    let serde = "#[derive(serde::Serialize, serde::Deserialize)]";
    let custom_eshop = std::env::var_os("CARGO_FEATURE_CUSTOM_ESHOP").is_some();
    let mut protos = vec![
        "proto/sales.proto",
        "proto/accounting.proto",
        "proto/bank_reconciliation.proto",
        "proto/single_entry_accounting.proto",
        "proto/inventory_valuation.proto",
        "proto/common.proto",
        "proto/company_directory.proto",
        "proto/companies.proto",
        "proto/pricing.proto",
        "proto/posting_templates.proto",
        "proto/document_data.proto",
        "proto/ecb.proto",
        "proto/exchange_rates.proto",
        "proto/analytics.proto",
        "proto/auth.proto",
        "proto/ui_assistance.proto",
        "proto/ssh_auth.proto",
        "proto/two_factor.proto",
        "proto/connection_management.proto",
        "proto/backup.proto",
        "proto/search.proto",
        "proto/search2.proto",
        "proto/carry_rules.proto",
        "proto/table_definition.proto",
        "proto/table_interaction.proto",
        "proto/table_script.proto",
        "proto/table_structure.proto",
        "proto/table_validation.proto",
        "proto/tables_data.proto",
        "proto/xml.proto",
        "proto/einvoicing.proto",
        "proto/legal_archive.proto",
    ];
    if custom_eshop {
        protos.insert(0, "proto/eshop.proto");
    }
    let descriptor_path =
        std::path::PathBuf::from(std::env::var("OUT_DIR")?).join("descriptor.bin");
    tonic_prost_build::configure()
        .build_server(true)
        .file_descriptor_set_path(descriptor_path)
        .out_dir("src/proto")
        // These packages cross the native-client boundary. Keeping the derives
        // here makes the root common crate usable by TUI and Tauri alike.
        .type_attribute(".kompress.sales", serde)
        .type_attribute(".kompress.eshop", serde)
        .type_attribute(".kompress.accounting", serde)
        .type_attribute(".kompress.bank_reconciliation", serde)
        .type_attribute(".kompress.single_entry_accounting", serde)
        .type_attribute(".kompress.inventory_valuation", serde)
        .type_attribute(".kompress.posting_templates", serde)
        .type_attribute(".kompress.xml", serde)
        .type_attribute(".kompress.einvoicing", serde)
        .field_attribute(
            ".kompress.einvoicing.Delivery.archive_id",
            "#[serde(default)]",
        )
        .type_attribute(".kompress.legal_archive", serde)
        .field_attribute(
            ".kompress.legal_archive.Entry.retain_until",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.legal_archive.StoreFileRequest.retain_until",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.legal_archive.StoreDocumentRequest.retain_until",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.legal_archive.StoreXmlRequest.retain_until",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.legal_archive.StoreDocumentRequest.search_text",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.legal_archive.ListEntriesRequest.query",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.legal_archive.ListEntriesResponse.has_more",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.legal_archive.ListEntriesResponse.next_before_id",
            "#[serde(default)]",
        )
        .type_attribute(".kompress.analytics", serde)
        .field_attribute(
            ".kompress.analytics.ReportDashboardFilter.primary",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.analytics.ReportDashboardDefinition.queries",
            "#[serde(default)]",
        )
        .type_attribute(".kompress.ui_assistance", serde)
        .type_attribute(".kompress.auth", serde)
        .type_attribute(".kompress.ssh_auth", serde)
        .type_attribute(".kompress.connection_management", serde)
        .type_attribute(".kompress.common", serde)
        .type_attribute(".kompress.companies", serde)
        .type_attribute(".kompress.pricing.TableReference", serde)
        .type_attribute(".kompress.pricing.RecordReference", serde)
        .type_attribute(".kompress.pricing.PricingFieldRole", serde)
        .type_attribute(".kompress.pricing.PricingField", serde)
        .type_attribute(".kompress.pricing.ManualPricePolicy", serde)
        .type_attribute(".kompress.pricing.MissingPricePolicy", serde)
        .type_attribute(".kompress.pricing.PricingBinding", serde)
        .type_attribute(".kompress.pricing.PricingSource", serde)
        .type_attribute(".kompress.pricing.GetPricingSetupRequest", serde)
        .type_attribute(".kompress.pricing.PricingSetup", serde)
        .type_attribute(".kompress.pricing.CreatePricingTablesRequest", serde)
        .type_attribute(".kompress.pricing.CreatePricingTablesResponse", serde)
        .type_attribute(".kompress.pricing.BindingConversion", serde)
        .type_attribute(".kompress.pricing.PricingOutcome", serde)
        .type_attribute(".kompress.pricing.RuleExplanation", serde)
        .type_attribute(".kompress.pricing.ConversionExplanation", serde)
        .type_attribute(".kompress.pricing.PricePreview", serde)
        .type_attribute(".kompress.pricing.PreviewPricingResponse", serde)
        .type_attribute(".kompress.pricing.PricingChoiceKind", serde)
        .type_attribute(".kompress.pricing.PricingChoice", serde)
        .type_attribute(".kompress.pricing.PriceOrigin", serde)
        .type_attribute(".kompress.pricing.GetPricingHistoryRequest", serde)
        .type_attribute(".kompress.pricing.PricingDecision", serde)
        .type_attribute(".kompress.pricing.PricingHistory", serde)
        .type_attribute(".kompress.document_data", serde)
        .field_attribute(
            ".kompress.document_data.Document.archive_entry_id",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.document_data.Document.archived_at",
            "#[serde(default)]",
        )
        .type_attribute(
            ".kompress.document_data.DocumentTemplateVersion",
            "#[derive(Eq)]",
        )
        .type_attribute(".kompress.ecb", serde)
        .type_attribute(".kompress.exchange_rates", serde)
        .type_attribute(".kompress.search", serde)
        .type_attribute(".kompress.search2", serde)
        .type_attribute(".kompress.table_definition", serde)
        .type_attribute(".kompress.carry_rules", serde)
        .type_attribute(
            ".kompress.table_definition.ColumnDefinition",
            "#[serde(default)]",
        )
        .type_attribute(
            ".kompress.table_definition.AccountingDefinition",
            "#[serde(default)]",
        )
        .type_attribute(
            ".kompress.table_definition.ConversionDefinition",
            "#[serde(deny_unknown_fields)]",
        )
        .type_attribute(
            ".kompress.table_definition.ExchangeRateDefinition",
            "#[serde(deny_unknown_fields)]",
        )
        .type_attribute(
            ".kompress.table_definition.LedgerPostingDefinition",
            "#[serde(default)]",
        )
        .type_attribute(
            ".kompress.table_definition.LinkedValueDefinition",
            "#[serde(default)]",
        )
        .type_attribute(".kompress.table_interaction", serde)
        .type_attribute(".kompress.table_script", serde)
        .type_attribute(".kompress.table_structure", serde)
        .type_attribute(".kompress.table_validation", serde)
        .type_attribute(".kompress.tables_data.DataMenuField", serde)
        .type_attribute(".kompress.tables_data.DataMenuLayout", serde)
        .field_attribute(
            ".kompress.tables_data.DataMenuField.link_column",
            r#"#[serde(rename = "linkColumn", default, skip_serializing_if = "String::is_empty")]"#,
        )
        // Only response-side types cross into the GUI.
        .type_attribute(".kompress.tables_data.PostTableDataResponse", serde)
        .type_attribute(".kompress.tables_data.PutTableDataResponse", serde)
        .type_attribute(".kompress.tables_data.RateDependencyBlocker", serde)
        .type_attribute(".kompress.tables_data.ValueState", serde)
        .type_attribute(".kompress.tables_data.FieldState", serde)
        .type_attribute(".kompress.tables_data.AffectedRecord", serde)
        .type_attribute(".kompress.tables_data.DuplicateValueChange", serde)
        .type_attribute(".kompress.tables_data.ValueOverride", serde)
        .type_attribute(".kompress.tables_data.OverrideSource", serde)
        .type_attribute(".kompress.tables_data.TableUpdateImpactResponse", serde)
        .type_attribute(".kompress.tables_data.SaveRowVersionResponse", serde)
        .type_attribute(".kompress.tables_data.RowFreezeState", serde)
        .type_attribute(".kompress.tables_data.RowRestoreConflictKind", serde)
        .type_attribute(".kompress.tables_data.RowRestoreConflictKind", "#[serde(rename_all = \"snake_case\")]")
        .type_attribute(".kompress.tables_data.RowRestoreAction", serde)
        .type_attribute(".kompress.tables_data.RowRestoreAction", "#[serde(rename_all = \"snake_case\")]")
        .type_attribute(".kompress.tables_data.RowRestoreIssue", serde)
        .type_attribute(".kompress.tables_data.RowRestoreIssue", "#[serde(rename_all = \"snake_case\")]")
        .type_attribute(".kompress.tables_data.RecordFieldKind", serde)
        .type_attribute(".kompress.tables_data.RecordValueMode", serde)
        .type_attribute(".kompress.tables_data.RecordValueMode", "#[serde(rename_all = \"snake_case\")]")
        .type_attribute(".kompress.tables_data.RecordFieldKind", "#[serde(rename_all = \"snake_case\")]")
        .type_attribute(".kompress.tables_data.RowLifecycleActionResponse", serde)
        .type_attribute(".kompress.tables_data.LookupRestoreResponse", serde)
        .type_attribute(".kompress.tables_data.LookupRestoreRow", serde)
        .type_attribute(".kompress.tables_data.LookupRestoreChange", serde)
        .type_attribute(".kompress.tables_data.RowAuditEventKind", serde)
        .type_attribute(".kompress.tables_data.RowAuditEvent", serde)
        .type_attribute(".kompress.tables_data.ListAuditEventsResponse", serde)
        .type_attribute(".kompress.tables_data.DeleteTableDataResponse", serde)
        .type_attribute(".kompress.tables_data.ResolvedTableLinkVersion", serde)
        .type_attribute(".kompress.tables_data.ResolvedTableLinkUpdate", serde)
        .type_attribute(".kompress.tables_data.ResolvedTableLink", serde)
        .type_attribute(".kompress.tables_data.OwnedChildVersion", serde)
        .type_attribute(".kompress.tables_data.OwnedChildGroup", serde)
        .type_attribute(".kompress.tables_data.OwnedChildren", serde)
        .type_attribute(".kompress.tables_data.GetTableDataResponse", serde)
        .type_attribute(".kompress.tables_data.RowNavigation", serde)
        .type_attribute(".kompress.tables_data.GetLastTableDataResponse", serde)
        .type_attribute(".kompress.tables_data.GetAdjacentTableDataResponse", serde)
        .type_attribute(".kompress.tables_data.ResolvedTableLinkStatus", serde)
        .type_attribute(".kompress.tables_data.RowNavigationMode", serde)
        .field_attribute(
            ".kompress.table_validation.FieldValidation.locked",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.table_validation.FieldValidation.required_by",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.table_validation.UpdateFieldValidationRequest.update_mask",
            "#[serde(skip)]",
        )
        .field_attribute(
            ".kompress.table_definition.ColumnDefinition.boolean_ledger",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.table_definition.CreateOwnedTableRequest.nonnegative_ledger_columns",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.table_definition.AddTableColumnsRequest.nonnegative_ledger_columns",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.table_definition.PutTableDefinitionRequest.nonnegative_ledger_columns",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.table_definition.TableLifecyclePolicy.nonnegative_ledger_columns",
            "#[serde(default)]",
        )
        .field_attribute(
            ".kompress.table_definition.PutTableDefinitionRequest.cascade_delete_interactions",
            "#[serde(default)]",
        )
        .type_attribute(
            ".kompress.table_validation.CountMode",
            "#[serde(rename_all = \"SCREAMING_SNAKE_CASE\")]",
        )
        .type_attribute(
            ".kompress.table_validation.PatternPositionKind",
            "#[serde(rename_all = \"SCREAMING_SNAKE_CASE\")]",
        )
        .type_attribute(
            ".kompress.table_validation.CharacterConstraintKind",
            "#[serde(rename_all = \"SCREAMING_SNAKE_CASE\")]",
        )
        .compile_protos(&protos, &["proto"])?;

    println!("cargo:rerun-if-changed=build.rs");
    for proto in &protos {
        println!("cargo:rerun-if-changed={proto}");
    }

    Ok(())
}

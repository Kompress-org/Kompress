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
        .type_attribute(".komp_ac.sales", serde)
        .type_attribute(".komp_ac.eshop", serde)
        .type_attribute(".komp_ac.accounting", serde)
        .type_attribute(".komp_ac.bank_reconciliation", serde)
        .type_attribute(".komp_ac.single_entry_accounting", serde)
        .type_attribute(".komp_ac.inventory_valuation", serde)
        .type_attribute(".komp_ac.posting_templates", serde)
        .type_attribute(".komp_ac.xml", serde)
        .type_attribute(".komp_ac.einvoicing", serde)
        .field_attribute(
            ".komp_ac.einvoicing.Delivery.archive_id",
            "#[serde(default)]",
        )
        .type_attribute(".komp_ac.legal_archive", serde)
        .field_attribute(
            ".komp_ac.legal_archive.Entry.retain_until",
            "#[serde(default)]",
        )
        .field_attribute(
            ".komp_ac.legal_archive.StoreFileRequest.retain_until",
            "#[serde(default)]",
        )
        .field_attribute(
            ".komp_ac.legal_archive.StoreDocumentRequest.retain_until",
            "#[serde(default)]",
        )
        .field_attribute(
            ".komp_ac.legal_archive.StoreXmlRequest.retain_until",
            "#[serde(default)]",
        )
        .field_attribute(
            ".komp_ac.legal_archive.StoreDocumentRequest.search_text",
            "#[serde(default)]",
        )
        .field_attribute(
            ".komp_ac.legal_archive.ListEntriesRequest.query",
            "#[serde(default)]",
        )
        .field_attribute(
            ".komp_ac.legal_archive.ListEntriesResponse.has_more",
            "#[serde(default)]",
        )
        .field_attribute(
            ".komp_ac.legal_archive.ListEntriesResponse.next_before_id",
            "#[serde(default)]",
        )
        .type_attribute(".komp_ac.analytics", serde)
        .field_attribute(
            ".komp_ac.analytics.ReportDashboardFilter.primary",
            "#[serde(default)]",
        )
        .field_attribute(
            ".komp_ac.analytics.ReportDashboardDefinition.queries",
            "#[serde(default)]",
        )
        .type_attribute(".komp_ac.ui_assistance", serde)
        .type_attribute(".komp_ac.auth", serde)
        .type_attribute(".komp_ac.ssh_auth", serde)
        .type_attribute(".komp_ac.connection_management", serde)
        .type_attribute(".komp_ac.common", serde)
        .type_attribute(".komp_ac.companies", serde)
        .type_attribute(".komp_ac.pricing.TableReference", serde)
        .type_attribute(".komp_ac.pricing.RecordReference", serde)
        .type_attribute(".komp_ac.pricing.PricingFieldRole", serde)
        .type_attribute(".komp_ac.pricing.PricingField", serde)
        .type_attribute(".komp_ac.pricing.ManualPricePolicy", serde)
        .type_attribute(".komp_ac.pricing.MissingPricePolicy", serde)
        .type_attribute(".komp_ac.pricing.PricingBinding", serde)
        .type_attribute(".komp_ac.pricing.PricingSource", serde)
        .type_attribute(".komp_ac.pricing.GetPricingSetupRequest", serde)
        .type_attribute(".komp_ac.pricing.PricingSetup", serde)
        .type_attribute(".komp_ac.pricing.CreatePricingTablesRequest", serde)
        .type_attribute(".komp_ac.pricing.CreatePricingTablesResponse", serde)
        .type_attribute(".komp_ac.pricing.BindingConversion", serde)
        .type_attribute(".komp_ac.pricing.PricingOutcome", serde)
        .type_attribute(".komp_ac.pricing.RuleExplanation", serde)
        .type_attribute(".komp_ac.pricing.ConversionExplanation", serde)
        .type_attribute(".komp_ac.pricing.PricePreview", serde)
        .type_attribute(".komp_ac.pricing.PreviewPricingResponse", serde)
        .type_attribute(".komp_ac.pricing.PricingChoiceKind", serde)
        .type_attribute(".komp_ac.pricing.PricingChoice", serde)
        .type_attribute(".komp_ac.pricing.PriceOrigin", serde)
        .type_attribute(".komp_ac.pricing.GetPricingHistoryRequest", serde)
        .type_attribute(".komp_ac.pricing.PricingDecision", serde)
        .type_attribute(".komp_ac.pricing.PricingHistory", serde)
        .type_attribute(".komp_ac.document_data", serde)
        .field_attribute(
            ".komp_ac.document_data.Document.archive_entry_id",
            "#[serde(default)]",
        )
        .field_attribute(
            ".komp_ac.document_data.Document.archived_at",
            "#[serde(default)]",
        )
        .type_attribute(
            ".komp_ac.document_data.DocumentTemplateVersion",
            "#[derive(Eq)]",
        )
        .type_attribute(".komp_ac.ecb", serde)
        .type_attribute(".komp_ac.exchange_rates", serde)
        .type_attribute(".komp_ac.search", serde)
        .type_attribute(".komp_ac.search2", serde)
        .type_attribute(".komp_ac.table_definition", serde)
        .type_attribute(".komp_ac.carry_rules", serde)
        .type_attribute(
            ".komp_ac.table_definition.ColumnDefinition",
            "#[serde(default)]",
        )
        .type_attribute(
            ".komp_ac.table_definition.LedgerPostingDefinition",
            "#[serde(default)]",
        )
        .type_attribute(".komp_ac.table_script", serde)
        .type_attribute(".komp_ac.table_structure", serde)
        .type_attribute(".komp_ac.table_validation", serde)
        // Only response-side types cross into the GUI.
        .type_attribute(".komp_ac.tables_data.PostTableDataResponse", serde)
        .type_attribute(".komp_ac.tables_data.PutTableDataResponse", serde)
        .type_attribute(".komp_ac.tables_data.ScriptOverrideWarning", serde)
        .type_attribute(".komp_ac.tables_data.TableUpdateImpactResponse", serde)
        .type_attribute(".komp_ac.tables_data.SaveRowVersionResponse", serde)
        .type_attribute(".komp_ac.tables_data.RowFreezeState", serde)
        .type_attribute(".komp_ac.tables_data.RowLifecycleActionResponse", serde)
        .type_attribute(".komp_ac.tables_data.RowAuditEventKind", serde)
        .type_attribute(".komp_ac.tables_data.RowAuditEvent", serde)
        .type_attribute(".komp_ac.tables_data.ListAuditEventsResponse", serde)
        .type_attribute(".komp_ac.tables_data.DeleteTableDataResponse", serde)
        .type_attribute(".komp_ac.tables_data.ResolvedTableLinkVersion", serde)
        .type_attribute(".komp_ac.tables_data.ResolvedTableLinkUpdate", serde)
        .type_attribute(".komp_ac.tables_data.ResolvedTableLink", serde)
        .type_attribute(".komp_ac.tables_data.GetTableDataResponse", serde)
        .type_attribute(".komp_ac.tables_data.RowNavigation", serde)
        .type_attribute(".komp_ac.tables_data.GetLastTableDataResponse", serde)
        .type_attribute(".komp_ac.tables_data.GetAdjacentTableDataResponse", serde)
        .type_attribute(".komp_ac.tables_data.ResolvedTableLinkStatus", serde)
        .type_attribute(".komp_ac.tables_data.RowNavigationMode", serde)
        .field_attribute(
            ".komp_ac.table_validation.FieldValidation.locked",
            "#[serde(default)]",
        )
        .field_attribute(
            ".komp_ac.table_validation.FieldValidation.required_by",
            "#[serde(default)]",
        )
        .field_attribute(
            ".komp_ac.table_validation.UpdateFieldValidationRequest.update_mask",
            "#[serde(skip)]",
        )
        .field_attribute(
            ".komp_ac.table_definition.ColumnDefinition.boolean_ledger",
            "#[serde(default)]",
        )
        .type_attribute(
            ".komp_ac.table_validation.CountMode",
            "#[serde(rename_all = \"SCREAMING_SNAKE_CASE\")]",
        )
        .type_attribute(
            ".komp_ac.table_validation.PatternPositionKind",
            "#[serde(rename_all = \"SCREAMING_SNAKE_CASE\")]",
        )
        .type_attribute(
            ".komp_ac.table_validation.CharacterConstraintKind",
            "#[serde(rename_all = \"SCREAMING_SNAKE_CASE\")]",
        )
        .compile_protos(&protos, &["proto"])?;

    println!("cargo:rerun-if-changed=build.rs");
    for proto in &protos {
        println!("cargo:rerun-if-changed={proto}");
    }

    Ok(())
}

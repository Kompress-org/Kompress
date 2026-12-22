use std::collections::BTreeMap;

use common::blueprint::ScriptEnforcement;
use common::carry::{CarryDestination, CarryRule, CarryRules, CarryTransfer};
use common::field_type::FieldType;
use common::proto::kompress::carry_rules as carry_proto;
use common::proto::kompress::table_definition::{
    BooleanLedgerOperator as ProtoBooleanLedgerOperator, ChildReferenceDefinition, ColumnBehavior,
    ColumnDefinition, ConversionDefinition, ExchangeRateDefinition, LedgerPostingDefinition, LedgerPostingDirection,
    LinkMode, LinkedValueDefinition, MoneyRounding, ScriptInfo, TableDetail,
};
use common::proto::kompress::table_structure::{CompanionRole, TableColumn, TableStructureResponse};
use common::proto::kompress::table_validation::{
    AllowedValues, CharacterLimits, DisplayMask, FieldValidation, PatternRule, PatternRules,
};
use common::script_operations::{AggregateOperation, LedgerEffectOperation};

use crate::scripts::{ScriptDependency, ScriptDependencyKind, TableScript};

use super::builder::column_script_info;
use super::*;

fn structure_column(name: &str, field_type: &str) -> TableColumn {
    TableColumn {
        name: name.to_string(),
        data_type: "TEXT".to_string(),
        field_type: field_type.to_string(),
        ..Default::default()
    }
}

fn definition(name: &str, field_type: &str) -> ColumnDefinition {
    ColumnDefinition {
        name: name.to_string(),
        field_type: field_type.to_string(),
        ..Default::default()
    }
}

fn table(name: &str, columns: Vec<ColumnDefinition>) -> TableDetail {
    TableDetail {
        name: name.to_string(),
        columns,
        ..Default::default()
    }
}

fn script(
    target: &str,
    enforcement: ScriptEnforcement,
    dependencies: Vec<ScriptDependency>,
) -> TableScript {
    TableScript {
        id: 7,
        applies_after_id: 0,
        target_column: target.to_string(),
        target_column_type: FieldType::Money,
        script: "(* price quantity)".to_string(),
        description: "Line total".to_string(),
        display_equation: String::new(),
        dependencies,
        client_evaluable: true,
        enforcement,
    }
}

fn this_row(table: &str, column: &str) -> ScriptDependency {
    ScriptDependency {
        target_table: table.to_string(),
        link_column: String::new(),
        name_in_script: column.to_string(),
        kind: ScriptDependencyKind::ColumnAccess {
            column: column.to_string(),
        },
    }
}

fn through_link(link: &str, target: &str, column: &str) -> ScriptDependency {
    ScriptDependency {
        target_table: target.to_string(),
        link_column: link.to_string(),
        name_in_script: format!("{target}.{column}"),
        kind: ScriptDependencyKind::ColumnAccess {
            column: column.to_string(),
        },
    }
}

fn info<'a>(infos: &'a [ColumnInfo], name: &str) -> &'a ColumnInfo {
    infos
        .iter()
        .find(|info| info.name == name)
        .unwrap_or_else(|| panic!("no column {name}"))
}

/// An invoices table linking to customers, with a linked value, a
/// scripted total and a child reference.
fn invoices() -> (TableStructureResponse, Vec<TableDetail>) {
    let mut customer = structure_column("customer", "link(customers)");
    customer.data_type = "BIGINT".to_string();
    customer.link_mode = LinkMode::Copied as i32;
    let mut customer_name = structure_column("customer_name", "text");
    customer_name.read_only = true;
    let mut lines = structure_column("lines", "child_reference");
    lines.child_reference = Some(ChildReferenceDefinition {
        profile_name: "shop".to_string(),
        table_name: "invoice_lines".to_string(),
        link_column: "invoice".to_string(),
    });
    let mut status = structure_column("status", "text");
    status.read_only = true;
    let structure = TableStructureResponse {
        columns: vec![
            TableColumn {
                is_primary_key: true,
                ..structure_column("id", "")
            },
            structure_column("deleted", "boolean"),
            structure_column("price", "money"),
            structure_column("quantity", "int"),
            structure_column("total", "money"),
            customer,
            customer_name,
            lines,
            status,
            structure_column("note", "text"),
            structure_column("created_at", "instant"),
        ],
    };
    let mut name_definition = definition("customer_name", "text");
    name_definition.linked_value = Some(LinkedValueDefinition {
        link_column: "customer".to_string(),
        source_column: "name".to_string(),
        mode: LinkMode::Copied as i32,
        overridable: false,
    });
    let mut price = definition("price", "money");
    price.rounding = MoneyRounding::HalfUp as i32;
    let mut note = definition("note", "text");
    note.unique = true;
    let mut invoices = table(
        "invoices",
        vec![
            price,
            definition("quantity", "int"),
            definition("total", "money"),
            definition("customer", "link(customers)"),
            name_definition,
            note,
        ],
    );
    invoices.column_behaviors.insert(
        "quantity".to_string(),
        ColumnBehavior {
            required_by: vec!["price".to_string()],
            ..Default::default()
        },
    );
    let mut customers = table(
        "customers",
        vec![definition("name", "text"), definition("city", "text")],
    );
    customers.row_display_columns = vec!["name".to_string(), "city".to_string()];
    (structure, vec![invoices, customers])
}

fn total_script() -> TableScript {
    script(
        "total",
        ScriptEnforcement::Strict,
        vec![
            this_row("invoices", "price"),
            this_row("invoices", "quantity"),
        ],
    )
}

#[test]
fn classifies_every_origin() {
    let (structure, tables) = invoices();
    let infos =
        build_table_column_info("invoices", &structure, &tables, &[total_script()], &[]).unwrap();
    let origins: Vec<(&str, FieldOriginKind)> = infos
        .iter()
        .map(|info| (info.name.as_str(), info.origin))
        .collect();
    assert_eq!(
        origins,
        vec![
            ("price", FieldOriginKind::Plain),
            ("quantity", FieldOriginKind::Plain),
            ("total", FieldOriginKind::ScriptStrict),
            ("customer", FieldOriginKind::LinkCopied),
            ("__link_display_customer_1", FieldOriginKind::LinkedValue),
            ("customer_name", FieldOriginKind::LinkedValue),
            ("lines", FieldOriginKind::ChildReference),
            ("status", FieldOriginKind::ReadOnly),
            ("note", FieldOriginKind::Plain),
        ]
    );
    assert_eq!(
        info(&infos, "total").editability,
        FieldEditability::ReadOnly
    );
    assert_eq!(
        info(&infos, "total").filter_category,
        FieldFilterCategory::Formulas
    );
    assert_eq!(
        info(&infos, "customer").editability,
        FieldEditability::Editable
    );
    assert_eq!(
        info(&infos, "customer").link_target.as_deref(),
        Some("customers")
    );
    assert_eq!(
        info(&infos, "customer").link_mode,
        Some(ColumnLinkMode::Copied)
    );
    assert_eq!(
        info(&infos, "customer").filter_category,
        FieldFilterCategory::Links
    );
    assert_eq!(
        info(&infos, "customer_name").editability,
        FieldEditability::ReadOnly
    );
    assert_eq!(
        info(&infos, "lines").child_reference,
        Some(ChildReferenceInfo {
            profile: "shop".to_string(),
            table: "invoice_lines".to_string(),
            link_column: "invoice".to_string(),
        })
    );
    assert_eq!(
        info(&infos, "status").filter_category,
        FieldFilterCategory::System
    );
    assert!(info(&infos, "price").rounded);
    assert!(info(&infos, "note").unique);
    assert_eq!(info(&infos, "price").storage_type.as_deref(), Some("TEXT"));
}

#[test]
fn overridable_script_is_auto_editable() {
    let (structure, tables) = invoices();
    let scripts = [script(
        "total",
        ScriptEnforcement::Overridable,
        vec![this_row("invoices", "price")],
    )];
    let infos = build_table_column_info("invoices", &structure, &tables, &scripts, &[]).unwrap();
    let total = info(&infos, "total");
    assert_eq!(total.origin, FieldOriginKind::ScriptOverridable);
    assert_eq!(total.editability, FieldEditability::AutoEditable);
    assert!(total.script.as_ref().unwrap().overridable);
}

#[test]
fn overridable_copied_linked_value_is_auto_editable() {
    let (mut structure, mut tables) = invoices();
    let overridable = |tables: &mut Vec<TableDetail>| {
        let column = tables[0]
            .columns
            .iter_mut()
            .find(|column| column.name == "customer_name")
            .unwrap();
        column.linked_value.as_mut().unwrap().overridable = true;
    };
    overridable(&mut tables);
    // The server keeps the column read-only until it is writable.
    let infos = build_table_column_info("invoices", &structure, &tables, &[], &[]).unwrap();
    assert_eq!(info(&infos, "customer_name").editability, FieldEditability::ReadOnly);

    structure
        .columns
        .iter_mut()
        .find(|column| column.name == "customer_name")
        .unwrap()
        .read_only = false;
    let infos = build_table_column_info("invoices", &structure, &tables, &[], &[]).unwrap();
    let customer_name = info(&infos, "customer_name");
    assert_eq!(customer_name.origin, FieldOriginKind::LinkedValue);
    assert_eq!(customer_name.editability, FieldEditability::AutoEditable);
    assert!(customer_name.linked_value.as_ref().unwrap().overridable);

    // A plain COPIED value stays read-only even when the server lets it be written.
    let (_, tables) = invoices();
    let infos = build_table_column_info("invoices", &structure, &tables, &[], &[]).unwrap();
    assert_eq!(info(&infos, "customer_name").editability, FieldEditability::ReadOnly);
}

#[test]
fn ledger_and_fx_columns() {
    let mut stock = structure_column("stock", "int");
    stock.quantity_ledger = true;
    stock.read_only = true;
    let mut debit = structure_column("debit", "money");
    debit.read_only = true;
    debit.generated_from = "accounting".to_string();
    let mut account = structure_column("account", "link(ledger_accounts)");
    account.generated_from = "accounting".to_string();
    let mut rate = structure_column("rate", "numeric");
    rate.read_only = true;
    rate.generated_role = CompanionRole::Rate as i32;
    let mut currency = structure_column("currency", "currency");
    currency.currency_source_link = "customer".to_string();
    currency.currency_fill = common::proto::kompress::common::CurrencyFill::LockedToSource as i32;
    let mut paid = definition("paid", "boolean");
    paid.boolean_ledger = ProtoBooleanLedgerOperator::All as i32;
    let structure = TableStructureResponse {
        columns: vec![
            stock,
            debit,
            account,
            rate,
            currency,
            structure_column("paid", "boolean"),
        ],
    };
    let tables = [table("t", vec![paid])];
    let infos = build_table_column_info("t", &structure, &tables, &[], &[]).unwrap();
    assert_eq!(info(&infos, "stock").origin, FieldOriginKind::Ledger);
    assert!(info(&infos, "stock").quantity_ledger);
    assert_eq!(info(&infos, "debit").origin, FieldOriginKind::Ledger);
    assert_eq!(
        info(&infos, "debit").conversion_inputs,
        vec!["account".to_string()]
    );
    // An account number is no link.
    assert_eq!(info(&infos, "account").origin, FieldOriginKind::Plain);
    assert_eq!(info(&infos, "account").link_target, None);
    assert_eq!(info(&infos, "rate").origin, FieldOriginKind::Fx);
    assert_eq!(info(&infos, "currency").origin, FieldOriginKind::Fx);
    assert_eq!(
        info(&infos, "currency").editability,
        FieldEditability::ReadOnly
    );
    assert_eq!(info(&infos, "paid").origin, FieldOriginKind::Ledger);
    assert_eq!(
        info(&infos, "paid").boolean_ledger,
        Some(BooleanLedgerOperator::All)
    );
}

#[test]
fn money_currency_and_conversion_inputs() {
    let mut fixed = structure_column("fee", "money");
    fixed.currency = "EUR".to_string();
    let mut amount = structure_column("amount", "money");
    amount.currency_column = "currency".to_string();
    let mut currency = structure_column("currency", "currency");
    currency.currency_source_link = "supplier".to_string();
    currency.currency_fill = common::proto::kompress::common::CurrencyFill::DefaultFromSource as i32;
    let mut amount_definition = definition("amount", "money");
    amount_definition.conversion = Some(ConversionDefinition {
        column: "amount_eur".to_string(),
        rate_column: "Invoice".into(),
        ledger_postings: Vec::new(),
    });
    let mut invoice = definition("Invoice", "exchange_rate");
    invoice.exchange_rate = Some(ExchangeRateDefinition {
        target_currency: "EUR".to_string(),
        date_column: "issued".to_string(),
        source_currency_column: "currency".into(),
        ..Default::default()
    });
    let structure = TableStructureResponse {
        columns: vec![fixed, amount, currency],
    };
    let tables = [table("t", vec![amount_definition, invoice])];
    let infos = build_table_column_info("t", &structure, &tables, &[], &[]).unwrap();
    assert_eq!(info(&infos, "fee").fixed_currency.as_deref(), Some("EUR"));
    assert_eq!(info(&infos, "amount").fixed_currency, None);
    assert_eq!(
        info(&infos, "amount").conversion_inputs,
        vec![
            "issued".to_string(),
            "currency".to_string(),
            "supplier".to_string()
        ]
    );
    let currency = info(&infos, "currency");
    assert_eq!(currency.origin, FieldOriginKind::Fx);
    assert_eq!(currency.editability, FieldEditability::Editable);
}

#[test]
fn shared_rate_inputs_follow_control_aliases_and_the_selected_owner() {
    let mut vat = definition("VAT", "money");
    vat.conversion = Some(ConversionDefinition {
        rate_column: "Supplier".into(), ..Default::default()
    });
    let mut supplier = definition("Supplier", "exchange_rate");
    supplier.exchange_rate = Some(ExchangeRateDefinition {
        source_currency: "USD".into(), date_column: "Issued".into(), target_currency: "EUR".into(),
        ..Default::default()
    });
    let mut net = vat.clone();
    net.name = "Net".into();
    let mut mode = structure_column("Treatment", "exchange_rate_mode");
    mode.generated_from = "Supplier".into();
    mode.generated_role = CompanionRole::RateMode as i32;
    let mut rate_date = structure_column("Publication", "date");
    rate_date.generated_from = "Supplier".into();
    rate_date.generated_role = CompanionRole::RateDate as i32;
    let mut saved = structure_column("Saved", "link(custom_rates)");
    saved.generated_from = "Supplier".into();
    saved.generated_role = CompanionRole::Rate as i32;
    let structure = TableStructureResponse {
        columns: vec![structure_column("VAT", "money"), structure_column("Net", "money"),
                      structure_column("Supplier", "exchange_rate"), mode, rate_date, saved],
    };
    let mut tables = [table("t", vec![vat, net, supplier])];
    let infos = build_table_column_info("t", &structure, &tables, &[], &[]).unwrap();
    assert_eq!(info(&infos, "Supplier").editability, FieldEditability::ReadOnly);
    assert_eq!(info(&infos, "Supplier").link_target, None);
    for name in ["Net", "VAT", "Supplier"] {
        assert_eq!(info(&infos, name).conversion_inputs, ["Issued", "Treatment", "Publication"]);
    }
    tables[0].owner_link_column = Some("Invoice".into());
    let rate = tables[0].columns[2].exchange_rate.as_mut().unwrap();
    rate.date_column.clear();
    rate.owner_rate_column = "Header rate".into();
    let infos = build_table_column_info("t", &structure, &tables, &[], &[]).unwrap();
    assert_eq!(info(&infos, "VAT").conversion_inputs, ["Invoice"]);
}

#[test]
fn link_display_columns_and_coupled_values() {
    let (structure, tables) = invoices();
    let infos = build_table_column_info("invoices", &structure, &tables, &[], &[]).unwrap();
    assert_eq!(
        info(&infos, "customer").coupled_linked_columns,
        vec!["customer_name".to_string()]
    );
    assert!(info(&infos, "price").coupled_linked_columns.is_empty());
    let display = info(&infos, "__link_display_customer_1");
    assert_eq!(display.storage_type, None);
    assert_eq!(display.declared_type, FieldType::Text);
    assert_eq!(display.editability, FieldEditability::ReadOnly);
    assert_eq!(
        display.linked_value,
        Some(LinkedValueSource {
            link_column: "customer".to_string(),
            source_column: "city".to_string(),
            source_table: Some("customers".to_string()),
            mode: None,
            overridable: false,
            source_script: None,
        })
    );
    assert_eq!(
        info(&infos, "customer_name").linked_value,
        Some(LinkedValueSource {
            link_column: "customer".to_string(),
            source_column: "name".to_string(),
            source_table: Some("customers".to_string()),
            mode: Some(ColumnLinkMode::Copied),
            overridable: false,
            source_script: None,
        })
    );
}

#[test]
fn link_display_keys_round_trip() {
    assert_eq!(
        link_display_key("Customer_Link", 2),
        "__link_display_Customer_Link_2"
    );
    assert_eq!(
        parse_link_display_key("__link_display_Customer_Link_2"),
        Some(("Customer_Link", 2))
    );
    assert_eq!(parse_link_display_key("__link_display__2"), None);
    assert_eq!(parse_link_display_key("customer_2"), None);
    assert_eq!(parse_link_display_key("__link_display_customer_x"), None);
}

#[test]
fn script_inputs_and_used_by() {
    let (structure, tables) = invoices();
    let aggregate = ScriptDependency {
        target_table: "invoice_lines".to_string(),
        link_column: String::new(),
        name_in_script: "lines".to_string(),
        kind: ScriptDependencyKind::RelatedAggregate {
            operation: AggregateOperation::CountRows,
            column: None,
            via_table: "invoice_lines".to_string(),
        },
    };
    let effect = ScriptDependency {
        target_table: "stock".to_string(),
        link_column: "customer".to_string(),
        name_in_script: "stock.qty".to_string(),
        kind: ScriptDependencyKind::LedgerEffect {
            operation: LedgerEffectOperation::Subtract,
            column: "qty".to_string(),
        },
    };
    let scripts = [
        total_script(),
        script(
            "note",
            ScriptEnforcement::Strict,
            vec![
                this_row("invoices", "total"),
                through_link("customer", "customers", "city"),
                aggregate,
                effect,
            ],
        ),
        script(
            "status",
            ScriptEnforcement::Strict,
            vec![this_row("invoices", "price")],
        ),
    ];
    let infos = build_table_column_info("invoices", &structure, &tables, &scripts, &[]).unwrap();
    assert_eq!(
        info(&infos, "price").used_by,
        vec!["total".to_string(), "status".to_string()]
    );
    assert_eq!(info(&infos, "total").used_by, vec!["note".to_string()]);
    assert_eq!(info(&infos, "customer").used_by, vec!["note".to_string()]);
    assert!(info(&infos, "note").used_by.is_empty());
    let note = info(&infos, "note").script.as_ref().unwrap();
    assert_eq!(
        note.inputs,
        vec![
            ScriptInputKind::ThisRow {
                column: "total".to_string(),
                source_script: Some(SourceScriptInfo {
                    table: "invoices".to_string(),
                    column: "total".to_string(),
                    script: "(* price quantity)".to_string(),
                    readable_formula: "price × quantity".to_string(),
                    formula_preview: "price × quantity".to_string(),
                    description: "Line total".to_string(),
                }),
                source_ledger: Vec::new(),
            },
            ScriptInputKind::LinkedColumn {
                link_column: "customer".to_string(),
                target_table: "customers".to_string(),
                column: "city".to_string(),
                source_script: None,
                source_ledger: Vec::new(),
            },
            ScriptInputKind::RelatedAggregate {
                operation: AggregateOperation::CountRows,
                via_table: "invoice_lines".to_string(),
                column: None,
            },
            ScriptInputKind::QuantityEffect {
                operation: LedgerEffectOperation::Subtract,
                target_table: "stock".to_string(),
                column: "qty".to_string(),
            },
        ]
    );
    let total = info(&infos, "total").script.as_ref().unwrap();
    assert_eq!(total.id, 7);
    assert_eq!(total.readable_formula, "price × quantity");
    assert_eq!(total.formula_preview, "price × quantity");
    assert!(total.client_evaluable);
    assert!(!total.overridable);
}

#[test]
fn stored_display_equation_replaces_the_script_reading() {
    let mut total = total_script();
    total.display_equation = "  price × quantity × (1 + VAT)  ".to_string();
    let info = column_script_info(&total, "invoices", &[], &[]);
    assert_eq!(info.readable_formula, "price × quantity × (1 + VAT)");
    assert_eq!(info.formula_preview, "price × quantity × (1 + VAT)");

    total.display_equation = "x".repeat(65);
    let info = column_script_info(&total, "invoices", &[], &[]);
    assert_eq!(info.readable_formula, "x".repeat(65));
    assert_eq!(info.formula_preview, "");
}

#[test]
fn linked_target_formulas_attach_to_links_linked_values_and_inputs() {
    let (structure, mut tables) = invoices();
    tables[1].scripts = vec![
        ScriptInfo {
            script_id: 10,
            target_column: "name".to_string(),
            target_column_type: "text".to_string(),
            script: r#"(+ (steel_get_column "first") (steel_get_column "last"))"#
                .to_string(),
            description: "Full customer name".to_string(),
            display_equation: "First + Last (custom)".to_string(),
        },
        ScriptInfo {
            script_id: 11,
            target_column: "city".to_string(),
            target_column_type: "text".to_string(),
            script: r#"(decimal-mul (steel_get_column "rate") 2)"#.to_string(),
            description: String::new(),
            display_equation: String::new(),
        },
    ];
    let scripts = [script(
        "note",
        ScriptEnforcement::Strict,
        vec![through_link("customer", "customers", "city")],
    )];
    let infos = build_table_column_info("invoices", &structure, &tables, &scripts, &[]).unwrap();

    let expected_name_script = SourceScriptInfo {
        table: "customers".to_string(),
        column: "name".to_string(),
        script: tables[1].scripts[0].script.clone(),
        readable_formula: "First + Last (custom)".to_string(),
        formula_preview: "First + Last (custom)".to_string(),
        description: "Full customer name".to_string(),
    };
    let expected_city_script = SourceScriptInfo {
        table: "customers".to_string(),
        column: "city".to_string(),
        script: tables[1].scripts[1].script.clone(),
        readable_formula: "rate × 2".to_string(),
        formula_preview: "rate × 2".to_string(),
        description: String::new(),
    };

    assert_eq!(
        info(&infos, "customer").link_display_script.as_ref(),
        Some(&expected_name_script)
    );
    assert_eq!(
        info(&infos, "customer_name")
            .linked_value
            .as_ref()
            .and_then(|v| v.source_script.as_ref()),
        Some(&expected_name_script)
    );
    assert_eq!(
        info(&infos, "__link_display_customer_1")
            .linked_value
            .as_ref()
            .and_then(|v| v.source_script.as_ref()),
        Some(&expected_city_script)
    );
    assert_eq!(
        info(&infos, "note").script.as_ref().unwrap().inputs,
        vec![ScriptInputKind::LinkedColumn {
            link_column: "customer".to_string(),
            target_table: "customers".to_string(),
            column: "city".to_string(),
            source_script: Some(expected_city_script),
            source_ledger: Vec::new(),
        }]
    );
}

#[test]
fn validation_rules() {
    let (structure, tables) = invoices();
    let validations = [
        FieldValidation {
            data_key: "note".to_string(),
            required: true,
            limits: Some(CharacterLimits {
                min: 2,
                max: 10,
                ..Default::default()
            }),
            pattern: Some(PatternRules {
                rules: vec![PatternRule::default()],
                description: None,
            }),
            allowed_values: Some(AllowedValues {
                values: vec!["a".to_string(), "b".to_string()],
                ..Default::default()
            }),
            mask: Some(DisplayMask {
                pattern: "##-##".to_string(),
                ..Default::default()
            }),
            external_validation_enabled: true,
            ..Default::default()
        },
        FieldValidation {
            data_key: "price".to_string(),
            locked: true,
            ..Default::default()
        },
    ];
    let infos =
        build_table_column_info("invoices", &structure, &tables, &[], &validations).unwrap();
    let note = info(&infos, "note").validation.as_ref().unwrap();
    assert!(note.required && note.is_validated());
    assert_eq!((note.min_length, note.max_length), (Some(2), Some(10)));
    assert!(note.has_pattern);
    assert_eq!(note.pattern_description, None);
    assert_eq!(note.allowed_values, vec!["a".to_string(), "b".to_string()]);
    assert_eq!(note.mask_pattern.as_deref(), Some("##-##"));
    assert!(note.external_validation);

    let price = info(&infos, "price");
    assert!(price.validation.as_ref().unwrap().locked);
    assert!(!price.validation.as_ref().unwrap().is_validated());
    assert_eq!(price.editability, FieldEditability::Locked);

    let quantity = info(&infos, "quantity").validation.as_ref().unwrap();
    assert_eq!(quantity.required_by, vec!["price".to_string()]);
    assert!(!quantity.required);
    assert_eq!(info(&infos, "total").validation, None);
}

#[test]
fn carry_rules_for_new_rows_of_this_table() {
    let (structure, mut tables) = invoices();
    let rules = CarryRules {
        defaults: vec![
            CarryTransfer {
                destination: CarryDestination::This,
                fields: BTreeMap::from([
                    (
                        "price".to_string(),
                        CarryRule::Copy {
                            source: "price".to_string(),
                        },
                    ),
                    (
                        "quantity".to_string(),
                        CarryRule::Increment {
                            source: "note".to_string(),
                        },
                    ),
                    ("note".to_string(), CarryRule::Sticky),
                    ("status".to_string(), CarryRule::Clear),
                ]),
            },
            CarryTransfer {
                destination: CarryDestination::Parent {
                    link_column: "customer".to_string(),
                },
                fields: BTreeMap::from([("total".to_string(), CarryRule::Today)]),
            },
        ],
        mine: None,
    };
    tables[0].carry_rules = Some(carry_proto::CarryRules::from(&rules));
    let infos = build_table_column_info("invoices", &structure, &tables, &[], &[]).unwrap();
    assert_eq!(
        info(&infos, "price").carry,
        Some(ColumnCarryRule::Copy {
            source_column: None
        })
    );
    assert_eq!(
        info(&infos, "quantity").carry,
        Some(ColumnCarryRule::Increment {
            source_column: Some("note".to_string())
        })
    );
    assert_eq!(info(&infos, "note").carry, Some(ColumnCarryRule::Sticky));
    assert_eq!(info(&infos, "status").carry, Some(ColumnCarryRule::Clear));
    assert_eq!(info(&infos, "total").carry, None);
}

#[test]
fn rejects_unknown_proto_values() {
    let (mut structure, tables) = invoices();
    let customer = structure
        .columns
        .iter_mut()
        .find(|column| column.name == "customer")
        .unwrap();
    customer.link_mode = 99;
    assert!(build_table_column_info("invoices", &structure, &tables, &[], &[]).is_err());
    assert!(BooleanLedgerOperator::from_proto(99).is_err());
    assert_eq!(BooleanLedgerOperator::from_proto(0).unwrap(), None);
    assert!(ColumnLinkMode::from_proto(5).is_err());
}

#[test]
fn filter_categories() {
    use FieldFilterCategory as C;
    use FieldOriginKind as O;
    let expected = [
        (O::Plain, C::Editable),
        (O::LinkLookup, C::Links),
        (O::LinkCopied, C::Links),
        (O::LinkedValue, C::Links),
        (O::ScriptStrict, C::Formulas),
        (O::ScriptOverridable, C::Formulas),
        (O::ChildReference, C::System),
        (O::Ledger, C::System),
        (O::Fx, C::System),
        (O::ReadOnly, C::System),
    ];
    for (origin, category) in expected {
        assert_eq!(origin.filter_category(), category);
    }
}

#[test]
fn serde_round_trip() {
    let (structure, tables) = invoices();
    let infos =
        build_table_column_info("invoices", &structure, &tables, &[total_script()], &[]).unwrap();
    let json = serde_json::to_string(&infos).unwrap();
    let back: Vec<ColumnInfo> = serde_json::from_str(&json).unwrap();
    assert_eq!(back, infos);
    let value = serde_json::to_value(info(&infos, "customer")).unwrap();
    assert_eq!(value["origin"], "link_copied");
    assert_eq!(value["declared_type"], "link(customers)");
    let input = serde_json::to_value(ScriptInputKind::ThisRow {
        column: "a".to_string(),
        source_script: None,
        source_ledger: Vec::new(),
    })
    .unwrap();
    assert_eq!(
        input,
        serde_json::json!({ "kind": "this_row", "column": "a", "source_script": null, "source_ledger": [] })
    );
    let carry = serde_json::to_value(ColumnCarryRule::Copy {
        source_column: None,
    })
    .unwrap();
    assert_eq!(
        carry,
        serde_json::json!({ "rule": "copy", "source_column": null })
    );
}

#[test]
fn ledger_sources_targets_and_formula_ledger_inputs() {
    let mut hodnota = definition("Hodnota", "money");
    hodnota.quantity_ledger = true;
    let mut prijem_hodnota = definition("Prijem_hodnota", "money");
    prijem_hodnota.quantity_ledger = true;
    let card_table = table(
        "Skladova_karta",
        vec![
            hodnota,
            prijem_hodnota,
            definition("Nakupna_cena", "money"),
        ],
    );

    let mut prijem_spolu = definition("Spolu", "money");
    prijem_spolu.ledger_postings = vec![
        LedgerPostingDefinition {
            link_column: "Karta".to_string(),
            target_column: "Hodnota".to_string(),
            date_column: String::new(),
            direction: LedgerPostingDirection::Add as i32,
        },
        LedgerPostingDefinition {
            link_column: "Karta".to_string(),
            target_column: "Prijem_hodnota".to_string(),
            date_column: String::new(),
            direction: LedgerPostingDirection::Add as i32,
        },
    ];
    let mut prijem_table = table(
        "Prijem",
        vec![
            definition("Karta", "link(Skladova_karta)"),
            definition("Cena", "money"),
            definition("Pocet_MJ", "numeric"),
            prijem_spolu,
        ],
    );
    prijem_table.scripts.push(ScriptInfo {
        script_id: 10,
        target_column: "Spolu".to_string(),
        target_column_type: "money".to_string(),
        script: r#"(money-mul (steel_get_column "Cena") (steel_get_column "Pocet_MJ"))"#
            .to_string(),
        description: "Hodnota príjmu".to_string(),
        display_equation: String::new(),
    });

    let mut vydaj_spolu = definition("Spolu", "money");
    vydaj_spolu.ledger_postings = vec![LedgerPostingDefinition {
        link_column: "Karta".to_string(),
        target_column: "Hodnota".to_string(),
        date_column: String::new(),
        direction: LedgerPostingDirection::Subtract as i32,
    }];
    let vydaj_table = table(
        "Vydaj",
        vec![definition("Karta", "link(Skladova_karta)"), vydaj_spolu],
    );

    let mut projected_link = definition("Karta_proj", "link(Skladova_karta)");
    projected_link.field_type = String::new();
    projected_link.linked_value = Some(LinkedValueDefinition {
        link_column: "Prijem_ref".to_string(),
        source_column: "Karta".to_string(),
        mode: LinkMode::Copied as i32,
        overridable: false,
    });
    let mut oprava_suma = definition("Suma", "money");
    oprava_suma.ledger_postings = vec![LedgerPostingDefinition {
        link_column: "Karta_proj".to_string(),
        target_column: "Hodnota".to_string(),
        date_column: String::new(),
        direction: LedgerPostingDirection::Add as i32,
    }];
    let oprava_table = table(
        "Oprava",
        vec![
            definition("Prijem_ref", "link(Prijem)"),
            projected_link,
            oprava_suma,
        ],
    );

    let tables = vec![card_table, prijem_table, vydaj_table, oprava_table];

    let mut hodnota_col = structure_column("Hodnota", "money");
    hodnota_col.quantity_ledger = true;
    hodnota_col.read_only = true;
    let mut prijem_hodnota_col = structure_column("Prijem_hodnota", "money");
    prijem_hodnota_col.quantity_ledger = true;
    prijem_hodnota_col.read_only = true;
    let card_structure = TableStructureResponse {
        columns: vec![
            hodnota_col,
            prijem_hodnota_col,
            structure_column("Nakupna_cena", "money"),
        ],
        ..Default::default()
    };
    let avg_script = TableScript {
        id: 20,
        applies_after_id: 0,
        target_column: "Nakupna_cena".to_string(),
        target_column_type: FieldType::Money,
        script: r#"(steel_get_column "Prijem_hodnota")"#.to_string(),
        description: String::new(),
        display_equation: String::new(),
        dependencies: vec![this_row("Skladova_karta", "Prijem_hodnota")],
        client_evaluable: true,
        enforcement: ScriptEnforcement::Strict,
    };

    let card_infos = build_table_column_info(
        "Skladova_karta",
        &card_structure,
        &tables,
        &[avg_script],
        &[],
    )
    .unwrap();

    let hodnota_info = info(&card_infos, "Hodnota");
    assert_eq!(hodnota_info.ledger_sources.len(), 3);
    assert_eq!(hodnota_info.ledger_sources[0].operation, LedgerEffectOperation::Add);
    assert_eq!(hodnota_info.ledger_sources[0].table, "Prijem");
    assert_eq!(hodnota_info.ledger_sources[0].column, "Spolu");
    assert_eq!(hodnota_info.ledger_sources[0].link_column, "Karta");
    assert_eq!(
        hodnota_info.ledger_sources[0]
            .source_script
            .as_ref()
            .map(|s| s.readable_formula.as_str()),
        Some("Cena × Pocet_MJ")
    );
    assert_eq!(hodnota_info.ledger_sources[1].operation, LedgerEffectOperation::Subtract);
    assert_eq!(hodnota_info.ledger_sources[1].table, "Vydaj");
    assert_eq!(hodnota_info.ledger_sources[1].column, "Spolu");
    assert_eq!(hodnota_info.ledger_sources[2].operation, LedgerEffectOperation::Add);
    assert_eq!(hodnota_info.ledger_sources[2].table, "Oprava");
    assert_eq!(hodnota_info.ledger_sources[2].link_column, "Karta_proj");

    let nakupna_inputs = &info(&card_infos, "Nakupna_cena").script.as_ref().unwrap().inputs;
    match &nakupna_inputs[0] {
        ScriptInputKind::ThisRow {
            column,
            source_ledger,
            ..
        } => {
            assert_eq!(column, "Prijem_hodnota");
            assert_eq!(source_ledger.len(), 1);
            assert_eq!(source_ledger[0].table, "Prijem");
            assert_eq!(source_ledger[0].column, "Spolu");
        }
        other => panic!("unexpected input: {other:?}"),
    }

    let prijem_structure = TableStructureResponse {
        columns: vec![
            structure_column("Karta", "link(Skladova_karta)"),
            structure_column("Spolu", "money"),
        ],
        ..Default::default()
    };
    let prijem_infos =
        build_table_column_info("Prijem", &prijem_structure, &tables, &[], &[]).unwrap();
    assert_eq!(
        info(&prijem_infos, "Spolu").ledger_targets,
        vec![
            LedgerTargetInfo {
                operation: LedgerEffectOperation::Add,
                target_table: "Skladova_karta".to_string(),
                target_column: "Hodnota".to_string(),
                link_column: "Karta".to_string(),
                date_column: None,
            },
            LedgerTargetInfo {
                operation: LedgerEffectOperation::Add,
                target_table: "Skladova_karta".to_string(),
                target_column: "Prijem_hodnota".to_string(),
                link_column: "Karta".to_string(),
                date_column: None,
            },
        ]
    );
}

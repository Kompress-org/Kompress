use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result, bail};
use common::account_number::is_account_number_column;
use common::blueprint::{LedgerPostingDirection, ScriptEnforcement};
use common::carry::{CarryDestination, CarryRules};
use common::field_type::{AccountingField, ExchangeRatesField, FieldType};
use common::money_layout::is_editable_currency;
use common::proto::kompress::table_definition::{
    ChildReferenceDefinition, ColumnDefinition, LedgerPostingDefinition, MoneyRounding, TableDetail,
};
use common::proto::kompress::table_structure::{CompanionRole, TableColumn, TableStructureResponse};
use common::proto::kompress::table_validation::FieldValidation;
use common::script_operations::LedgerEffectOperation;
use common::steel::formula::{
    formula_preview, preview_equation, readable_formula, script_ledger_effects,
};
use common::system_column::{LEADING_SYSTEM_COLUMNS, TRAILING_SYSTEM_COLUMNS};

use crate::scripts::{ScriptDependency, ScriptDependencyKind, TableScript};

use super::model::{
    BooleanLedgerOperator, ChildReferenceInfo, ColumnCarryRule, ColumnInfo, ColumnLinkMode,
    ColumnScriptInfo, ColumnValidationRules, FieldEditability, FieldOriginKind, LedgerSourceInfo,
    LedgerTargetInfo, LinkedValueSource, ScriptInputKind, SourceScriptInfo,
};

const LINK_DISPLAY_PREFIX: &str = "__link_display_";
const ACCOUNTING_GROUP: &str = "accounting";

/// The data key of a link's extra row display column: the `position`-th
/// display column of the table `link_column` points at.
pub fn link_display_key(link_column: &str, position: usize) -> String {
    format!("{LINK_DISPLAY_PREFIX}{link_column}_{position}")
}

/// The link column and position a [`link_display_key`] was made from.
pub fn parse_link_display_key(key: &str) -> Option<(&str, usize)> {
    let (link_column, position) = key.strip_prefix(LINK_DISPLAY_PREFIX)?.rsplit_once('_')?;
    if link_column.is_empty() {
        return None;
    }
    Some((link_column, position.parse().ok()?))
}

/// Whether `script`, calculated on `table`, reads `column` of the same row,
/// either directly or through it as a link.
pub fn script_reads_column(script: &TableScript, table: &str, column: &str) -> bool {
    script.dependencies.iter().any(|dep| match &dep.kind {
        ScriptDependencyKind::ColumnAccess { column: read }
            if dep.target_table == table && dep.link_column.is_empty() =>
        {
            read == column
        }
        ScriptDependencyKind::ColumnAccess { .. } | ScriptDependencyKind::LedgerEffect { .. } => {
            dep.link_column == column
        }
        ScriptDependencyKind::RelatedAggregate { .. } => false,
    })
}

/// The columns whose scripts on `table` read `column`, in script order.
pub fn downstream_script_targets(
    column: &str,
    table: &str,
    scripts: &[TableScript],
) -> Vec<String> {
    let mut targets = Vec::new();
    push_unique(
        &mut targets,
        scripts
            .iter()
            .filter(|script| {
                script.target_column != column && script_reads_column(script, table, column)
            })
            .map(|script| script.target_column.clone()),
    );
    targets
}

fn formula_pair(display_equation: &str, script: &str) -> (String, String) {
    let equation = display_equation.trim();
    if equation.is_empty() {
        (readable_formula(script), formula_preview(script))
    } else {
        (equation.to_string(), preview_equation(equation))
    }
}

fn source_script_info(
    tables: &[TableDetail],
    target_table: &str,
    target_column: &str,
) -> Option<SourceScriptInfo> {
    let table = tables.iter().find(|table| table.name == target_table)?;
    let script = table
        .scripts
        .iter()
        .find(|script| script.target_column == target_column)?;
    let (readable, preview) = formula_pair(&script.display_equation, &script.script);
    Some(SourceScriptInfo {
        table: target_table.to_string(),
        column: target_column.to_string(),
        readable_formula: readable,
        formula_preview: preview,
        script: script.script.clone(),
        description: script.description.clone(),
    })
}

fn same_table_source_script(
    table_name: &str,
    target_column: &str,
    owner_column: &str,
    scripts: &[TableScript],
) -> Option<SourceScriptInfo> {
    if target_column == owner_column {
        return None;
    }
    let script = scripts
        .iter()
        .find(|script| script.target_column == target_column)?;
    let (readable, preview) = formula_pair(&script.display_equation, &script.script);
    Some(SourceScriptInfo {
        table: table_name.to_string(),
        column: target_column.to_string(),
        readable_formula: readable,
        formula_preview: preview,
        script: script.script.clone(),
        description: script.description.clone(),
    })
}

fn link_display_script(tables: &[TableDetail], target_table: &str) -> Option<SourceScriptInfo> {
    let table = tables.iter().find(|table| table.name == target_table)?;
    let primary_display = table.row_display_columns.first()?;
    source_script_info(tables, target_table, primary_display)
}

/// Resolves which table `link_column` on `table_name` points at, following
/// projected `linked_value` links as well as direct `link(...)` columns.
fn resolve_link_target(
    tables: &[TableDetail],
    table_name: &str,
    link_column: &str,
) -> Option<String> {
    let mut visited = HashSet::new();
    resolve_link_target_inner(tables, table_name, link_column, &mut visited)
}

fn resolve_link_target_inner(
    tables: &[TableDetail],
    table_name: &str,
    column_name: &str,
    visited: &mut HashSet<(String, String)>,
) -> Option<String> {
    if !visited.insert((table_name.to_string(), column_name.to_string())) {
        return None;
    }
    let table = tables.iter().find(|table| table.name == table_name)?;
    let column = table.columns.iter().find(|col| col.name == column_name)?;
    let generated_from = table
        .column_behaviors
        .get(column_name)
        .map(|behavior| behavior.generated_from.as_str())
        .unwrap_or_default();
    if let Ok(field_type) = FieldType::parse(&column.field_type)
        && !is_account_number_column(&field_type, generated_from)
        && let Some(target) = field_type.link_target()
    {
        return Some(target.to_string());
    }
    let linked = column.linked_value.as_ref()?;
    let next_table =
        resolve_link_target_inner(tables, table_name, &linked.link_column, visited)?;
    resolve_link_target_inner(tables, &next_table, &linked.source_column, visited)
}

fn posting_operation(
    source_column: &ColumnDefinition,
    posting: &LedgerPostingDefinition,
) -> LedgerEffectOperation {
    match FieldType::parse(&source_column.field_type) {
        Ok(FieldType::Boolean) => LedgerEffectOperation::Boolean,
        Ok(FieldType::Text) => LedgerEffectOperation::Enum,
        _ => match LedgerPostingDirection::from_proto(posting.direction) {
            Ok(LedgerPostingDirection::Subtract) => LedgerEffectOperation::Subtract,
            _ => LedgerEffectOperation::Add,
        },
    }
}

fn push_ledger_source(into: &mut Vec<LedgerSourceInfo>, entry: LedgerSourceInfo) {
    let duplicate = into.iter().any(|existing| {
        existing.operation == entry.operation
            && existing.table == entry.table
            && existing.column == entry.column
            && existing.link_column == entry.link_column
    });
    if !duplicate {
        into.push(entry);
    }
}

/// Every column or script on any table in `tables` that posts into
/// `target_table.target_column`.
fn ledger_sources(
    tables: &[TableDetail],
    target_table: &str,
    target_column: &str,
) -> Vec<LedgerSourceInfo> {
    let mut sources = Vec::new();
    for table in tables {
        for column in &table.columns {
            for posting in &column.ledger_postings {
                if posting.target_column != target_column {
                    continue;
                }
                let Some(resolved) = resolve_link_target(tables, &table.name, &posting.link_column)
                else {
                    continue;
                };
                if resolved != target_table {
                    continue;
                }
                push_ledger_source(
                    &mut sources,
                    LedgerSourceInfo {
                        operation: posting_operation(column, posting),
                        table: table.name.clone(),
                        column: column.name.clone(),
                        link_column: posting.link_column.clone(),
                        date_column: (!posting.date_column.is_empty())
                            .then(|| posting.date_column.clone()),
                        source_script: source_script_info(tables, &table.name, &column.name),
                    },
                );
            }
        }
        for script in &table.scripts {
            for effect in script_ledger_effects(&script.script) {
                if effect.target_column != target_column {
                    continue;
                }
                let resolved = resolve_link_target(tables, &table.name, &effect.link_column)
                    .or_else(|| {
                        (effect.link_column == target_table).then(|| target_table.to_string())
                    });
                if resolved.as_deref() != Some(target_table) {
                    continue;
                }
                push_ledger_source(
                    &mut sources,
                    LedgerSourceInfo {
                        operation: effect.operation,
                        table: table.name.clone(),
                        column: script.target_column.clone(),
                        link_column: effect.link_column,
                        date_column: None,
                        source_script: source_script_info(tables, &table.name, &script.target_column),
                    },
                );
            }
        }
    }
    sources
}

fn push_ledger_target(into: &mut Vec<LedgerTargetInfo>, entry: LedgerTargetInfo) {
    let duplicate = into.iter().any(|existing| {
        existing.operation == entry.operation
            && existing.target_table == entry.target_table
            && existing.target_column == entry.target_column
            && existing.link_column == entry.link_column
    });
    if !duplicate {
        into.push(entry);
    }
}

/// Every ledger column on another table that `source_column` (or its script)
/// posts into.
fn ledger_targets(
    tables: &[TableDetail],
    source_table: &str,
    definition: Option<&ColumnDefinition>,
    table_script: Option<&TableScript>,
) -> Vec<LedgerTargetInfo> {
    let mut targets = Vec::new();
    if let Some(column) = definition {
        for posting in &column.ledger_postings {
            let Some(target_table) =
                resolve_link_target(tables, source_table, &posting.link_column)
            else {
                continue;
            };
            push_ledger_target(
                &mut targets,
                LedgerTargetInfo {
                    operation: posting_operation(column, posting),
                    target_table,
                    target_column: posting.target_column.clone(),
                    link_column: posting.link_column.clone(),
                    date_column: (!posting.date_column.is_empty())
                        .then(|| posting.date_column.clone()),
                },
            );
        }
    }
    if let Some(script) = table_script {
        for dep in &script.dependencies {
            if let ScriptDependencyKind::LedgerEffect { operation, column } = &dep.kind {
                push_ledger_target(
                    &mut targets,
                    LedgerTargetInfo {
                        operation: *operation,
                        target_table: dep.target_table.clone(),
                        target_column: column.clone(),
                        link_column: dep.link_column.clone(),
                        date_column: None,
                    },
                );
            }
        }
    }
    targets
}

fn script_input(
    dep: &ScriptDependency,
    table_name: &str,
    owner_column: &str,
    tables: &[TableDetail],
    scripts: &[TableScript],
) -> ScriptInputKind {
    match &dep.kind {
        ScriptDependencyKind::ColumnAccess { column } if dep.link_column.is_empty() => {
            ScriptInputKind::ThisRow {
                column: column.clone(),
                source_script: same_table_source_script(table_name, column, owner_column, scripts),
                source_ledger: ledger_sources(tables, table_name, column),
            }
        }
        ScriptDependencyKind::ColumnAccess { column } => ScriptInputKind::LinkedColumn {
            link_column: dep.link_column.clone(),
            target_table: dep.target_table.clone(),
            column: column.clone(),
            source_script: source_script_info(tables, &dep.target_table, column),
            source_ledger: ledger_sources(tables, &dep.target_table, column),
        },
        ScriptDependencyKind::RelatedAggregate {
            operation,
            column,
            via_table,
        } => ScriptInputKind::RelatedAggregate {
            operation: *operation,
            via_table: via_table.clone(),
            column: column.clone(),
        },
        ScriptDependencyKind::LedgerEffect { operation, column } => {
            ScriptInputKind::QuantityEffect {
                operation: *operation,
                target_table: dep.target_table.clone(),
                column: column.clone(),
            }
        }
    }
}

pub(super) fn column_script_info(
    script: &TableScript,
    table_name: &str,
    tables: &[TableDetail],
    scripts: &[TableScript],
) -> ColumnScriptInfo {
    // The equation stored with the script, or, for one stored without, the
    // script read as math here.
    let (readable, preview) = formula_pair(&script.display_equation, &script.script);
    ColumnScriptInfo {
        id: script.id,
        script: script.script.clone(),
        readable_formula: readable,
        formula_preview: preview,
        description: script.description.clone(),
        client_evaluable: script.client_evaluable,
        overridable: script.enforcement == ScriptEnforcement::Overridable,
        inputs: script
            .dependencies
            .iter()
            .map(|dep| script_input(dep, table_name, &script.target_column, tables, scripts))
            .collect(),
    }
}

fn is_fx_type(field_type: &FieldType) -> bool {
    use AccountingField as A;
    matches!(
        field_type,
        FieldType::Accounting(
            A::AccountCurrency
                | A::RevaluationMode
                | A::RevaluationAdjustment
                | A::RevaluationGain
                | A::RevaluationLoss
                | A::RevaluationPolicy
                | A::RevaluationSource
                | A::RevaluationPeriod
        ) | FieldType::ExchangeRates(ExchangeRatesField::RateMode)
    )
}

fn is_fx_role(role: i32) -> bool {
    matches!(
        CompanionRole::try_from(role),
        Ok(CompanionRole::Converted
            | CompanionRole::Conversion
            | CompanionRole::RateMode
            | CompanionRole::RateDate
            | CompanionRole::Rate)
    )
}

/// Follow the selector's actual origin, even after its controls have been renamed
/// or the client has reordered the amount columns.
pub fn rate_group_source<'a>(
    columns: &'a [TableColumn],
    definitions: &[ColumnDefinition],
    group: &str,
) -> Option<&'a str> {
    if group.is_empty() {
        return None;
    }
    columns.iter().find(|column| {
        column.generated_role == CompanionRole::RateMode as i32
            && definitions.iter().any(|source| {
                source.name == column.generated_from
                    && source.conversion.as_ref().is_some_and(|rate| rate.rate_group == group)
            })
    }).map(|column| column.generated_from.as_str())
}

fn is_system_column(name: &str) -> bool {
    LEADING_SYSTEM_COLUMNS
        .iter()
        .chain(TRAILING_SYSTEM_COLUMNS.iter())
        .any(|column| column.name == name)
}

pub(super) fn push_unique(into: &mut Vec<String>, items: impl IntoIterator<Item = String>) {
    for item in items {
        if !item.is_empty() && !into.contains(&item) {
            into.push(item);
        }
    }
}

fn child_reference_info(definition: &ChildReferenceDefinition) -> ChildReferenceInfo {
    ChildReferenceInfo {
        profile: definition.profile_name.clone(),
        table: definition.table_name.clone(),
        link_column: definition.link_column.clone(),
    }
}

/// The columns of `table_name` as clients show them on the record form and
/// grid: every column of `structure` but the system columns, each link
/// followed by its extra row display columns (see [`link_display_key`]).
///
/// `tables` are the profile's table definitions: the one named `table_name`
/// gives the declared types, linked values, behaviours and carry rules, and
/// link targets give their row display columns. `scripts` are this table's
/// scripts and `validations` its field validations; pass empty slices when a
/// client did not load them.
pub fn build_table_column_info(
    table_name: &str,
    structure: &TableStructureResponse,
    tables: &[TableDetail],
    scripts: &[TableScript],
    validations: &[FieldValidation],
) -> Result<Vec<ColumnInfo>> {
    let detail = tables.iter().find(|table| table.name == table_name);
    let definitions: HashMap<&str, &ColumnDefinition> = detail
        .into_iter()
        .flat_map(|table| table.columns.iter())
        .map(|column| (column.name.as_str(), column))
        .collect();
    let validations: HashMap<&str, &FieldValidation> = validations
        .iter()
        .map(|validation| (validation.data_key.as_str(), validation))
        .collect();
    let carry = match detail.and_then(|table| table.carry_rules.clone()) {
        Some(rules) => CarryRules::try_from(rules)
            .map_err(anyhow::Error::msg)
            .context("Invalid table carry rules")?,
        None => CarryRules::default(),
    };
    let carry_fields = carry
        .effective()
        .iter()
        .find(|transfer| transfer.destination == CarryDestination::This)
        .map(|transfer| &transfer.fields);

    let columns: Vec<&TableColumn> = structure
        .columns
        .iter()
        .filter(|column| !column.is_primary_key && !is_system_column(&column.name))
        .collect();
    let generated_from_of = |column: &TableColumn| -> String {
        if !column.generated_from.is_empty() {
            return column.generated_from.clone();
        }
        detail
            .and_then(|table| table.column_behaviors.get(&column.name))
            .map(|behavior| behavior.generated_from.clone())
            .unwrap_or_default()
    };
    let mut types: HashMap<&str, FieldType> = HashMap::new();
    for column in &columns {
        let spelling = definitions
            .get(column.name.as_str())
            .map(|definition| definition.field_type.as_str())
            .filter(|spelling| !spelling.is_empty())
            .unwrap_or(column.field_type.as_str());
        if spelling.is_empty() {
            bail!("Missing logical type for column '{}'", column.name);
        }
        let field_type = FieldType::parse(spelling)
            .with_context(|| format!("Invalid type for column '{}'", column.name))?;
        types.insert(column.name.as_str(), field_type);
    }
    let link_target_of = |name: &str| -> Option<String> {
        let column = columns.iter().find(|column| column.name == name)?;
        let field_type = types.get(name)?;
        if is_account_number_column(field_type, &generated_from_of(column)) {
            return None;
        }
        field_type.link_target().map(str::to_string)
    };
    let accounting_columns: Vec<String> = columns
        .iter()
        .filter(|column| generated_from_of(column) == ACCOUNTING_GROUP)
        .map(|column| column.name.clone())
        .collect();

    let mut infos = Vec::new();
    for column in &columns {
        let name = column.name.as_str();
        let declared_type = types[name].clone();
        let definition = definitions.get(name).copied();
        let behavior = detail.and_then(|table| table.column_behaviors.get(name));
        let generated_from = generated_from_of(column);
        let server_read_only =
            column.read_only || behavior.is_some_and(|behavior| behavior.read_only);

        let link_target = link_target_of(name);
        let link_mode = match link_target {
            Some(_) => Some(
                ColumnLinkMode::from_proto(column.link_mode)
                    .with_context(|| format!("Invalid link mode for column '{name}'"))?,
            ),
            None => None,
        };
        let linked_value =
            match definition.and_then(|definition| definition.linked_value.as_ref()) {
                Some(linked) => {
                    let source_table = link_target_of(&linked.link_column);
                    let source_script = source_table
                        .as_deref()
                        .and_then(|table| source_script_info(tables, table, &linked.source_column));
                    Some(LinkedValueSource {
                        link_column: linked.link_column.clone(),
                        source_column: linked.source_column.clone(),
                        source_table,
                        mode: Some(ColumnLinkMode::from_proto(linked.mode).with_context(|| {
                            format!("Invalid linked value mode for column '{name}'")
                        })?),
                        overridable: linked.overridable,
                        source_script,
                    })
                }
                None => None,
            };
        let child_reference = column
            .child_reference
            .as_ref()
            .or_else(|| definition.and_then(|definition| definition.child_reference.as_ref()))
            .map(child_reference_info);
        let table_script = scripts.iter().find(|script| script.target_column == name);
        let quantity_ledger = column.quantity_ledger
            || definition.is_some_and(|definition| definition.quantity_ledger);
        let boolean_ledger = match definition {
            Some(definition) => BooleanLedgerOperator::from_proto(definition.boolean_ledger)
                .with_context(|| format!("Invalid Boolean ledger for column '{name}'"))?,
            None => None,
        };
        let rounded = match definition {
            Some(definition) => {
                MoneyRounding::try_from(definition.rounding)
                    .map_err(|_| anyhow::anyhow!("Invalid rounding for column '{name}'"))?
                    == MoneyRounding::HalfUp
            }
            None => false,
        };
        let sourced_currency =
            declared_type.is_currency() && !column.currency_source_link.is_empty();

        let origin = if child_reference.is_some() || declared_type.is_child_reference() {
            FieldOriginKind::ChildReference
        } else if linked_value.is_some() {
            FieldOriginKind::LinkedValue
        } else if let Some(mode) = link_mode {
            match mode {
                ColumnLinkMode::Lookup => FieldOriginKind::LinkLookup,
                ColumnLinkMode::Copied => FieldOriginKind::LinkCopied,
            }
        } else if let Some(script) = table_script {
            match script.enforcement {
                ScriptEnforcement::Strict => FieldOriginKind::ScriptStrict,
                ScriptEnforcement::Overridable => FieldOriginKind::ScriptOverridable,
            }
        } else if quantity_ledger
            || boolean_ledger.is_some()
            || matches!(declared_type, FieldType::EnumLedger(_))
            || (server_read_only && generated_from == ACCOUNTING_GROUP)
        {
            FieldOriginKind::Ledger
        } else if sourced_currency
            || (server_read_only
                && (is_fx_role(column.generated_role) || is_fx_type(&declared_type)))
        {
            FieldOriginKind::Fx
        } else if server_read_only {
            FieldOriginKind::ReadOnly
        } else {
            FieldOriginKind::Plain
        };

        let validation = ColumnValidationRules::from_parts(
            validations.get(name).copied(),
            definition.is_some_and(|definition| definition.required)
                || detail.and_then(|table| table.owner_link_column.as_deref()) == Some(name),
            behavior
                .map(|behavior| behavior.required_by.as_slice())
                .unwrap_or_default(),
        );
        let overridable_linked_value = linked_value
            .as_ref()
            .is_some_and(|linked| linked.overridable);
        let read_only = server_read_only
            || matches!(
                origin,
                FieldOriginKind::ChildReference | FieldOriginKind::ScriptStrict
            )
            || (origin == FieldOriginKind::LinkedValue && !overridable_linked_value)
            || (declared_type.is_currency() && !is_editable_currency(column));
        let editability = if read_only {
            FieldEditability::ReadOnly
        } else if validation.as_ref().is_some_and(|rules| rules.locked) {
            FieldEditability::Locked
        } else if origin == FieldOriginKind::ScriptOverridable || overridable_linked_value {
            FieldEditability::AutoEditable
        } else {
            FieldEditability::Editable
        };

        let mut conversion_inputs = Vec::new();
        if let Some(conversion) = definition.and_then(|definition| definition.conversion.as_ref()) {
            if !conversion.inherit_owner_rate {
                push_unique(&mut conversion_inputs, [conversion.date_column.clone()]);
            }
            if let Some(table) = detail && !conversion.rate_group.is_empty() {
                if conversion.inherit_owner_rate {
                    push_unique(&mut conversion_inputs, table.owner_link_column.iter().cloned());
                } else if let Some(source) = rate_group_source(
                    &structure.columns, &table.columns, &conversion.rate_group,
                ) {
                    push_unique(&mut conversion_inputs, columns.iter().filter(|input| {
                        input.generated_from == source && matches!(
                            CompanionRole::try_from(input.generated_role),
                            Ok(CompanionRole::RateMode | CompanionRole::RateDate | CompanionRole::Rate)
                        )
                    }).map(|input| input.name.clone()));
                }
            }
        }
        push_unique(&mut conversion_inputs, [column.currency_column.clone()]);
        let currency_source = if column.currency_source_link.is_empty() {
            columns
                .iter()
                .find(|candidate| {
                    !column.currency_column.is_empty() && candidate.name == column.currency_column
                })
                .map(|candidate| candidate.currency_source_link.clone())
                .unwrap_or_default()
        } else {
            column.currency_source_link.clone()
        };
        push_unique(&mut conversion_inputs, [currency_source]);
        if generated_from == ACCOUNTING_GROUP {
            push_unique(
                &mut conversion_inputs,
                accounting_columns
                    .iter()
                    .filter(|other| other.as_str() != name)
                    .cloned(),
            );
        }

        infos.push(ColumnInfo {
            name: name.to_string(),
            declared_type,
            storage_type: Some(column.data_type.clone()),
            origin,
            filter_category: origin.filter_category(),
            editability,
            link_target: link_target.clone(),
            link_mode,
            link_display_script: link_target
                .as_deref()
                .and_then(|target| link_display_script(tables, target)),
            coupled_linked_columns: Vec::new(),
            linked_value,
            script: table_script
                .map(|script| column_script_info(script, table_name, tables, scripts)),
            used_by: downstream_script_targets(name, table_name, scripts),
            child_reference,
            unique: definition.is_some_and(|definition| definition.unique),
            rounded,
            quantity_ledger,
            boolean_ledger,
            ledger_sources: if origin == FieldOriginKind::Ledger {
                ledger_sources(tables, table_name, name)
            } else {
                Vec::new()
            },
            ledger_targets: ledger_targets(tables, table_name, definition, table_script),
            fixed_currency: (column.currency_column.is_empty() && !column.currency.is_empty())
                .then(|| column.currency.clone()),
            conversion_inputs,
            validation,
            carry: carry_fields
                .and_then(|fields| fields.get(name))
                .map(|rule| ColumnCarryRule::from_rule(name, rule)),
        });

        if let Some(target) = link_target {
            infos.extend(link_display_columns(name, &target, tables)?);
        }
    }

    let coupled: Vec<(String, String)> = infos
        .iter()
        .filter(|info| info.storage_type.is_some())
        .filter_map(|info| {
            Some((
                info.linked_value.as_ref()?.link_column.clone(),
                info.name.clone(),
            ))
        })
        .collect();
    for info in infos.iter_mut().filter(|info| info.link_target.is_some()) {
        push_unique(
            &mut info.coupled_linked_columns,
            coupled
                .iter()
                .filter(|(link, _)| *link == info.name)
                .map(|(_, name)| name.clone()),
        );
    }
    Ok(infos)
}

/// The extra row display columns of the table a link points at: every
/// display column but the first, which the link shows itself.
fn link_display_columns(
    link_column: &str,
    target: &str,
    tables: &[TableDetail],
) -> Result<Vec<ColumnInfo>> {
    let Some(target_detail) = tables.iter().find(|table| table.name == target) else {
        return Ok(Vec::new());
    };
    target_detail
        .row_display_columns
        .iter()
        .enumerate()
        .skip(1)
        .map(|(position, display_column)| {
            let declared_type = target_detail
                .columns
                .iter()
                .find(|column| column.name == *display_column)
                .with_context(|| format!("Missing display column '{display_column}' of '{target}'"))
                .and_then(|column| {
                    FieldType::parse(&column.field_type).with_context(|| {
                        format!("Invalid type for display column '{display_column}'")
                    })
                })?;
            let origin = FieldOriginKind::LinkedValue;
            Ok(ColumnInfo {
                name: link_display_key(link_column, position),
                declared_type,
                storage_type: None,
                origin,
                filter_category: origin.filter_category(),
                editability: FieldEditability::ReadOnly,
                link_target: None,
                link_mode: None,
                link_display_script: None,
                coupled_linked_columns: Vec::new(),
                linked_value: Some(LinkedValueSource {
                    link_column: link_column.to_string(),
                    source_column: display_column.clone(),
                    source_table: Some(target.to_string()),
                    mode: None,
                    overridable: false,
                    source_script: source_script_info(tables, target, display_column),
                }),
                script: None,
                used_by: Vec::new(),
                child_reference: None,
                unique: false,
                rounded: false,
                quantity_ledger: false,
                boolean_ledger: None,
                ledger_sources: Vec::new(),
                ledger_targets: Vec::new(),
                fixed_currency: None,
                conversion_inputs: Vec::new(),
                validation: None,
                carry: None,
            })
        })
        .collect()
}

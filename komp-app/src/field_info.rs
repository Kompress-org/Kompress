//! What each column of a table is, in typed terms both clients render.
//!
//! The record form and grid tag every column with where its value comes from
//! (a link, a formula, a ledger, ...), say whether the user may edit it, and
//! show its formula, inputs, validation rules and carry rule. This module
//! works all of that out once from the server's schema messages, so the TUI
//! and the GUI never classify a column differently. It produces data only;
//! each client owns the localized words it shows for it.

use std::collections::HashMap;

use anyhow::{Context, Result, bail};
use common::account_number::is_account_number_column;
use common::blueprint::ScriptEnforcement;
use common::carry::{CarryDestination, CarryRule, CarryRules};
use common::field_type::{AccountingField, ExchangeRatesField, FieldType};
use common::money_layout::is_editable_currency;
use common::proto::komp_ac::table_definition::{
    BooleanLedgerOperator as ProtoBooleanLedgerOperator, ChildReferenceDefinition,
    ColumnDefinition, LinkMode, MoneyRounding, TableDetail,
};
use common::proto::komp_ac::table_structure::{CompanionRole, TableColumn, TableStructureResponse};
use common::proto::komp_ac::table_validation::FieldValidation;
use common::script_operations::{AggregateOperation, LedgerEffectOperation};
use common::system_column::{LEADING_SYSTEM_COLUMNS, TRAILING_SYSTEM_COLUMNS};
use serde::{Deserialize, Serialize};

use crate::scripts::{ScriptDependency, ScriptDependencyKind, TableScript};

/// Where a column's value comes from, in the terms a user reads on its tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldOriginKind {
    /// A link reading the row it points at as it is now.
    LinkLookup,
    /// A link reading the row as it was when the link was picked.
    LinkCopied,
    /// A read-only value read through a link of this row.
    LinkedValue,
    /// Calculated by a script; a differing value is rejected.
    ScriptStrict,
    /// Calculated by a script; the user may override it.
    ScriptOverridable,
    /// A count of the rows of another table that link here.
    ChildReference,
    /// Kept by a quantity, Boolean or enum ledger, or by accounting.
    Ledger,
    /// A currency or exchange-rate value.
    Fx,
    /// Read-only for another reason the server decides.
    ReadOnly,
    /// An ordinary column the user types into.
    Plain,
}

/// The group a column falls in on the Columns menu's filter.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldFilterCategory {
    Editable,
    Links,
    Formulas,
    System,
}

impl FieldOriginKind {
    pub fn filter_category(self) -> FieldFilterCategory {
        match self {
            Self::Plain => FieldFilterCategory::Editable,
            Self::LinkLookup | Self::LinkCopied | Self::LinkedValue => FieldFilterCategory::Links,
            Self::ScriptStrict | Self::ScriptOverridable => FieldFilterCategory::Formulas,
            Self::ChildReference | Self::Ledger | Self::Fx | Self::ReadOnly => {
                FieldFilterCategory::System
            }
        }
    }
}

/// Whether, and how, the user may change a column's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldEditability {
    /// The user types the value.
    Editable,
    /// A script fills the value; the user may override it.
    AutoEditable,
    /// The server or a script owns the value.
    ReadOnly,
    /// Editable by type, but its validation locks it.
    Locked,
}

/// How a link, or a value read through one, sees the row it points at.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ColumnLinkMode {
    Lookup,
    Copied,
}

impl From<LinkMode> for ColumnLinkMode {
    fn from(mode: LinkMode) -> Self {
        match mode {
            LinkMode::Lookup => Self::Lookup,
            LinkMode::Copied => Self::Copied,
        }
    }
}

impl From<ColumnLinkMode> for LinkMode {
    fn from(mode: ColumnLinkMode) -> Self {
        match mode {
            ColumnLinkMode::Lookup => Self::Lookup,
            ColumnLinkMode::Copied => Self::Copied,
        }
    }
}

impl ColumnLinkMode {
    /// Reads the protobuf integer, rejecting an unknown mode.
    pub fn from_proto(value: i32) -> Result<Self> {
        LinkMode::try_from(value)
            .map(Self::from)
            .map_err(|_| anyhow::anyhow!("Unknown link mode {value}"))
    }
}

/// The link a read-only linked column reads through, and the column it shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedValueSource {
    pub link_column: String,
    pub source_column: String,
    /// The table the link points at, when known.
    pub source_table: Option<String>,
    /// The linked value's own mode. `None` for a link's extra row display
    /// columns, which read the way their link does.
    pub mode: Option<ColumnLinkMode>,
}

/// The child table whose rows a child-reference column counts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ChildReferenceInfo {
    pub profile: String,
    pub table: String,
    pub link_column: String,
}

/// One value a column's script reads.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ScriptInputKind {
    /// A column of the same row.
    ThisRow { column: String },
    /// A column of the row a link of this row points at.
    LinkedColumn {
        link_column: String,
        target_table: String,
        column: String,
    },
    /// An aggregate over the rows of `via_table` linking here. `column` is
    /// `None` for the operations that count rows.
    RelatedAggregate {
        operation: AggregateOperation,
        via_table: String,
        column: Option<String>,
    },
    /// A ledger effect the script pushes to a column of another table.
    QuantityEffect {
        operation: LedgerEffectOperation,
        target_table: String,
        column: String,
    },
}

/// The script calculating a column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnScriptInfo {
    pub id: i64,
    pub script: String,
    /// The script on one line, cut short when long; see [`formula_preview`].
    pub formula_preview: String,
    pub description: String,
    /// Whether the client can calculate it while the row is edited.
    pub client_evaluable: bool,
    pub overridable: bool,
    pub inputs: Vec<ScriptInputKind>,
}

/// A column's validation, as rules a client can phrase one by one.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnValidationRules {
    pub required: bool,
    /// Columns whose value makes this one required.
    pub required_by: Vec<String>,
    pub locked: bool,
    pub min_length: Option<u32>,
    pub max_length: Option<u32>,
    pub has_pattern: bool,
    pub pattern_description: Option<String>,
    pub allowed_values: Vec<String>,
    pub mask_pattern: Option<String>,
    pub external_validation: bool,
}

impl ColumnValidationRules {
    /// Whether any rule beyond `required` and `locked` is set.
    pub fn is_validated(&self) -> bool {
        self.min_length.is_some()
            || self.max_length.is_some()
            || self.has_pattern
            || !self.allowed_values.is_empty()
            || self.mask_pattern.is_some()
            || self.external_validation
    }

    fn from_parts(
        validation: Option<&FieldValidation>,
        required: bool,
        required_by: &[String],
    ) -> Option<Self> {
        let mut rules = Self {
            required,
            required_by: Vec::new(),
            locked: false,
            min_length: None,
            max_length: None,
            has_pattern: false,
            pattern_description: None,
            allowed_values: Vec::new(),
            mask_pattern: None,
            external_validation: false,
        };
        if let Some(validation) = validation {
            rules.required |= validation.required;
            rules.locked = validation.locked;
            if let Some(limits) = &validation.limits {
                rules.min_length = (limits.min > 0).then_some(limits.min);
                rules.max_length = (limits.max > 0).then_some(limits.max);
            }
            if let Some(pattern) = &validation.pattern {
                rules.pattern_description =
                    pattern.description.clone().filter(|text| !text.is_empty());
                rules.has_pattern =
                    !pattern.rules.is_empty() || rules.pattern_description.is_some();
            }
            if let Some(allowed) = &validation.allowed_values {
                rules.allowed_values = allowed.values.clone();
            }
            rules.mask_pattern = validation
                .mask
                .as_ref()
                .map(|mask| mask.pattern.clone())
                .filter(|pattern| !pattern.is_empty());
            rules.external_validation = validation.external_validation_enabled;
            push_unique(
                &mut rules.required_by,
                validation.required_by.iter().cloned(),
            );
        }
        push_unique(&mut rules.required_by, required_by.iter().cloned());
        let any =
            rules.required || rules.locked || !rules.required_by.is_empty() || rules.is_validated();
        any.then_some(rules)
    }
}

/// What a new record of the same table puts in the column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "rule", rename_all = "snake_case")]
pub enum ColumnCarryRule {
    /// The value of a column of the record you are on: `None` when it is
    /// this same column.
    Copy { source_column: Option<String> },
    /// That value with its trailing number raised by one.
    Increment { source_column: Option<String> },
    /// The value last typed into this column.
    Sticky,
    /// Today's date.
    Today,
    /// Empty, even where a new record would get a default.
    Clear,
}

impl ColumnCarryRule {
    fn from_rule(column: &str, rule: &CarryRule) -> Self {
        let other = |source: &String| (source != column).then(|| source.clone());
        match rule {
            CarryRule::Copy { source } => Self::Copy {
                source_column: other(source),
            },
            CarryRule::Increment { source } => Self::Increment {
                source_column: other(source),
            },
            CarryRule::Sticky => Self::Sticky,
            CarryRule::Today => Self::Today,
            CarryRule::Clear => Self::Clear,
        }
    }
}

/// How a Boolean ledger column combines the values pushed to it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum BooleanLedgerOperator {
    Any,
    All,
}

impl BooleanLedgerOperator {
    /// Reads the protobuf integer: `None` when unspecified, an error when unknown.
    pub fn from_proto(value: i32) -> Result<Option<Self>> {
        match ProtoBooleanLedgerOperator::try_from(value) {
            Ok(ProtoBooleanLedgerOperator::Unspecified) => Ok(None),
            Ok(ProtoBooleanLedgerOperator::Any) => Ok(Some(Self::Any)),
            Ok(ProtoBooleanLedgerOperator::All) => Ok(Some(Self::All)),
            Err(_) => bail!("Unknown Boolean ledger operator {value}"),
        }
    }
}

/// Everything a client shows about one column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ColumnInfo {
    /// The column's data key. A link's extra row display column is keyed by
    /// [`link_display_key`].
    pub name: String,
    pub declared_type: FieldType,
    /// The physical type the server reports; `None` for a link's row display
    /// column, which is no column of this table.
    pub storage_type: Option<String>,
    pub origin: FieldOriginKind,
    pub filter_category: FieldFilterCategory,
    pub editability: FieldEditability,
    /// Link columns: the table the link points at.
    pub link_target: Option<String>,
    pub link_mode: Option<ColumnLinkMode>,
    /// Link columns: the linked-value columns read through this link, which
    /// change whenever it does.
    pub coupled_linked_columns: Vec<String>,
    pub linked_value: Option<LinkedValueSource>,
    pub script: Option<ColumnScriptInfo>,
    /// Columns of this table whose scripts read this column, so they change
    /// when it does.
    pub used_by: Vec<String>,
    pub child_reference: Option<ChildReferenceInfo>,
    pub unique: bool,
    pub rounded: bool,
    pub quantity_ledger: bool,
    pub boolean_ledger: Option<BooleanLedgerOperator>,
    /// Money columns: the currency fixed in the column definition.
    pub fixed_currency: Option<String>,
    /// Columns that decide how this column is converted or posted: the
    /// conversion date, the currency column and its source link, and the
    /// other columns of an accounting group.
    pub conversion_inputs: Vec<String>,
    pub validation: Option<ColumnValidationRules>,
    pub carry: Option<ColumnCarryRule>,
}

const FORMULA_PREVIEW_LENGTH: usize = 64;

/// A script on one line; one longer than 64 characters is cut at a word
/// boundary near the limit and ends with `…`.
pub fn formula_preview(script: &str) -> String {
    let line = script.split_whitespace().collect::<Vec<_>>().join(" ");
    if line.chars().count() <= FORMULA_PREVIEW_LENGTH {
        return line;
    }
    let cut: String = line.chars().take(FORMULA_PREVIEW_LENGTH - 1).collect();
    let kept = match cut.rfind(' ') {
        // Count characters, not bytes, to stay with the limit's units.
        Some(space) if cut[..space].chars().count() * 4 > (FORMULA_PREVIEW_LENGTH - 1) * 3 => {
            &cut[..space]
        }
        _ => cut.as_str(),
    };
    format!("{}…", kept.trim_end())
}

const LINK_DISPLAY_PREFIX: &str = "__link_display_";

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

fn script_input(dep: &ScriptDependency) -> ScriptInputKind {
    match &dep.kind {
        ScriptDependencyKind::ColumnAccess { column } if dep.link_column.is_empty() => {
            ScriptInputKind::ThisRow {
                column: column.clone(),
            }
        }
        ScriptDependencyKind::ColumnAccess { column } => ScriptInputKind::LinkedColumn {
            link_column: dep.link_column.clone(),
            target_table: dep.target_table.clone(),
            column: column.clone(),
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

fn column_script_info(script: &TableScript) -> ColumnScriptInfo {
    ColumnScriptInfo {
        id: script.id,
        script: script.script.clone(),
        formula_preview: formula_preview(&script.script),
        description: script.description.clone(),
        client_evaluable: script.client_evaluable,
        overridable: script.enforcement == ScriptEnforcement::Overridable,
        inputs: script.dependencies.iter().map(script_input).collect(),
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

fn is_system_column(name: &str) -> bool {
    LEADING_SYSTEM_COLUMNS
        .iter()
        .chain(TRAILING_SYSTEM_COLUMNS.iter())
        .any(|column| column.name == name)
}

fn push_unique(into: &mut Vec<String>, items: impl IntoIterator<Item = String>) {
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

const ACCOUNTING_GROUP: &str = "accounting";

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
                Some(linked) => Some(LinkedValueSource {
                    link_column: linked.link_column.clone(),
                    source_column: linked.source_column.clone(),
                    source_table: link_target_of(&linked.link_column),
                    mode: Some(ColumnLinkMode::from_proto(linked.mode).with_context(|| {
                        format!("Invalid linked value mode for column '{name}'")
                    })?),
                }),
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
            definition.is_some_and(|definition| definition.required),
            behavior
                .map(|behavior| behavior.required_by.as_slice())
                .unwrap_or_default(),
        );
        let read_only = server_read_only
            || matches!(
                origin,
                FieldOriginKind::ChildReference
                    | FieldOriginKind::LinkedValue
                    | FieldOriginKind::ScriptStrict
            )
            || (declared_type.is_currency() && !is_editable_currency(column));
        let editability = if read_only {
            FieldEditability::ReadOnly
        } else if validation.as_ref().is_some_and(|rules| rules.locked) {
            FieldEditability::Locked
        } else if origin == FieldOriginKind::ScriptOverridable {
            FieldEditability::AutoEditable
        } else {
            FieldEditability::Editable
        };

        let mut conversion_inputs = Vec::new();
        if let Some(conversion) = definition.and_then(|definition| definition.conversion.as_ref()) {
            push_unique(&mut conversion_inputs, [conversion.date_column.clone()]);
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
            coupled_linked_columns: Vec::new(),
            linked_value,
            script: table_script.map(column_script_info),
            used_by: downstream_script_targets(name, table_name, scripts),
            child_reference,
            unique: definition.is_some_and(|definition| definition.unique),
            rounded,
            quantity_ledger,
            boolean_ledger,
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
                coupled_linked_columns: Vec::new(),
                linked_value: Some(LinkedValueSource {
                    link_column: link_column.to_string(),
                    source_column: display_column.clone(),
                    source_table: Some(target.to_string()),
                    mode: None,
                }),
                script: None,
                used_by: Vec::new(),
                child_reference: None,
                unique: false,
                rounded: false,
                quantity_ledger: false,
                boolean_ledger: None,
                fixed_currency: None,
                conversion_inputs: Vec::new(),
                validation: None,
                carry: None,
            })
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use common::carry::CarryTransfer;
    use common::proto::komp_ac::carry_rules as carry_proto;
    use common::proto::komp_ac::table_definition::{
        ColumnBehavior, ConversionDefinition, LinkedValueDefinition,
    };
    use common::proto::komp_ac::table_validation::{
        AllowedValues, CharacterLimits, DisplayMask, PatternRule, PatternRules,
    };
    use std::collections::BTreeMap;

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
            target_column: target.to_string(),
            target_column_type: FieldType::Money,
            script: "(* price quantity)".to_string(),
            description: "Line total".to_string(),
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
            build_table_column_info("invoices", &structure, &tables, &[total_script()], &[])
                .unwrap();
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
        let infos =
            build_table_column_info("invoices", &structure, &tables, &scripts, &[]).unwrap();
        let total = info(&infos, "total");
        assert_eq!(total.origin, FieldOriginKind::ScriptOverridable);
        assert_eq!(total.editability, FieldEditability::AutoEditable);
        assert!(total.script.as_ref().unwrap().overridable);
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
        currency.currency_fill =
            common::proto::komp_ac::common::CurrencyFill::LockedToSource as i32;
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
        currency.currency_fill =
            common::proto::komp_ac::common::CurrencyFill::DefaultFromSource as i32;
        let mut amount_definition = definition("amount", "money");
        amount_definition.conversion = Some(ConversionDefinition {
            column: "amount_eur".to_string(),
            target_currency: "EUR".to_string(),
            date_column: "issued".to_string(),
        });
        let structure = TableStructureResponse {
            columns: vec![fixed, amount, currency],
        };
        let tables = [table("t", vec![amount_definition])];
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
            })
        );
        assert_eq!(
            info(&infos, "customer_name").linked_value,
            Some(LinkedValueSource {
                link_column: "customer".to_string(),
                source_column: "name".to_string(),
                source_table: Some("customers".to_string()),
                mode: Some(ColumnLinkMode::Copied),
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
        let infos =
            build_table_column_info("invoices", &structure, &tables, &scripts, &[]).unwrap();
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
                    column: "total".to_string()
                },
                ScriptInputKind::LinkedColumn {
                    link_column: "customer".to_string(),
                    target_table: "customers".to_string(),
                    column: "city".to_string(),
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
        assert_eq!(total.formula_preview, "(* price quantity)");
        assert!(total.client_evaluable);
        assert!(!total.overridable);
    }

    #[test]
    fn formula_preview_collapses_and_cuts() {
        assert_eq!(formula_preview("  (+ a\n\t  b)  "), "(+ a b)");
        let exact = "x".repeat(64);
        assert_eq!(formula_preview(&exact), exact);
        let long = format!("{} tail", "word ".repeat(15).trim_end());
        let preview = formula_preview(&long);
        assert!(preview.ends_with('…'));
        assert!(preview.chars().count() <= 64);
        assert_eq!(preview, format!("{}…", "word ".repeat(12).trim_end()));
        // No space late enough: cut mid-word at 63 characters.
        let unbroken = format!("a {}", "b".repeat(80));
        assert_eq!(formula_preview(&unbroken), format!("a {}…", "b".repeat(61)));
    }

    #[test]
    fn formula_preview_counts_characters_not_bytes() {
        let accented = "č".repeat(64);
        assert_eq!(formula_preview(&accented), accented);
        let longer = "č".repeat(70);
        assert_eq!(formula_preview(&longer), format!("{}…", "č".repeat(63)));
        let words = "žluťoučký kůň ".repeat(6);
        let preview = formula_preview(&words);
        assert!(preview.chars().count() <= 64);
        assert_eq!(
            preview,
            format!("{}…", "žluťoučký kůň ".repeat(4).trim_end())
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
            build_table_column_info("invoices", &structure, &tables, &[total_script()], &[])
                .unwrap();
        let json = serde_json::to_string(&infos).unwrap();
        let back: Vec<ColumnInfo> = serde_json::from_str(&json).unwrap();
        assert_eq!(back, infos);
        let value = serde_json::to_value(info(&infos, "customer")).unwrap();
        assert_eq!(value["origin"], "link_copied");
        assert_eq!(value["declared_type"], "link(customers)");
        let input = serde_json::to_value(ScriptInputKind::ThisRow {
            column: "a".to_string(),
        })
        .unwrap();
        assert_eq!(
            input,
            serde_json::json!({ "kind": "this_row", "column": "a" })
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
}

use anyhow::{Result, bail};
use common::carry::CarryRule;
use common::field_type::FieldType;
use common::proto::kompress::table_definition::{
    BooleanLedgerOperator as ProtoBooleanLedgerOperator, LinkMode,
};
use common::proto::kompress::table_validation::FieldValidation;
use common::script_operations::{AggregateOperation, LedgerEffectOperation};
use serde::{Deserialize, Serialize};

use super::builder::push_unique;

/// Where a column's value comes from, in the terms a user reads on its tag.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FieldOriginKind {
    /// A link reading the row it points at as it is now.
    LinkLookup,
    /// A link reading the row as it was when the link was picked.
    LinkCopied,
    /// A value read through a link of this row. Some copies allow a manual override.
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

/// A formula calculating a column on a linked table, as `TableDetail::scripts`
/// describes it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SourceScriptInfo {
    pub table: String,
    pub column: String,
    pub script: String,
    pub readable_formula: String,
    pub formula_preview: String,
    pub description: String,
}

/// One column (or script) on another table that posts values into a ledger
/// column.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerSourceInfo {
    pub operation: LedgerEffectOperation,
    pub table: String,
    pub column: String,
    pub link_column: String,
    /// Optional date column used by enum ledger postings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_column: Option<String>,
    /// The formula calculating `column` on `table`, when it is computed.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub source_script: Option<SourceScriptInfo>,
}

/// One ledger column on another table that this column posts values into.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LedgerTargetInfo {
    pub operation: LedgerEffectOperation,
    pub target_table: String,
    pub target_column: String,
    pub link_column: String,
    /// Optional date column used by enum ledger postings.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_column: Option<String>,
}

/// The link a linked column reads through, and the column it shows.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LinkedValueSource {
    pub link_column: String,
    pub source_column: String,
    /// The table the link points at, when known.
    pub source_table: Option<String>,
    /// The linked value's own mode. `None` for a link's extra row display
    /// columns, which read the way their link does.
    pub mode: Option<ColumnLinkMode>,
    /// A COPIED value the row may override with its own.
    #[serde(default)]
    pub overridable: bool,
    /// The formula calculating `source_column` on `source_table`, when it is
    /// computed.
    pub source_script: Option<SourceScriptInfo>,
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
    ThisRow {
        column: String,
        /// The formula calculating `column` on this table, when it is computed.
        source_script: Option<SourceScriptInfo>,
        /// Ledger postings feeding `column`, when it is a ledger.
        #[serde(default)]
        source_ledger: Vec<LedgerSourceInfo>,
    },
    /// A column of the row a link of this row points at.
    LinkedColumn {
        link_column: String,
        target_table: String,
        column: String,
        /// The formula calculating `column` on `target_table`, when it is
        /// computed.
        source_script: Option<SourceScriptInfo>,
        /// Ledger postings feeding `column` on `target_table`, when it is a
        /// ledger.
        #[serde(default)]
        source_ledger: Vec<LedgerSourceInfo>,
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
    pub applies_after_id: String,
    pub script: String,
    /// The script as readable math: its stored display equation, or
    /// [`super::readable_formula`] for a script stored without one.
    pub readable_formula: String,
    /// The equation on one line, or empty when it does not read cleanly in
    /// 64 characters; see [`super::preview_equation`] and
    /// [`super::formula_preview`].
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

    pub(super) fn from_parts(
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
    pub(super) fn from_rule(column: &str, rule: &CarryRule) -> Self {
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
    /// [`super::link_display_key`].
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
    /// Link columns: the formula calculating the target table's primary display
    /// column, when that column is computed.
    pub link_display_script: Option<SourceScriptInfo>,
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
    /// Columns on other tables that post into this ledger column.
    #[serde(default)]
    pub ledger_sources: Vec<LedgerSourceInfo>,
    /// Ledger columns on other tables that this column posts into.
    #[serde(default)]
    pub ledger_targets: Vec<LedgerTargetInfo>,
    /// Money columns: the currency fixed in the column definition.
    pub fixed_currency: Option<String>,
    /// Columns that decide how this column is converted or posted: the
    /// conversion date, the currency column and its source link, and the
    /// other columns of an accounting group.
    pub conversion_inputs: Vec<String>,
    pub validation: Option<ColumnValidationRules>,
    pub carry: Option<ColumnCarryRule>,
}

//! Evaluating interaction rules against a form.
//!
//! The evaluation is stateless: a client sends the rules, the form's values
//! and what has happened so far in this save or delete, and gets back one
//! step: proceed, cancel, fill fields, show a dialog or block. When the user
//! presses a button, the client sends the same request again with that
//! choice, and so on until the outcome is to proceed or to stop.
//!
//! No-code conditions compare typed values: exact decimals, money in its
//! currency, booleans, and dates and times read with jiff. Steel conditions
//! and button scripts run on a sandboxed engine with the table script
//! builtins and these:
//!
//! * `(blank? "col")`, `(blank? "table" "col")`: whether a column is empty.
//! * `(dialog-choice "dialog-id")`: the id of the button pressed in that
//!   dialog during this save, or `#false`.
//! * `(dialog-answered? "dialog-id")`: whether that dialog was answered.
//! * `(proceed)`, `(cancel)`, `(cancel "col")`, `(block "message")`,
//!   `(show-dialog "dialog-id")`: effects a script returns.
//! * `(apply-fields (list (set-field "col" value) ...) "proceed")`: fill
//!   fields, then `"proceed"` or `"stay_on_form"`.
//!
//! Effects are opaque values only these functions make, so a script cannot
//! forge one from a string.

use std::cmp::Ordering;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::str::FromStr;
use std::sync::{Arc, Mutex, OnceLock, RwLock};

use rust_decimal::Decimal;
use serde::{Deserialize, Serialize};
use steel::parser::ast::ExprKind;
use steel::rvals::{FromSteelVal, IntoSteelVal, SteelVal};
use steel::steel_vm::engine::{Engine, GlobalCheckpoint};
use steel::steel_vm::register_fn::RegisterFn;
use steel_decimal::ScriptDecimal;

use crate::field_type::FieldType;
use crate::interaction::{
    AfterSetFields, ButtonContinuation, ButtonVariant, ConditionClause, ConditionCombinator,
    ConditionGroup, ConditionNode, ConditionOperand, ConditionOperator, DialogTone,
    FieldAssignment, FieldValueSource, InteractionCondition, InteractionDialog,
    InteractionTriggerEvent, TableInteractionRule, ValueKind, check_compatible_columns,
    find_dialog, parse_link_id, referenced_columns, split_money_literal,
};
pub use crate::interaction::ColumnEvalMeta;
use crate::steel::ScriptValue;
use crate::steel::client_runtime::expand_script_reference_shorthand;
use crate::steel::money::{ScriptMoney, SteelValue};
use crate::steel::whitelist;

// ---------------------------------------------------------------------------
// Requests and outcomes
// ---------------------------------------------------------------------------

/// A button the user pressed, to be acted on.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingDialogChoice {
    pub rule_name: String,
    pub dialog_id: String,
    pub button_id: String,
}

/// Everything one step needs. Values are the text the form holds, by column
/// display name; a money value is the plain amount in its column's currency.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InteractionEvalRequest {
    pub table_name: String,
    pub event: InteractionTriggerEvent,
    /// Whether the row is being created rather than updated.
    pub is_new_row: bool,
    /// The type and currency of every column the rules may read or write.
    pub columns: HashMap<String, ColumnEvalMeta>,
    /// The form's current values.
    pub values: HashMap<String, String>,
    /// The values the row had when it was loaded, for rules that only run
    /// when a column changed. Empty for a new row.
    #[serde(default)]
    pub original_values: HashMap<String, String>,
    /// Rules already settled in this save, which are not checked again.
    #[serde(default)]
    pub completed_rules: Vec<String>,
    /// Every button pressed in this save so far, by dialog id, the pending
    /// one included. Scripts read them with `dialog-choice`.
    #[serde(default)]
    pub choices: HashMap<String, String>,
    /// The button just pressed, which this step acts on.
    #[serde(default)]
    pub pending_choice: Option<PendingDialogChoice>,
}

/// A column's new form value.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldValueUpdate {
    pub column: String,
    /// The text the form shows; empty clears the field.
    pub value: String,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderedDialogButton {
    pub id: String,
    pub label: String,
    pub variant: ButtonVariant,
}

/// A dialog ready to show, with column values put into its text.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct RenderedDialog {
    pub id: String,
    pub title: String,
    pub body: String,
    pub tone: DialogTone,
    pub buttons: Vec<RenderedDialogButton>,
}

/// What the client does next.
///
/// Every variant carries `completed_rules`, the updated list of rules settled
/// so far in this save or delete, so callers can pass it straight into the
/// next [`InteractionEvalRequest`] without inferring completion from rule names.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InteractionStepOutcome {
    /// Every rule is settled: save or delete.
    Proceed {
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        completed_rules: Vec<String>,
    },
    /// Stop, keep the form open and optionally move to a field.
    Cancel {
        rule_name: String,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        focus_column: Option<String>,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        completed_rules: Vec<String>,
    },
    /// Put these values into the form. With `next` proceed, `rule_name` is
    /// already included in `completed_rules` for the next step; otherwise stay
    /// on the form.
    ApplyFields {
        rule_name: String,
        values: Vec<FieldValueUpdate>,
        next: AfterSetFields,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        completed_rules: Vec<String>,
    },
    /// Show the dialog and step again with the button pressed.
    ShowDialog {
        rule_name: String,
        dialog: RenderedDialog,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        completed_rules: Vec<String>,
    },
    /// Stop with a message and keep the form open.
    Block {
        rule_name: String,
        message: String,
        #[serde(default, skip_serializing_if = "Vec::is_empty")]
        completed_rules: Vec<String>,
    },
}

impl InteractionStepOutcome {
    /// The updated list of rules settled so far in this save or delete.
    pub fn completed_rules(&self) -> &[String] {
        match self {
            Self::Proceed { completed_rules }
            | Self::Cancel { completed_rules, .. }
            | Self::ApplyFields { completed_rules, .. }
            | Self::ShowDialog { completed_rules, .. }
            | Self::Block { completed_rules, .. } => completed_rules,
        }
    }

    fn with_completed_rules(mut self, rules: Vec<String>) -> Self {
        match &mut self {
            Self::Proceed { completed_rules }
            | Self::Cancel { completed_rules, .. }
            | Self::ApplyFields { completed_rules, .. }
            | Self::ShowDialog { completed_rules, .. }
            | Self::Block { completed_rules, .. } => *completed_rules = rules,
        }
        self
    }
}

// ---------------------------------------------------------------------------
// Typed values
// ---------------------------------------------------------------------------

/// A value as a condition compares it.
#[derive(Clone, Debug, PartialEq)]
enum TypedValue {
    Number(Decimal),
    /// The amount and its ISO currency.
    Money(Decimal, String),
    Boolean(bool),
    Date(jiff::civil::Date),
    Time(jiff::civil::Time),
    DateTime(jiff::civil::DateTime),
    Instant(jiff::Timestamp),
    Duration(jiff::SignedDuration),
    /// The canonical spelling of a calendar period.
    Period(String),
    /// A positive linked row id.
    Link(i64),
    /// A declared option of an enum ledger.
    EnumLedger(String),
    Text(String),
}

fn is_blank_text(raw: &str) -> bool {
    raw.trim().is_empty()
}

/// `raw` read as a value of a column described by `meta`, `None` when it is
/// empty. Text keeps its spaces; every other value may be written with
/// spaces around it.
fn typed_value(meta: &ColumnEvalMeta, raw: &str) -> Result<Option<TypedValue>, String> {
    if is_blank_text(raw) {
        return Ok(None);
    }
    let trimmed = raw.trim();
    let invalid = |error: String| format!("'{raw}' is not a {} value: {error}", meta.field_type);
    Ok(Some(match meta.kind() {
        ValueKind::Number => TypedValue::Number(
            crate::decimal::parse_decimal_exact(trimmed)
                .map_err(invalid)?
                .normalize(),
        ),
        ValueKind::Money => {
            let (amount, currency) = split_money_literal(trimmed).map_err(invalid)?;
            let currency = match (currency, &meta.currency) {
                (Some(written), Some(column)) if written != *column => {
                    return Err(format!("'{raw}' is in {written}, not in {column}"));
                }
                (written, column) => written
                    .or_else(|| column.clone())
                    .ok_or_else(|| format!("'{raw}' names no currency"))?,
            };
            TypedValue::Money(amount.normalize(), currency)
        }
        ValueKind::Boolean => TypedValue::Boolean(
            crate::cell_input::parse_boolean_input(trimmed)
                .ok_or_else(|| invalid(crate::cell_input::BOOLEAN_INPUT_VOCABULARY.into()))?,
        ),
        ValueKind::Date => TypedValue::Date(
            trimmed
                .parse()
                .map_err(|error: jiff::Error| invalid(error.to_string()))?,
        ),
        ValueKind::Time => TypedValue::Time(
            trimmed
                .parse()
                .map_err(|error: jiff::Error| invalid(error.to_string()))?,
        ),
        ValueKind::DateTime => TypedValue::DateTime(
            trimmed
                .parse()
                .map_err(|error: jiff::Error| invalid(error.to_string()))?,
        ),
        ValueKind::Instant => TypedValue::Instant(
            trimmed
                .parse()
                .map_err(|error: jiff::Error| invalid(error.to_string()))?,
        ),
        ValueKind::Duration => TypedValue::Duration(
            trimmed
                .parse()
                .map_err(|error: jiff::Error| invalid(error.to_string()))?,
        ),
        ValueKind::Period => TypedValue::Period(
            trimmed
                .parse::<jiff::Span>()
                .map_err(|error| invalid(error.to_string()))?
                .to_string(),
        ),
        ValueKind::Link => TypedValue::Link(
            parse_link_id(trimmed)
                .ok_or_else(|| invalid("expected a positive linked row id".into()))?,
        ),
        ValueKind::EnumLedger => {
            if let FieldType::EnumLedger(options) = &meta.field_type {
                if options.position(trimmed).is_none() {
                    return Err(invalid(format!(
                        "expected one of: {}",
                        options.as_slice().join(", ")
                    )));
                }
            }
            TypedValue::EnumLedger(trimmed.to_string())
        }
        ValueKind::Text => TypedValue::Text(raw.to_string()),
    }))
}

fn same_currency(left: &str, right: &str) -> Result<(), String> {
    if left != right {
        Err(format!("{left} and {right} amounts cannot be compared"))
    } else {
        Ok(())
    }
}

fn values_equal(left: &TypedValue, right: &TypedValue) -> Result<bool, String> {
    use TypedValue as V;
    Ok(match (left, right) {
        (V::Money(left, left_currency), V::Money(right, right_currency)) => {
            same_currency(left_currency, right_currency)?;
            left == right
        }
        (V::Number(left), V::Number(right)) => left == right,
        (V::Boolean(left), V::Boolean(right)) => left == right,
        (V::Date(left), V::Date(right)) => left == right,
        (V::Time(left), V::Time(right)) => left == right,
        (V::DateTime(left), V::DateTime(right)) => left == right,
        (V::Instant(left), V::Instant(right)) => left == right,
        (V::Duration(left), V::Duration(right)) => left == right,
        (V::Period(left), V::Period(right)) => left == right,
        (V::Link(left), V::Link(right)) => left == right,
        (V::EnumLedger(left), V::EnumLedger(right)) => left == right,
        (V::Text(left), V::Text(right)) => left == right,
        (left, right) => return Err(format!("{left:?} and {right:?} cannot be compared")),
    })
}

fn values_order(left: &TypedValue, right: &TypedValue) -> Result<Ordering, String> {
    use TypedValue as V;
    Ok(match (left, right) {
        (V::Money(left, left_currency), V::Money(right, right_currency)) => {
            same_currency(left_currency, right_currency)?;
            left.cmp(right)
        }
        (V::Number(left), V::Number(right)) => left.cmp(right),
        (V::Date(left), V::Date(right)) => left.cmp(right),
        (V::Time(left), V::Time(right)) => left.cmp(right),
        (V::DateTime(left), V::DateTime(right)) => left.cmp(right),
        (V::Instant(left), V::Instant(right)) => left.cmp(right),
        (V::Duration(left), V::Duration(right)) => left.cmp(right),
        (V::Text(left), V::Text(right)) => left.cmp(right),
        (left, right) => return Err(format!("{left:?} and {right:?} cannot be ordered")),
    })
}

/// Compares two values, each `None` when empty. Two empty values are equal
/// and an empty value equals nothing else; an empty value neither orders
/// nor contains.
fn compare(
    operator: ConditionOperator,
    left: Option<&TypedValue>,
    right: Option<&TypedValue>,
) -> Result<bool, String> {
    let equals = || -> Result<bool, String> {
        match (left, right) {
            (None, None) => Ok(true),
            (Some(left), Some(right)) => values_equal(left, right),
            _ => Ok(false),
        }
    };
    let (Some(left_value), Some(right_value)) = (left, right) else {
        return match operator {
            ConditionOperator::IsEmpty => Ok(left.is_none()),
            ConditionOperator::IsNotEmpty => Ok(left.is_some()),
            ConditionOperator::Equals => equals(),
            ConditionOperator::NotEquals => equals().map(|equal| !equal),
            _ => Ok(false),
        };
    };
    Ok(match operator {
        ConditionOperator::IsEmpty => false,
        ConditionOperator::IsNotEmpty => true,
        ConditionOperator::Equals => values_equal(left_value, right_value)?,
        ConditionOperator::NotEquals => !values_equal(left_value, right_value)?,
        ConditionOperator::LessThan => values_order(left_value, right_value)?.is_lt(),
        ConditionOperator::LessThanOrEqual => values_order(left_value, right_value)?.is_le(),
        ConditionOperator::GreaterThan => values_order(left_value, right_value)?.is_gt(),
        ConditionOperator::GreaterThanOrEqual => values_order(left_value, right_value)?.is_ge(),
        ConditionOperator::Contains => match (left_value, right_value) {
            (TypedValue::Text(left), TypedValue::Text(right)) => {
                left.to_lowercase().contains(&right.to_lowercase())
            }
            _ => return Err("only text contains text".into()),
        },
    })
}

/// The no-code reading of a form, by column.
pub struct ConditionEnv<'a> {
    pub columns: &'a HashMap<String, ColumnEvalMeta>,
    pub values: &'a HashMap<String, String>,
}

impl ConditionEnv<'_> {
    fn meta(&self, column: &str) -> Result<&ColumnEvalMeta, String> {
        self.columns
            .get(column)
            .ok_or_else(|| format!("column {column} is not a column of the table"))
    }

    /// The form's text for `column`; a column the form does not hold is
    /// empty.
    fn raw(&self, column: &str) -> &str {
        self.values.get(column).map(String::as_str).unwrap_or_default()
    }

    fn typed(&self, column: &str) -> Result<Option<TypedValue>, String> {
        typed_value(self.meta(column)?, self.raw(column))
            .map_err(|error| format!("column {column}: {error}"))
    }
}

/// Whether a no-code condition holds for the form.
pub fn evaluate_condition_group(group: &ConditionGroup, env: &ConditionEnv<'_>) -> Result<bool, String> {
    for item in &group.items {
        let holds = match item {
            ConditionNode::Leaf(clause) => evaluate_clause(clause, env)?,
            ConditionNode::Group(group) => evaluate_condition_group(group, env)?,
        };
        match (group.combinator, holds) {
            (ConditionCombinator::All, false) => return Ok(false),
            (ConditionCombinator::Any, true) => return Ok(true),
            _ => {}
        }
    }
    Ok(group.combinator == ConditionCombinator::All)
}

fn evaluate_clause(clause: &ConditionClause, env: &ConditionEnv<'_>) -> Result<bool, String> {
    let column = clause.column.as_str();
    let operator = clause.operator;
    let meta = env.meta(column)?;
    if !meta.kind().supports(operator) {
        return Err(format!("{column} cannot be compared with {operator}"));
    }
    let left = env.typed(column)?;
    let right = match (&clause.rhs, operator.takes_operand()) {
        (_, false) => None,
        (None, true) => return Err(format!("condition {column} {operator} needs an operand")),
        (Some(ConditionOperand::Literal { value }), true) => typed_value(meta, value)
            .map_err(|error| format!("condition {column} {operator}: {error}"))?,
        (Some(ConditionOperand::Column { column: other }), true) => {
            check_compatible_columns(column, meta, other, env.meta(other)?)?;
            env.typed(other)?
        }
    };
    compare(operator, left.as_ref(), right.as_ref())
        .map_err(|error| format!("condition {column} {operator}: {error}"))
}

/// Whether `column` holds a different value now than when the row was
/// loaded. Values are compared as their column's type, so `10.5` and
/// `10.50` are the same amount.
fn column_changed(request: &InteractionEvalRequest, column: &str) -> bool {
    let now = request.values.get(column).map(String::as_str).unwrap_or_default();
    let before = request
        .original_values
        .get(column)
        .map(String::as_str)
        .unwrap_or_default();
    let Some(meta) = request.columns.get(column) else {
        return now != before;
    };
    match (typed_value(meta, now), typed_value(meta, before)) {
        (Ok(now), Ok(before)) => !matches!(
            compare(ConditionOperator::Equals, now.as_ref(), before.as_ref()),
            Ok(true)
        ),
        _ => now != before,
    }
}

// ---------------------------------------------------------------------------
// Dialog text and field values
// ---------------------------------------------------------------------------

/// The text a form shows for `raw` in a column described by `meta`: money
/// padded to its currency's decimals, other values in their canonical
/// spelling. Text that does not read as a value of the column is shown as
/// it is.
fn display_value(meta: Option<&ColumnEvalMeta>, raw: &str) -> String {
    let Some(meta) = meta else {
        return raw.to_string();
    };
    if meta.kind() == ValueKind::Text {
        return raw.to_string();
    }
    ScriptValue::from_input(raw.trim(), &meta.field_type, meta.currency.as_deref())
        .map(|value| value.text())
        .unwrap_or_else(|_| raw.to_string())
}

/// Puts column values into a dialog's text: `{Price}` becomes the form's
/// value of Price. `{{` and `}}` write a brace, and a name that is no column
/// stays as written.
pub fn interpolate_dialog_text(
    template: &str,
    values: &HashMap<String, String>,
    columns: &HashMap<String, ColumnEvalMeta>,
) -> String {
    let mut text = String::with_capacity(template.len());
    let mut rest = template;
    while let Some(index) = rest.find(['{', '}']) {
        text.push_str(&rest[..index]);
        let tail = &rest[index..];
        if tail.starts_with("{{") || tail.starts_with("}}") {
            text.push_str(&tail[..1]);
            rest = &tail[2..];
            continue;
        }
        if tail.starts_with('}') {
            text.push('}');
            rest = &tail[1..];
            continue;
        }
        match tail[1..].find(['{', '}']) {
            Some(end) if tail[1 + end..].starts_with('}') => {
                let name = &tail[1..1 + end];
                if columns.contains_key(name) || values.contains_key(name) {
                    let raw = values.get(name).map(String::as_str).unwrap_or_default();
                    text.push_str(&display_value(columns.get(name), raw));
                } else {
                    text.push_str(&tail[..end + 2]);
                }
                rest = &tail[end + 2..];
            }
            _ => {
                text.push('{');
                rest = &tail[1..];
            }
        }
    }
    text.push_str(rest);
    text
}

fn render_dialog(dialog: &InteractionDialog, request: &InteractionEvalRequest) -> RenderedDialog {
    let interpolate = |template: &str| interpolate_dialog_text(template, &request.values, &request.columns);
    RenderedDialog {
        id: dialog.id.clone(),
        title: interpolate(&dialog.title),
        body: interpolate(&dialog.body),
        tone: dialog.tone,
        buttons: dialog
            .buttons
            .iter()
            .map(|button| RenderedDialogButton {
                id: button.id.clone(),
                label: button.label.clone(),
                variant: button.variant,
            })
            .collect(),
    }
}

fn column_meta<'a>(request: &'a InteractionEvalRequest, column: &str) -> Result<&'a ColumnEvalMeta, String> {
    request
        .columns
        .get(column)
        .ok_or_else(|| format!("column {column} is not a column of the table"))
}

/// The text a field is filled with: `value` read as a value of the column.
fn field_text(meta: &ColumnEvalMeta, value: ScriptValue) -> Result<String, String> {
    let text = value
        .for_column(&meta.field_type, meta.currency.as_deref())
        .map(|value| value.text())?;
    if !text.is_empty() {
        if let FieldType::EnumLedger(options) = &meta.field_type {
            let trimmed = text.trim();
            if options.position(trimmed).is_none() {
                return Err(format!(
                    "'{text}' is not a valid option (expected one of: {})",
                    options.as_slice().join(", ")
                ));
            }
            return Ok(trimmed.to_string());
        }
    }
    Ok(text)
}

/// A literal as a value of the column described by `meta`. A money literal
/// may name its currency, which must be the column's.
fn literal_script_value(meta: &ColumnEvalMeta, literal: &str) -> Result<ScriptValue, String> {
    if is_blank_text(literal) {
        return Ok(ScriptValue::Empty);
    }
    if meta.kind() == ValueKind::Money {
        let (amount, currency) = split_money_literal(literal)?;
        let currency = match (currency, &meta.currency) {
            (Some(written), Some(column)) if written != *column => {
                return Err(format!("'{literal}' is in {written}, not in {column}"));
            }
            (written, column) => written
                .or_else(|| column.clone())
                .ok_or_else(|| format!("'{literal}' names no currency"))?,
        };
        return crate::iso_money::money_from_decimal(amount, &currency).map(ScriptValue::Money);
    }
    if meta.kind() == ValueKind::Link {
        let id = parse_link_id(literal.trim())
            .ok_or_else(|| format!("'{literal}' is not a valid linked row id"))?;
        return Ok(ScriptValue::Text(id.to_string()));
    }
    if let FieldType::EnumLedger(options) = &meta.field_type {
        let trimmed = literal.trim();
        if options.position(trimmed).is_none() {
            return Err(format!(
                "'{literal}' is not a valid option (expected one of: {})",
                options.as_slice().join(", ")
            ));
        }
        return Ok(ScriptValue::Text(trimmed.to_string()));
    }
    let raw = if meta.kind() == ValueKind::Text {
        literal
    } else {
        literal.trim()
    };
    ScriptValue::from_input(raw, &meta.field_type, meta.currency.as_deref())
}

fn assignment_update(
    request: &InteractionEvalRequest,
    assignment: &FieldAssignment,
) -> Result<FieldValueUpdate, String> {
    let column = assignment.column.as_str();
    let meta = column_meta(request, column)?;
    if meta.read_only {
        return Err(format!("field {column} is read-only and cannot be filled"));
    }
    let value = match &assignment.value {
        FieldValueSource::Clear => ScriptValue::Empty,
        FieldValueSource::Literal { value } => literal_script_value(meta, value)?,
        FieldValueSource::Column { column: source } => {
            let source_meta = column_meta(request, source)?;
            check_compatible_columns(column, meta, source, source_meta)?;
            let raw = request.values.get(source).map(String::as_str).unwrap_or_default();
            if is_blank_text(raw) {
                ScriptValue::Empty
            } else {
                literal_script_value(source_meta, raw)?
            }
        }
    };
    Ok(FieldValueUpdate {
        column: column.to_string(),
        value: field_text(meta, value).map_err(|error| format!("field {column}: {error}"))?,
    })
}

// ---------------------------------------------------------------------------
// Steel
// ---------------------------------------------------------------------------

/// What a Steel script asks for.
#[derive(Clone, Debug, PartialEq)]
pub enum InteractionEffect {
    Proceed,
    Cancel { focus_column: Option<String> },
    Block { message: String },
    ShowDialog { dialog_id: String },
    ApplyFields { fields: Vec<FieldSet>, next: AfterSetFields },
}

/// A value `set-field` gives a column, read as the column's type when the
/// effect is applied.
#[derive(Clone, Debug, PartialEq)]
pub struct FieldSet {
    pub column: String,
    pub value: ScriptValueSnapshot,
}

/// A script value, comparable for tests.
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptValueSnapshot {
    Empty,
    Text(String),
    Decimal(Decimal),
    Boolean(bool),
    /// Amount and currency.
    Money(Decimal, String),
}

impl ScriptValueSnapshot {
    fn into_script_value(self) -> Result<ScriptValue, String> {
        Ok(match self {
            Self::Empty => ScriptValue::Empty,
            Self::Text(text) if text.is_empty() => ScriptValue::Empty,
            Self::Text(text) => ScriptValue::Text(text),
            Self::Decimal(value) => ScriptValue::Decimal(value),
            Self::Boolean(value) => ScriptValue::Boolean(value),
            Self::Money(amount, currency) => {
                ScriptValue::Money(crate::iso_money::money_from_decimal(amount, &currency)?)
            }
        })
    }

    fn from_steel(value: &SteelVal) -> Result<Self, String> {
        if let Ok(money) = ScriptMoney::from_steelval(value) {
            let money = money.inner();
            return Ok(Self::Money(
                *money.amount(),
                money.currency().iso_alpha_code.to_string(),
            ));
        }
        if let Ok(decimal) = ScriptDecimal::from_steelval(value) {
            return Ok(Self::Decimal(decimal.get()));
        }
        Ok(match value {
            SteelVal::Void => Self::Empty,
            SteelVal::StringV(text) => Self::Text(text.to_string()),
            SteelVal::BoolV(value) => Self::Boolean(*value),
            SteelVal::IntV(value) => Self::Decimal(Decimal::from(*value as i64)),
            SteelVal::NumV(value) => {
                return Err(format!(
                    "{value} is a floating-point number; write (decimal \"...\") for an exact decimal"
                ));
            }
            value => return Err(format!("{value} cannot be a field value")),
        })
    }
}

type ScriptEffect = SteelValue<InteractionEffect>;
type ScriptFieldSet = SteelValue<FieldSet>;

/// The functions interaction scripts may call beyond the table script ones.
pub const INTERACTION_FUNCTIONS: &[&str] = &[
    "blank?",
    "dialog-choice",
    "dialog-answered?",
    "proceed",
    "cancel",
    "block",
    "show-dialog",
    "set-field",
    "apply-fields",
    "duration-eq",
    "duration-lt",
    "duration-lte",
    "duration-gt",
    "duration-gte",
    "instant-eq",
    "instant-lt",
    "instant-lte",
    "instant-gt",
    "instant-gte",
];

/// What a script reads while it runs. Column inputs are parsed lazily so an
/// unrelated column whose currency or input is not yet filled does not break
/// a script that never reads it.
#[derive(Clone, Debug, Default)]
struct InteractionSteelContext {
    table: String,
    values: HashMap<String, Result<ScriptValue, String>>,
    choices: HashMap<String, String>,
}

impl InteractionSteelContext {
    fn from_request(request: &InteractionEvalRequest) -> Self {
        let mut values = HashMap::with_capacity(request.columns.len());
        for (column, meta) in &request.columns {
            let raw = request.values.get(column).map(String::as_str).unwrap_or_default();
            let parsed = if is_blank_text(raw) {
                Ok(ScriptValue::Empty)
            } else {
                literal_script_value(meta, raw).map_err(|error| format!("column {column}: {error}"))
            };
            values.insert(column.clone(), parsed);
        }
        Self {
            table: request.table_name.clone(),
            values,
            choices: request.choices.clone(),
        }
    }

    fn value(&self, table: &str, column: &str) -> Result<&ScriptValue, String> {
        if table != self.table {
            return Err(format!(
                "Interaction scripts read only their own table, not '{table}.{column}'"
            ));
        }
        self.values
            .get(column)
            .ok_or_else(|| format!("Script requested undeclared column '{table}.{column}'"))?
            .as_ref()
            .map_err(Clone::clone)
    }

    fn blank(&self, table: &str, column: &str) -> Result<bool, String> {
        if table != self.table {
            return Err(format!(
                "Interaction scripts read only their own table, not '{table}.{column}'"
            ));
        }
        match self.values.get(column) {
            None => Err(format!("Script requested undeclared column '{table}.{column}'")),
            Some(Ok(ScriptValue::Empty)) => Ok(true),
            Some(Ok(ScriptValue::Text(text))) => Ok(is_blank_text(text)),
            Some(Ok(_)) => Ok(false),
            Some(Err(_)) => Ok(false),
        }
    }
}

type SharedContext = Arc<RwLock<InteractionSteelContext>>;

fn read_context(context: &SharedContext) -> std::sync::RwLockReadGuard<'_, InteractionSteelContext> {
    match context.read() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn write_context(context: &SharedContext) -> std::sync::RwLockWriteGuard<'_, InteractionSteelContext> {
    match context.write() {
        Ok(guard) => guard,
        Err(poisoned) => poisoned.into_inner(),
    }
}

fn steel_error(message: impl Into<String>) -> steel::SteelErr {
    steel::SteelErr::new(steel::rerrs::ErrorKind::Generic, message.into())
}

fn string_arg(args: &[SteelVal], index: usize, function: &str) -> steel::rvals::Result<String> {
    match args.get(index) {
        Some(SteelVal::StringV(text)) => Ok(text.to_string()),
        Some(other) => Err(steel_error(format!("{function} takes text, got {other}"))),
        None => Err(steel_error(format!("{function} is missing an argument"))),
    }
}

fn effect(effect: InteractionEffect) -> steel::rvals::Result<SteelVal> {
    SteelValue::new(effect).into_steelval()
}

fn register_interaction_functions(vm: &mut Engine, context: SharedContext) {
    vm.register_fn("steel_get_column", {
        let ctx = Arc::clone(&context);
        move |table: String, column: String| -> Result<SteelVal, String> {
            let context = read_context(&ctx);
            context
                .value(&table, &column)?
                .clone()
                .into_steel_value()
                .map_err(|error| error.to_string())
        }
    });
    vm.register_fn("has-var?", {
        let ctx = Arc::clone(&context);
        move |column: String| -> bool {
            let context = read_context(&ctx);
            let table = context.table.clone();
            context.blank(&table, &column).is_ok_and(|blank| !blank)
        }
    });
    for name in [
        "steel_related_aggregate",
        "steel_related_count_rows",
        "steel_related_exists",
    ] {
        vm.register_value(
            name,
            SteelVal::anonymous_boxed_function(Arc::new(
                move |_args: &[SteelVal]| -> steel::rvals::Result<SteelVal> {
                    Err(steel_error(format!("{name} is not available in interaction scripts")))
                },
            )),
        );
    }

    let ctx = Arc::clone(&context);
    vm.register_value(
        "blank?",
        SteelVal::anonymous_boxed_function(Arc::new(move |args: &[SteelVal]| {
            let context = read_context(&ctx);
            let (table, column) = match args.len() {
                1 => (context.table.clone(), string_arg(args, 0, "blank?")?),
                2 => (string_arg(args, 0, "blank?")?, string_arg(args, 1, "blank?")?),
                _ => return Err(steel_error("blank? takes a column, or a table and a column")),
            };
            context
                .blank(&table, &column)
                .map(SteelVal::BoolV)
                .map_err(steel_error)
        })),
    );
    vm.register_fn("dialog-choice", {
        let ctx = Arc::clone(&context);
        move |dialog_id: String| -> SteelVal {
            match read_context(&ctx).choices.get(&dialog_id) {
                Some(button) => SteelVal::StringV(button.clone().into()),
                None => SteelVal::BoolV(false),
            }
        }
    });
    vm.register_fn("dialog-answered?", {
        let ctx = Arc::clone(&context);
        move |dialog_id: String| -> bool { read_context(&ctx).choices.contains_key(&dialog_id) }
    });

    vm.register_value(
        "proceed",
        SteelVal::anonymous_boxed_function(Arc::new(|args: &[SteelVal]| {
            if !args.is_empty() {
                return Err(steel_error("proceed takes no arguments"));
            }
            effect(InteractionEffect::Proceed)
        })),
    );
    vm.register_value(
        "cancel",
        SteelVal::anonymous_boxed_function(Arc::new(|args: &[SteelVal]| {
            let focus_column = match args.len() {
                0 => None,
                1 => Some(string_arg(args, 0, "cancel")?),
                _ => return Err(steel_error("cancel takes at most the column to move to")),
            };
            effect(InteractionEffect::Cancel { focus_column })
        })),
    );
    vm.register_value(
        "block",
        SteelVal::anonymous_boxed_function(Arc::new(|args: &[SteelVal]| {
            if args.len() != 1 {
                return Err(steel_error("block takes the message to show"));
            }
            let message = string_arg(args, 0, "block")?;
            if is_blank_text(&message) {
                return Err(steel_error("block needs a message"));
            }
            effect(InteractionEffect::Block { message })
        })),
    );
    vm.register_value(
        "show-dialog",
        SteelVal::anonymous_boxed_function(Arc::new(|args: &[SteelVal]| {
            if args.len() != 1 {
                return Err(steel_error("show-dialog takes a dialog id"));
            }
            let dialog_id = string_arg(args, 0, "show-dialog")?;
            effect(InteractionEffect::ShowDialog { dialog_id })
        })),
    );
    vm.register_value(
        "set-field",
        SteelVal::anonymous_boxed_function(Arc::new(|args: &[SteelVal]| {
            if args.len() != 2 {
                return Err(steel_error("set-field takes a column and its value"));
            }
            let column = string_arg(args, 0, "set-field")?;
            let value = ScriptValueSnapshot::from_steel(&args[1])
                .map_err(|error| steel_error(format!("set-field {column}: {error}")))?;
            SteelValue::new(FieldSet { column, value }).into_steelval()
        })),
    );
    vm.register_value(
        "apply-fields",
        SteelVal::anonymous_boxed_function(Arc::new(|args: &[SteelVal]| {
            if args.len() != 2 {
                return Err(steel_error(
                    "apply-fields takes a list of set-field values and \"proceed\" or \"stay_on_form\"",
                ));
            }
            let items = Vec::<SteelVal>::from_steelval(&args[0])
                .map_err(|_| steel_error("apply-fields takes a list of set-field values"))?;
            let fields = items
                .iter()
                .map(|item| {
                    ScriptFieldSet::from_steelval(item)
                        .map(SteelValue::into_inner)
                        .map_err(|_| steel_error(format!("{item} is not a set-field value")))
                })
                .collect::<Result<Vec<_>, _>>()?;
            let next = string_arg(args, 1, "apply-fields")?;
            let next = AfterSetFields::parse(&next).ok_or_else(|| {
                steel_error(format!(
                    "apply-fields continues with \"proceed\" or \"stay_on_form\", not \"{next}\""
                ))
            })?;
            effect(InteractionEffect::ApplyFields { fields, next })
        })),
    );
    register_ordered_jiff::<jiff::SignedDuration>(
        vm,
        "duration",
        [
            ("duration-eq", Ordering::is_eq),
            ("duration-lt", Ordering::is_lt),
            ("duration-lte", Ordering::is_le),
            ("duration-gt", Ordering::is_gt),
            ("duration-gte", Ordering::is_ge),
        ],
    );
    register_ordered_jiff::<jiff::Timestamp>(
        vm,
        "instant",
        [
            ("instant-eq", Ordering::is_eq),
            ("instant-lt", Ordering::is_lt),
            ("instant-lte", Ordering::is_le),
            ("instant-gt", Ordering::is_gt),
            ("instant-gte", Ordering::is_ge),
        ],
    );
}

fn register_ordered_jiff<T>(
    vm: &mut Engine,
    kind: &'static str,
    ops: [(&'static str, fn(Ordering) -> bool); 5],
) where
    T: FromStr<Err = jiff::Error> + Ord,
{
    for (name, predicate) in ops {
        vm.register_value(
            name,
            SteelVal::anonymous_boxed_function(Arc::new(move |args: &[SteelVal]| {
                if args.len() != 2 {
                    return Err(steel_error(format!("{name} takes two {kind} values")));
                }
                let left = string_arg(args, 0, name)?;
                let right = string_arg(args, 1, name)?;
                let left = left
                    .trim()
                    .parse::<T>()
                    .map_err(|error| steel_error(format!("{name}: '{left}' is not a {kind}: {error}")))?;
                let right = right
                    .trim()
                    .parse::<T>()
                    .map_err(|error| steel_error(format!("{name}: '{right}' is not a {kind}: {error}")))?;
                Ok(SteelVal::BoolV(predicate(left.cmp(&right))))
            })),
        );
    }
}

/// What a script returned.
#[derive(Clone, Debug, PartialEq)]
pub enum ScriptOutcome {
    Condition(bool),
    Effect(InteractionEffect),
}

struct InteractionRuntime {
    vm: Engine,
    context: SharedContext,
    baseline: GlobalCheckpoint,
}

impl InteractionRuntime {
    fn new() -> Self {
        let context = Arc::new(RwLock::new(InteractionSteelContext::default()));
        let mut vm = Engine::new();
        register_interaction_functions(&mut vm, Arc::clone(&context));
        steel_decimal::FunctionRegistry::register_all(&mut vm);
        crate::steel::money::register(&mut vm);
        let baseline = vm.environment_offset();
        Self {
            vm,
            context,
            baseline,
        }
    }

    fn validate(&mut self, script: &str, table_name: &str) -> Result<String, String> {
        if is_blank_text(script) {
            return Err("The script is empty".into());
        }
        let script = expand_script_reference_shorthand(script, table_name);
        whitelist::validate_script_with_extra_names(&mut self.vm, &script, INTERACTION_FUNCTIONS)
            .map_err(|error| format!("Unsafe Steel script rejected: {error}"))?;
        Ok(script)
    }

    fn run(
        &mut self,
        script: &str,
        table_name: &str,
        context: InteractionSteelContext,
    ) -> Result<ScriptOutcome, String> {
        let script = self.validate(script, table_name)?;
        let _ = self.vm.rollback_to_checkpoint(self.baseline);
        *write_context(&self.context) = context;
        let results = self
            .vm
            .call_function_by_name_with_args("clear-precision", Vec::new())
            .and_then(|_| self.vm.compile_and_run_raw_program(script))
            .map_err(|error| error.to_string());
        let _ = self.vm.rollback_to_checkpoint(self.baseline);
        *write_context(&self.context) = InteractionSteelContext::default();

        let result = results?.pop().unwrap_or(SteelVal::Void);
        if let Ok(effect) = ScriptEffect::from_steelval(&result) {
            return Ok(ScriptOutcome::Effect(effect.into_inner()));
        }
        match result {
            SteelVal::BoolV(value) => Ok(ScriptOutcome::Condition(value)),
            SteelVal::Void => Ok(ScriptOutcome::Condition(false)),
            value => Err(format!(
                "An interaction script returns #true, #false or an effect such as (proceed), not {value}"
            )),
        }
    }
}

fn shared_runtime() -> std::sync::MutexGuard<'static, InteractionRuntime> {
    static RUNTIME: OnceLock<Mutex<InteractionRuntime>> = OnceLock::new();
    let runtime = RUNTIME.get_or_init(|| Mutex::new(InteractionRuntime::new()));
    match runtime.lock() {
        Ok(guard) => guard,
        Err(poisoned) => {
            let mut runtime = poisoned.into_inner();
            *runtime = InteractionRuntime::new();
            runtime
        }
    }
}

/// Checks an interaction script before it is stored: it must expand, and
/// use only the table script builtins and the interaction functions.
pub fn validate_interaction_steel_script(script: &str, table_name: &str) -> Result<(), String> {
    shared_runtime().validate(script, table_name).map(|_| ())
}

/// Runs an interaction script against the form.
pub fn run_interaction_script(
    script: &str,
    request: &InteractionEvalRequest,
) -> Result<ScriptOutcome, String> {
    let context = InteractionSteelContext::from_request(request);
    shared_runtime().run(script, &request.table_name, context)
}

fn string_literal(expr: &ExprKind) -> Option<String> {
    match SteelVal::try_from(expr.clone()) {
        Ok(SteelVal::StringV(text)) => Some(text.to_string()),
        _ => None,
    }
}

fn collect_steel_refs(
    expr: &ExprKind,
    sentinel_table: &str,
    columns: &mut BTreeSet<String>,
    explicit_tables: &mut BTreeSet<String>,
) {
    match expr {
        ExprKind::Atom(_)
        | ExprKind::Define(_)
        | ExprKind::Set(_)
        | ExprKind::Macro(_)
        | ExprKind::SyntaxRules(_)
        | ExprKind::Require(_)
        | ExprKind::Return(_)
        | ExprKind::Quote(_) => {}
        ExprKind::If(node) => {
            collect_steel_refs(&node.test_expr, sentinel_table, columns, explicit_tables);
            collect_steel_refs(&node.then_expr, sentinel_table, columns, explicit_tables);
            collect_steel_refs(&node.else_expr, sentinel_table, columns, explicit_tables);
        }
        ExprKind::Begin(node) => {
            for item in &node.exprs {
                collect_steel_refs(item, sentinel_table, columns, explicit_tables);
            }
        }
        ExprKind::Let(node) => {
            for (_, value) in &node.bindings {
                collect_steel_refs(value, sentinel_table, columns, explicit_tables);
            }
            collect_steel_refs(&node.body_expr, sentinel_table, columns, explicit_tables);
        }
        ExprKind::LambdaFunction(node) => {
            collect_steel_refs(&node.body, sentinel_table, columns, explicit_tables);
        }
        ExprKind::Vector(node) => {
            for item in &node.args {
                collect_steel_refs(item, sentinel_table, columns, explicit_tables);
            }
        }
        ExprKind::List(list) => {
            if let Some(ExprKind::Atom(atom)) = list.args.first() {
                if let Some(name) = atom.ident().map(|ident| ident.to_string()) {
                    match (name.as_str(), list.args.as_slice()) {
                        ("steel_get_column", [_, table, column]) => {
                            if let Some(column) = string_literal(column) {
                                columns.insert(column);
                            }
                            if let Some(table) = string_literal(table) {
                                if table != sentinel_table {
                                    explicit_tables.insert(table);
                                }
                            }
                        }
                        ("blank?", [_, column]) => {
                            if let Some(column) = string_literal(column) {
                                columns.insert(column);
                            }
                        }
                        ("blank?", [_, table, column]) => {
                            if let Some(column) = string_literal(column) {
                                columns.insert(column);
                            }
                            if let Some(table) = string_literal(table) {
                                explicit_tables.insert(table);
                            }
                        }
                        ("has-var?" | "cancel", [_, column]) => {
                            if let Some(column) = string_literal(column) {
                                columns.insert(column);
                            }
                        }
                        ("set-field", [_, column, _]) => {
                            if let Some(column) = string_literal(column) {
                                columns.insert(column);
                            }
                        }
                        _ => {}
                    }
                }
            }
            for item in &list.args {
                collect_steel_refs(item, sentinel_table, columns, explicit_tables);
            }
        }
    }
}

fn inspect_rule_steel(
    rule: &TableInteractionRule,
    table_name: &str,
) -> (BTreeSet<String>, BTreeSet<String>) {
    let mut columns = BTreeSet::new();
    let mut explicit_tables = BTreeSet::new();
    let scripts: Vec<&str> = rule.steel_scripts().collect();
    if scripts.is_empty() {
        return (columns, explicit_tables);
    }
    // Expanding shorthand `@Col` against a sentinel table name lets us tell
    // same-table shorthand apart from explicit `@Table.Col` or
    // `(steel_get_column "Table" "Col")` references.
    let sentinel = format!("__interaction_self_{table_name}__");
    let mut runtime = shared_runtime();
    for script in scripts {
        let expanded = expand_script_reference_shorthand(script, &sentinel);
        if let Ok(ast) = runtime.vm.emit_expanded_ast(&expanded, None) {
            for expr in &ast {
                collect_steel_refs(expr, &sentinel, &mut columns, &mut explicit_tables);
            }
        }
    }
    (columns, explicit_tables)
}

/// Every column display name `rule` references, across both its no-code
/// clauses/continuations and any Steel condition or button scripts.
pub fn all_referenced_columns(rule: &TableInteractionRule, table_name: &str) -> BTreeSet<String> {
    let mut columns: BTreeSet<String> = referenced_columns(rule)
        .into_iter()
        .map(str::to_string)
        .collect();
    let (steel_columns, _) = inspect_rule_steel(rule, table_name);
    columns.extend(steel_columns);
    columns
}

/// Whether any Steel script in `rule` explicitly hardcodes `table_name` (for
/// example `@Orders.Price`, `(steel_get_column "Orders" "Price")`, or
/// `(blank? "Orders" "Price")`). Same-table shorthand such as `@Price` or
/// `(blank? "Price")` does not hardcode the table name.
pub fn rule_explicitly_names_table(rule: &TableInteractionRule, table_name: &str) -> bool {
    let (_, explicit_tables) = inspect_rule_steel(rule, table_name);
    explicit_tables.contains(table_name)
}

// ---------------------------------------------------------------------------
// Stepping
// ---------------------------------------------------------------------------

/// What settling one part of a rule led to.
enum Settled {
    /// The rule is done; go on with the next one.
    Passed,
    Stop(InteractionStepOutcome),
}

fn mark_completed(order: &mut Vec<String>, set: &mut HashSet<String>, rule_name: &str) {
    if set.insert(rule_name.to_string()) {
        order.push(rule_name.to_string());
    }
}

/// The next step of a save or delete. Rules run by position, then by name;
/// a rule that is disabled, for another event or scope, already completed,
/// or waiting on columns that did not change is skipped.
pub fn step_interactions(
    rules: &[TableInteractionRule],
    request: &InteractionEvalRequest,
) -> Result<InteractionStepOutcome, String> {
    let mut completed_order = Vec::with_capacity(request.completed_rules.len() + 1);
    let mut completed = HashSet::with_capacity(request.completed_rules.len() + 1);
    for name in &request.completed_rules {
        mark_completed(&mut completed_order, &mut completed, name);
    }

    if let Some(choice) = &request.pending_choice {
        // A dialog may belong to another rule: the choice settles the rule
        // that showed it.
        let rule = rules
            .iter()
            .find(|rule| rule.name == choice.rule_name)
            .ok_or_else(|| format!("the table has no interaction rule {}", choice.rule_name))?;
        let (_, dialog) = find_dialog(rules, &choice.dialog_id)
            .ok_or_else(|| format!("the table has no dialog {}", choice.dialog_id))?;
        let button = dialog
            .buttons
            .iter()
            .find(|button| button.id == choice.button_id)
            .ok_or_else(|| format!("dialog {} has no button {}", dialog.id, choice.button_id))?;
        match continue_button(rule, &button.continuation, rules, request)? {
            Settled::Stop(outcome) => {
                if matches!(
                    outcome,
                    InteractionStepOutcome::ApplyFields {
                        next: AfterSetFields::Proceed,
                        ..
                    }
                ) {
                    mark_completed(&mut completed_order, &mut completed, &rule.name);
                }
                return Ok(outcome.with_completed_rules(completed_order));
            }
            Settled::Passed => {
                mark_completed(&mut completed_order, &mut completed, &rule.name);
            }
        }
    }

    let mut ordered: Vec<&TableInteractionRule> = rules.iter().collect();
    ordered.sort_by(|left, right| {
        left.position
            .cmp(&right.position)
            .then_with(|| left.name.cmp(&right.name))
    });
    for rule in ordered {
        if !applies(rule, request) || completed.contains(rule.name.as_str()) {
            continue;
        }
        let context = |error: String| format!("interaction rule {}: {error}", rule.name);
        match check_rule(rule, rules, request).map_err(context)? {
            Settled::Passed => {}
            Settled::Stop(outcome) => {
                if matches!(
                    outcome,
                    InteractionStepOutcome::ApplyFields {
                        next: AfterSetFields::Proceed,
                        ..
                    }
                ) {
                    mark_completed(&mut completed_order, &mut completed, &rule.name);
                }
                return Ok(outcome.with_completed_rules(completed_order));
            }
        }
    }
    Ok(InteractionStepOutcome::Proceed {
        completed_rules: completed_order,
    })
}

fn applies(rule: &TableInteractionRule, request: &InteractionEvalRequest) -> bool {
    if !rule.enabled || rule.event != request.event {
        return false;
    }
    if rule.event == InteractionTriggerEvent::BeforeSave && !rule.save_scope.covers(request.is_new_row) {
        return false;
    }
    request.is_new_row
        || rule.only_when_changed_columns.is_empty()
        || rule
            .only_when_changed_columns
            .iter()
            .any(|column| column_changed(request, column))
}

fn check_rule(
    rule: &TableInteractionRule,
    rules: &[TableInteractionRule],
    request: &InteractionEvalRequest,
) -> Result<Settled, String> {
    let show = || {
        Settled::Stop(InteractionStepOutcome::ShowDialog {
            rule_name: rule.name.clone(),
            dialog: render_dialog(&rule.dialog, request),
            completed_rules: Vec::new(),
        })
    };
    match &rule.condition {
        InteractionCondition::Simple(group) => {
            let env = ConditionEnv {
                columns: &request.columns,
                values: &request.values,
            };
            Ok(if evaluate_condition_group(group, &env)? {
                show()
            } else {
                Settled::Passed
            })
        }
        InteractionCondition::Steel { script } => match run_interaction_script(script, request)? {
            ScriptOutcome::Condition(true) => Ok(show()),
            ScriptOutcome::Condition(false) => Ok(Settled::Passed),
            ScriptOutcome::Effect(effect) => apply_effect(rule, effect, rules, request),
        },
    }
}

fn continue_button(
    rule: &TableInteractionRule,
    continuation: &ButtonContinuation,
    rules: &[TableInteractionRule],
    request: &InteractionEvalRequest,
) -> Result<Settled, String> {
    let rule_name = rule.name.clone();
    Ok(match continuation {
        ButtonContinuation::Proceed => Settled::Passed,
        ButtonContinuation::Cancel { focus_column } => Settled::Stop(InteractionStepOutcome::Cancel {
            rule_name,
            focus_column: focus_column.clone(),
            completed_rules: Vec::new(),
        }),
        ButtonContinuation::SetFields { assignments, next } => {
            Settled::Stop(InteractionStepOutcome::ApplyFields {
                rule_name,
                values: assignments
                    .iter()
                    .map(|assignment| assignment_update(request, assignment))
                    .collect::<Result<_, _>>()?,
                next: *next,
                completed_rules: Vec::new(),
            })
        }
        ButtonContinuation::OpenDialog { dialog_id } => {
            return apply_effect(
                rule,
                InteractionEffect::ShowDialog {
                    dialog_id: dialog_id.clone(),
                },
                rules,
                request,
            );
        }
        ButtonContinuation::Steel { script } => match run_interaction_script(script, request)? {
            ScriptOutcome::Effect(effect) => return apply_effect(rule, effect, rules, request),
            ScriptOutcome::Condition(_) => {
                return Err(format!(
                    "the script of a button in rule {rule_name} returns an effect such as (proceed)"
                ));
            }
        },
    })
}

fn apply_effect(
    rule: &TableInteractionRule,
    effect: InteractionEffect,
    rules: &[TableInteractionRule],
    request: &InteractionEvalRequest,
) -> Result<Settled, String> {
    let rule_name = rule.name.clone();
    Ok(match effect {
        InteractionEffect::Proceed => Settled::Passed,
        InteractionEffect::Cancel { focus_column } => {
            if let Some(column) = &focus_column {
                column_meta(request, column)?;
            }
            Settled::Stop(InteractionStepOutcome::Cancel {
                rule_name,
                focus_column,
                completed_rules: Vec::new(),
            })
        }
        InteractionEffect::Block { message } => Settled::Stop(InteractionStepOutcome::Block {
            rule_name,
            message,
            completed_rules: Vec::new(),
        }),
        InteractionEffect::ShowDialog { dialog_id } => {
            let (_, dialog) = find_dialog(rules, &dialog_id)
                .ok_or_else(|| format!("the table has no dialog {dialog_id}"))?;
            Settled::Stop(InteractionStepOutcome::ShowDialog {
                rule_name,
                dialog: render_dialog(dialog, request),
                completed_rules: Vec::new(),
            })
        }
        InteractionEffect::ApplyFields { fields, next } => {
            let mut seen = HashSet::new();
            let mut values = Vec::with_capacity(fields.len());
            for field in fields {
                if !seen.insert(field.column.clone()) {
                    return Err(format!("field {} is filled twice", field.column));
                }
                let meta = column_meta(request, &field.column)?;
                if meta.read_only {
                    return Err(format!(
                        "field {} is read-only and cannot be filled",
                        field.column
                    ));
                }
                let value = field
                    .value
                    .into_script_value()
                    .and_then(|value| field_text(meta, value))
                    .map_err(|error| format!("field {}: {error}", field.column))?;
                values.push(FieldValueUpdate {
                    column: field.column,
                    value,
                });
            }
            Settled::Stop(InteractionStepOutcome::ApplyFields {
                rule_name,
                values,
                next,
                completed_rules: Vec::new(),
            })
        }
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::field_type::{FieldPrecision, FieldType};
    use crate::interaction::{DialogButton, InteractionSaveScope};

    fn meta(field_type: FieldType) -> ColumnEvalMeta {
        ColumnEvalMeta::new(field_type, None)
    }

    fn columns() -> HashMap<String, ColumnEvalMeta> {
        HashMap::from([
            ("PC".into(), ColumnEvalMeta::new(FieldType::Money, Some("EUR".into()))),
            ("NC".into(), ColumnEvalMeta::new(FieldType::Money, Some("EUR".into()))),
            ("Qty".into(), meta(FieldType::Numeric)),
            ("Count".into(), meta(FieldType::Int)),
            ("Paid".into(), meta(FieldType::Boolean)),
            ("Due".into(), meta(FieldType::Date)),
            ("At".into(), meta(FieldType::RawDateTime(FieldPrecision::default()))),
            ("Note".into(), meta(FieldType::Text)),
            ("Wait".into(), meta(FieldType::Duration(FieldPrecision::default()))),
            ("Every".into(), meta(FieldType::Period)),
        ])
    }

    fn values(pairs: &[(&str, &str)]) -> HashMap<String, String> {
        pairs
            .iter()
            .map(|(column, value)| (column.to_string(), value.to_string()))
            .collect()
    }

    fn leaf(column: &str, operator: ConditionOperator, rhs: Option<ConditionOperand>) -> ConditionNode {
        ConditionNode::Leaf(ConditionClause {
            column: column.into(),
            operator,
            rhs,
        })
    }

    fn lit(value: &str) -> Option<ConditionOperand> {
        Some(ConditionOperand::Literal { value: value.into() })
    }

    fn col(column: &str) -> Option<ConditionOperand> {
        Some(ConditionOperand::Column { column: column.into() })
    }

    fn holds(node: ConditionNode, form: &[(&str, &str)]) -> Result<bool, String> {
        let columns = columns();
        let values = values(form);
        evaluate_condition_group(
            &ConditionGroup {
                combinator: ConditionCombinator::All,
                items: vec![node],
            },
            &ConditionEnv {
                columns: &columns,
                values: &values,
            },
        )
    }

    fn empty_or_zero(column: &str) -> ConditionNode {
        ConditionNode::Group(ConditionGroup {
            combinator: ConditionCombinator::Any,
            items: vec![
                leaf(column, ConditionOperator::IsEmpty, None),
                leaf(column, ConditionOperator::Equals, lit("0")),
            ],
        })
    }

    #[test]
    fn empty_or_zero_is_composed_from_atoms() {
        assert_eq!(holds(empty_or_zero("PC"), &[]), Ok(true));
        assert_eq!(holds(empty_or_zero("PC"), &[("PC", "  ")]), Ok(true));
        assert_eq!(holds(empty_or_zero("PC"), &[("PC", "0.00")]), Ok(true));
        assert_eq!(holds(empty_or_zero("PC"), &[("PC", "-0")]), Ok(true));
        assert_eq!(holds(empty_or_zero("PC"), &[("PC", "0.01")]), Ok(false));
        assert_eq!(holds(empty_or_zero("Qty"), &[("Qty", "0.000")]), Ok(true));
    }

    #[test]
    fn numbers_and_money_compare_exactly() {
        let cases = [
            (leaf("Qty", ConditionOperator::GreaterThan, lit("1.5")), "1.50000000000000000001", true),
            (leaf("Qty", ConditionOperator::LessThanOrEqual, lit("10")), "10.000", true),
            (leaf("Qty", ConditionOperator::Equals, lit("0.1")), "0.10", true),
            (leaf("Count", ConditionOperator::NotEquals, lit("3")), "3", false),
            (leaf("PC", ConditionOperator::LessThan, lit("10 EUR")), "9.99", true),
            (leaf("PC", ConditionOperator::GreaterThanOrEqual, lit("10")), "9.999", false),
        ];
        for (node, value, expected) in cases {
            let column = match &node {
                ConditionNode::Leaf(clause) => clause.column.clone(),
                ConditionNode::Group(_) => unreachable!(),
            };
            assert_eq!(holds(node, &[(column.as_str(), value)]), Ok(expected), "{column} {value}");
        }
        assert!(holds(leaf("PC", ConditionOperator::Equals, lit("10 USD")), &[("PC", "10")]).is_err());
        assert!(holds(leaf("Qty", ConditionOperator::Equals, lit("ten")), &[("Qty", "1")]).is_err());
    }

    #[test]
    fn columns_compare_with_columns() {
        let below = leaf("PC", ConditionOperator::LessThan, col("NC"));
        assert_eq!(holds(below.clone(), &[("PC", "5"), ("NC", "7.50")]), Ok(true));
        assert_eq!(holds(below.clone(), &[("PC", "8"), ("NC", "7.50")]), Ok(false));
        assert_eq!(holds(below, &[("PC", "5")]), Ok(false), "an empty side never orders");
        let same = leaf("PC", ConditionOperator::Equals, col("NC"));
        assert_eq!(holds(same.clone(), &[]), Ok(true), "two empty columns are equal");
        assert_eq!(holds(same.clone(), &[("PC", "1")]), Ok(false));
        assert_eq!(holds(same, &[("PC", "1.0"), ("NC", "1.00")]), Ok(true));
        assert!(holds(leaf("PC", ConditionOperator::Equals, col("Qty")), &[]).is_err());
    }

    #[test]
    fn booleans_text_and_temporal_values() {
        assert_eq!(holds(leaf("Paid", ConditionOperator::Equals, lit("yes")), &[("Paid", "TRUE")]), Ok(true));
        assert_eq!(holds(leaf("Paid", ConditionOperator::NotEquals, lit("1")), &[("Paid", "f")]), Ok(true));
        assert!(holds(leaf("Paid", ConditionOperator::LessThan, lit("1")), &[("Paid", "f")]).is_err());
        assert_eq!(
            holds(leaf("Note", ConditionOperator::Contains, lit("RUSH")), &[("Note", "please rush it")]),
            Ok(true)
        );
        assert_eq!(holds(leaf("Note", ConditionOperator::Contains, lit("x")), &[]), Ok(false));
        assert_eq!(
            holds(leaf("Due", ConditionOperator::LessThan, lit("2026-02-01")), &[("Due", "2026-01-31")]),
            Ok(true)
        );
        assert_eq!(
            holds(leaf("At", ConditionOperator::GreaterThan, lit("2026-01-01T08:00")), &[("At", "2026-01-01T08:00:01")]),
            Ok(true)
        );
        assert_eq!(
            holds(leaf("Wait", ConditionOperator::GreaterThan, lit("PT1H")), &[("Wait", "PT61M")]),
            Ok(true)
        );
        assert_eq!(holds(leaf("Every", ConditionOperator::Equals, lit("P1M")), &[("Every", " P1M ")]), Ok(true));
        assert!(holds(leaf("Every", ConditionOperator::LessThan, lit("P1M")), &[("Every", "P1M")]).is_err());
        assert!(holds(leaf("Due", ConditionOperator::Equals, lit("31.1.2026")), &[]).is_err());
        assert!(holds(leaf("Missing", ConditionOperator::IsEmpty, None), &[]).is_err());
    }

    #[test]
    fn dialog_text_shows_typed_values() {
        let columns = columns();
        let values = values(&[("PC", "10.5"), ("Note", "{x}"), ("Due", "2026-01-31")]);
        assert_eq!(
            interpolate_dialog_text("Price {PC} for {Note} due {Due}, {{literal}} {Unknown} {", &values, &columns),
            "Price 10.50 for {x} due 2026-01-31, {literal} {Unknown} {"
        );
        assert_eq!(interpolate_dialog_text("{Qty} left", &values, &columns), " left");
    }

    fn button(id: &str, continuation: ButtonContinuation) -> DialogButton {
        DialogButton {
            id: id.into(),
            label: id.into(),
            variant: ButtonVariant::Default,
            continuation,
        }
    }

    fn dialog(id: &str, buttons: Vec<DialogButton>) -> InteractionDialog {
        InteractionDialog {
            id: id.into(),
            title: "Price is {PC}".into(),
            body: String::new(),
            tone: DialogTone::Warning,
            buttons,
        }
    }

    fn zero_price_rule() -> TableInteractionRule {
        TableInteractionRule {
            name: "zero price".into(),
            description: String::new(),
            enabled: true,
            position: 0,
            event: InteractionTriggerEvent::BeforeSave,
            save_scope: InteractionSaveScope::Both,
            only_when_changed_columns: Vec::new(),
            condition: InteractionCondition::Simple(ConditionGroup {
                combinator: ConditionCombinator::All,
                items: vec![empty_or_zero("PC")],
            }),
            dialog: dialog(
                "zero-price",
                vec![
                    button("save", ButtonContinuation::Proceed),
                    button(
                        "fix",
                        ButtonContinuation::Cancel {
                            focus_column: Some("PC".into()),
                        },
                    ),
                    button(
                        "copy",
                        ButtonContinuation::SetFields {
                            assignments: vec![
                                FieldAssignment {
                                    column: "PC".into(),
                                    value: FieldValueSource::Column { column: "NC".into() },
                                },
                                FieldAssignment {
                                    column: "Note".into(),
                                    value: FieldValueSource::Clear,
                                },
                                FieldAssignment {
                                    column: "Qty".into(),
                                    value: FieldValueSource::Literal { value: " 1.50 ".into() },
                                },
                            ],
                            next: AfterSetFields::Proceed,
                        },
                    ),
                    button(
                        "why",
                        ButtonContinuation::OpenDialog {
                            dialog_id: "explain".into(),
                        },
                    ),
                ],
            ),
            extra_dialogs: vec![dialog(
                "explain",
                vec![button("back", ButtonContinuation::OpenDialog { dialog_id: "zero-price".into() })],
            )],
        }
    }

    fn request(form: &[(&str, &str)]) -> InteractionEvalRequest {
        InteractionEvalRequest {
            table_name: "Items".into(),
            event: InteractionTriggerEvent::BeforeSave,
            is_new_row: false,
            columns: columns(),
            values: values(form),
            original_values: HashMap::new(),
            completed_rules: Vec::new(),
            choices: HashMap::new(),
            pending_choice: None,
        }
    }

    fn press(mut request: InteractionEvalRequest, dialog_id: &str, button_id: &str) -> InteractionEvalRequest {
        request.choices.insert(dialog_id.into(), button_id.into());
        request.pending_choice = Some(PendingDialogChoice {
            rule_name: "zero price".into(),
            dialog_id: dialog_id.into(),
            button_id: button_id.into(),
        });
        request
    }

    fn shown_dialog(outcome: InteractionStepOutcome) -> RenderedDialog {
        match outcome {
            InteractionStepOutcome::ShowDialog { dialog, .. } => dialog,
            other => panic!("expected a dialog, got {other:?}"),
        }
    }

    fn proceed(completed: &[&str]) -> InteractionStepOutcome {
        InteractionStepOutcome::Proceed {
            completed_rules: completed.iter().map(|name| (*name).to_string()).collect(),
        }
    }

    #[test]
    fn a_met_condition_shows_its_dialog_and_buttons_continue() {
        let rules = vec![zero_price_rule()];
        assert_eq!(step_interactions(&rules, &request(&[("PC", "12")])), Ok(proceed(&[])));

        let asked = request(&[("PC", "0"), ("NC", "7.5"), ("Note", "n")]);
        let outcome = step_interactions(&rules, &asked).unwrap();
        assert!(outcome.completed_rules().is_empty());
        let dialog = shown_dialog(outcome);
        assert_eq!(dialog.id, "zero-price");
        assert_eq!(dialog.title, "Price is 0.00");
        assert_eq!(dialog.buttons.len(), 4);

        assert_eq!(
            step_interactions(&rules, &press(asked.clone(), "zero-price", "save")),
            Ok(proceed(&["zero price"]))
        );
        assert_eq!(
            step_interactions(&rules, &press(asked.clone(), "zero-price", "fix")),
            Ok(InteractionStepOutcome::Cancel {
                rule_name: "zero price".into(),
                focus_column: Some("PC".into()),
                completed_rules: Vec::new(),
            })
        );
        assert_eq!(
            step_interactions(&rules, &press(asked.clone(), "zero-price", "copy")),
            Ok(InteractionStepOutcome::ApplyFields {
                rule_name: "zero price".into(),
                values: vec![
                    FieldValueUpdate { column: "PC".into(), value: "7.50".into() },
                    FieldValueUpdate { column: "Note".into(), value: String::new() },
                    FieldValueUpdate { column: "Qty".into(), value: "1.50".into() },
                ],
                next: AfterSetFields::Proceed,
                completed_rules: vec!["zero price".into()],
            })
        );
        let explain_outcome = step_interactions(&rules, &press(asked.clone(), "zero-price", "why")).unwrap();
        assert!(explain_outcome.completed_rules().is_empty());
        assert_eq!(shown_dialog(explain_outcome).id, "explain");
        let back = shown_dialog(step_interactions(&rules, &press(asked.clone(), "explain", "back")).unwrap());
        assert_eq!(back.id, "zero-price");
        assert!(step_interactions(&rules, &press(asked, "zero-price", "nope")).is_err());
    }

    #[test]
    fn completed_disabled_and_out_of_scope_rules_are_skipped() {
        let asked = request(&[("PC", "0")]);
        let mut completed = asked.clone();
        completed.completed_rules.push("zero price".into());
        assert_eq!(step_interactions(&[zero_price_rule()], &completed), Ok(proceed(&["zero price"])));

        let mut disabled = zero_price_rule();
        disabled.enabled = false;
        assert_eq!(step_interactions(&[disabled], &asked), Ok(proceed(&[])));

        let mut create_only = zero_price_rule();
        create_only.save_scope = InteractionSaveScope::Create;
        assert_eq!(step_interactions(&[create_only.clone()], &asked), Ok(proceed(&[])));
        let mut new_row = asked.clone();
        new_row.is_new_row = true;
        assert!(matches!(
            step_interactions(&[create_only], &new_row),
            Ok(InteractionStepOutcome::ShowDialog { .. })
        ));

        let mut deleting = asked.clone();
        deleting.event = InteractionTriggerEvent::BeforeDelete;
        assert_eq!(step_interactions(&[zero_price_rule()], &deleting), Ok(proceed(&[])));

        let mut on_change = zero_price_rule();
        on_change.only_when_changed_columns = vec!["PC".into()];
        let mut unchanged = asked.clone();
        unchanged.original_values = values(&[("PC", "0.00")]);
        assert_eq!(step_interactions(&[on_change.clone()], &unchanged), Ok(proceed(&[])));
        let mut changed = asked;
        changed.original_values = values(&[("PC", "5")]);
        assert!(matches!(
            step_interactions(&[on_change], &changed),
            Ok(InteractionStepOutcome::ShowDialog { .. })
        ));
    }

    #[test]
    fn rules_run_by_position_then_name() {
        let mut late = zero_price_rule();
        late.name = "a late".into();
        late.position = 5;
        late.dialog.id = "late".into();
        late.extra_dialogs.clear();
        late.dialog.buttons.truncate(1);
        let mut early = zero_price_rule();
        early.name = "b early".into();
        early.position = 1;
        early.dialog.id = "early".into();
        early.extra_dialogs.clear();
        early.dialog.buttons.truncate(1);
        let rules = vec![late, early];
        let asked = request(&[("PC", "0")]);
        assert_eq!(shown_dialog(step_interactions(&rules, &asked).unwrap()).id, "early");
        let mut next = asked;
        next.choices.insert("early".into(), "save".into());
        next.pending_choice = Some(PendingDialogChoice {
            rule_name: "b early".into(),
            dialog_id: "early".into(),
            button_id: "save".into(),
        });
        let second = step_interactions(&rules, &next).unwrap();
        assert_eq!(second.completed_rules(), &["b early"]);
        assert_eq!(shown_dialog(second).id, "late");
    }

    fn steel_rule(condition: &str, button_script: &str) -> TableInteractionRule {
        let mut rule = zero_price_rule();
        rule.condition = InteractionCondition::Steel {
            script: condition.into(),
        };
        rule.dialog.buttons.push(button(
            "script",
            ButtonContinuation::Steel {
                script: button_script.into(),
            },
        ));
        rule
    }

    #[test]
    fn steel_conditions_read_typed_columns() {
        let condition = "(or (blank? \"PC\") (money-eq @PC (money-new \"EUR\" (decimal \"0\"))))";
        let rules = vec![steel_rule(condition, "(proceed)")];
        assert!(matches!(
            step_interactions(&rules, &request(&[("PC", "0.00")])),
            Ok(InteractionStepOutcome::ShowDialog { .. })
        ));
        assert!(matches!(step_interactions(&rules, &request(&[])), Ok(InteractionStepOutcome::ShowDialog { .. })));
        assert_eq!(step_interactions(&rules, &request(&[("PC", "3")])), Ok(proceed(&[])));

        let decimal = vec![steel_rule("(decimal-gt @Qty (decimal \"1.5\"))", "(proceed)")];
        assert!(matches!(
            step_interactions(&decimal, &request(&[("Qty", "2")])),
            Ok(InteractionStepOutcome::ShowDialog { .. })
        ));
        assert_eq!(step_interactions(&decimal, &request(&[("Qty", "1.5")])), Ok(proceed(&[])));
    }

    #[test]
    fn steel_conditions_may_return_effects() {
        let blocking = vec![steel_rule("(if (blank? \"Note\") (block \"Write a note\") #false)", "(proceed)")];
        assert_eq!(
            step_interactions(&blocking, &request(&[])),
            Ok(InteractionStepOutcome::Block {
                rule_name: "zero price".into(),
                message: "Write a note".into(),
                completed_rules: Vec::new(),
            })
        );
        let cancelling = vec![steel_rule("(cancel \"Note\")", "(proceed)")];
        assert_eq!(
            step_interactions(&cancelling, &request(&[])),
            Ok(InteractionStepOutcome::Cancel {
                rule_name: "zero price".into(),
                focus_column: Some("Note".into()),
                completed_rules: Vec::new(),
            })
        );
        let unknown_focus = vec![steel_rule("(cancel \"Nope\")", "(proceed)")];
        assert!(step_interactions(&unknown_focus, &request(&[])).is_err());
        let text = vec![steel_rule("\"yes\"", "(proceed)")];
        assert!(step_interactions(&text, &request(&[])).is_err());
    }

    #[test]
    fn steel_buttons_return_effects_and_read_choices() {
        let script = "(if (equal? (dialog-choice \"zero-price\") \"script\") \
            (apply-fields (list (set-field \"PC\" (money-new \"EUR\" (decimal \"2.5\"))) (set-field \"Count\" 3) (set-field \"Note\" (void))) \"stay_on_form\") \
            (cancel))";
        let rules = vec![steel_rule("#true", script)];
        let pressed = press(request(&[("Note", "x")]), "zero-price", "script");
        assert_eq!(
            step_interactions(&rules, &pressed),
            Ok(InteractionStepOutcome::ApplyFields {
                rule_name: "zero price".into(),
                values: vec![
                    FieldValueUpdate { column: "PC".into(), value: "2.50".into() },
                    FieldValueUpdate { column: "Count".into(), value: "3".into() },
                    FieldValueUpdate { column: "Note".into(), value: String::new() },
                ],
                next: AfterSetFields::StayOnForm,
                completed_rules: Vec::new(),
            })
        );

        let wrong_currency = vec![steel_rule(
            "#true",
            "(apply-fields (list (set-field \"PC\" (money-new \"USD\" 1))) \"proceed\")",
        )];
        assert!(step_interactions(&wrong_currency, &press(request(&[]), "zero-price", "script")).is_err());

        let answered = vec![steel_rule("#true", "(if (dialog-answered? \"explain\") (proceed) (show-dialog \"explain\"))")];
        let first = press(request(&[]), "zero-price", "script");
        assert_eq!(shown_dialog(step_interactions(&answered, &first).unwrap()).id, "explain");
        let mut again = first;
        again.choices.insert("explain".into(), "back".into());
        assert_eq!(step_interactions(&answered, &again), Ok(proceed(&["zero price"])));

        let boolean = vec![steel_rule("#true", "#true")];
        assert!(step_interactions(&boolean, &press(request(&[]), "zero-price", "script")).is_err());
    }

    #[test]
    fn scripts_are_sandboxed() {
        assert_eq!(validate_interaction_steel_script("(proceed)", "Items"), Ok(()));
        assert_eq!(
            validate_interaction_steel_script("(if (blank? \"Items\" \"PC\") (cancel \"PC\") (proceed))", "Items"),
            Ok(())
        );
        assert!(validate_interaction_steel_script("", "Items").is_err());
        assert!(validate_interaction_steel_script("(define x 1)", "Items").is_err());
        assert!(validate_interaction_steel_script("(display \"hi\")", "Items").is_err());
        assert!(validate_interaction_steel_script("(decimal-gt @Qty 1.5)", "Items").is_err());
        let foreign = vec![steel_rule("(blank? \"Other\" \"PC\")", "(proceed)")];
        assert!(step_interactions(&foreign, &request(&[])).is_err());
    }

    #[test]
    fn converted_conditions_agree_with_the_evaluator() {
        let mut cols = columns();
        cols.insert(
            "UpdatedAt".into(),
            meta(FieldType::Instant(FieldPrecision::default())),
        );
        let group = ConditionGroup {
            combinator: ConditionCombinator::Any,
            items: vec![
                empty_or_zero("PC"),
                leaf("PC", ConditionOperator::GreaterThan, col("NC")),
                leaf("Wait", ConditionOperator::GreaterThan, lit("PT1H")),
                leaf("UpdatedAt", ConditionOperator::GreaterThan, lit("2026-01-01T00:00:00Z")),
                ConditionNode::Group(ConditionGroup {
                    combinator: ConditionCombinator::All,
                    items: vec![
                        leaf("Note", ConditionOperator::Contains, lit("rush")),
                        leaf("Paid", ConditionOperator::NotEquals, lit("yes")),
                        leaf("Due", ConditionOperator::LessThan, lit("2026-02-01")),
                        leaf("Qty", ConditionOperator::GreaterThanOrEqual, lit("1.5")),
                    ],
                }),
            ],
        };
        let script = crate::interaction::condition_to_steel("Items", &group, &cols).unwrap();
        let forms: &[&[(&str, &str)]] = &[
            &[],
            &[("PC", "0")],
            &[("PC", "5"), ("NC", "4")],
            &[("PC", "5"), ("NC", "6")],
            &[("PC", "5"), ("Wait", "PT61M")],
            &[("PC", "5"), ("Wait", "PT59M")],
            &[("PC", "5"), ("UpdatedAt", "2026-01-01T00:00:00.5Z")],
            &[("PC", "5"), ("Note", "RUSH order"), ("Due", "2026-01-15"), ("Qty", "2")],
            &[("PC", "5"), ("Note", "RUSH order"), ("Paid", "yes"), ("Due", "2026-01-15"), ("Qty", "2")],
            &[("PC", "5"), ("Note", "RUSH order"), ("Due", "2026-03-15"), ("Qty", "2")],
            &[("PC", "5"), ("Note", "RUSH order"), ("Due", "2026-01-15")],
        ];
        for form in forms {
            let mut request = request(form);
            request.columns = cols.clone();
            let expected = evaluate_condition_group(
                &group,
                &ConditionEnv {
                    columns: &cols,
                    values: &request.values,
                },
            )
            .unwrap();
            assert_eq!(
                run_interaction_script(&script, &request),
                Ok(ScriptOutcome::Condition(expected)),
                "{form:?}\n{script}"
            );
        }
    }

    #[test]
    fn read_only_link_and_enum_checks_hold_at_runtime() {
        let mut req = request(&[("PC", "0"), ("Note", "hello")]);
        req.columns.insert(
            "Total".into(),
            ColumnEvalMeta::new(FieldType::Money, Some("EUR".into())).with_read_only(true),
        );
        req.columns.insert(
            "Stage".into(),
            meta(FieldType::parse("enum_ledger(draft, sent)").unwrap()),
        );
        req.columns.insert(
            "Customer".into(),
            meta(FieldType::Link("Customers".into())),
        );
        let fill_total = steel_rule(
            "#true",
            "(apply-fields (list (set-field \"Total\" (money-new \"EUR\" (decimal \"1\")))) \"proceed\")",
        );
        assert!(step_interactions(&[fill_total], &press(req.clone(), "zero-price", "script")).is_err());

        let bad_enum = steel_rule(
            "#true",
            "(apply-fields (list (set-field \"Stage\" \"bogus\")) \"proceed\")",
        );
        assert!(step_interactions(&[bad_enum], &press(req.clone(), "zero-price", "script")).is_err());

        let good_enum = steel_rule(
            "#true",
            "(apply-fields (list (set-field \"Stage\" \"sent\")) \"proceed\")",
        );
        assert!(matches!(
            step_interactions(&[good_enum], &press(req, "zero-price", "script")),
            Ok(InteractionStepOutcome::ApplyFields { .. })
        ));
    }

    #[test]
    fn steel_reference_inspection_finds_columns_and_explicit_table_names() {
        let shorthand = steel_rule("(money-eq @PC (money-new \"EUR\" (decimal \"0\")))", "(cancel \"Note\")");
        let cols = all_referenced_columns(&shorthand, "Items");
        assert!(cols.contains("PC"));
        assert!(cols.contains("Note"));
        assert!(!rule_explicitly_names_table(&shorthand, "Items"));

        let explicit_get = steel_rule(
            "(money-eq (steel_get_column \"Items\" \"PC\") (money-new \"EUR\" (decimal \"0\")))",
            "(proceed)",
        );
        assert!(rule_explicitly_names_table(&explicit_get, "Items"));

        let explicit_shorthand = steel_rule("(blank? \"Items\" \"Note\")", "(proceed)");
        assert!(rule_explicitly_names_table(&explicit_shorthand, "Items"));
        assert!(all_referenced_columns(&explicit_shorthand, "Items").contains("Note"));
    }

    #[test]
    fn outcomes_are_tagged_json() {
        let outcome = InteractionStepOutcome::Cancel {
            rule_name: "r".into(),
            focus_column: None,
            completed_rules: Vec::new(),
        };
        assert_eq!(
            serde_json::to_value(&outcome).unwrap(),
            serde_json::json!({ "kind": "cancel", "rule_name": "r" })
        );
        let with_completed = InteractionStepOutcome::Proceed {
            completed_rules: vec!["r".into()],
        };
        assert_eq!(
            serde_json::to_value(&with_completed).unwrap(),
            serde_json::json!({ "kind": "proceed", "completed_rules": ["r"] })
        );
        let request: InteractionEvalRequest = serde_json::from_value(serde_json::json!({
            "table_name": "Items",
            "event": "before_save",
            "is_new_row": true,
            "columns": { "PC": { "field_type": "money", "currency": "EUR" } },
            "values": { "PC": "0" },
        }))
        .unwrap();
        assert!(matches!(
            step_interactions(&[zero_price_rule()], &request),
            Ok(InteractionStepOutcome::ShowDialog { .. })
        ));
    }
}

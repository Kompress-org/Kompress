//! Interactive dialogs and triggers: rules a table keeps that may stop a save
//! or a delete, ask the user what to do, and act on the answer.
//!
//! A rule has a condition and a dialog. When the condition is met the dialog
//! is shown, and each of its buttons says what happens next: go on, cancel,
//! fill fields, open another dialog, or run a Steel script. Tables and columns
//! are named by the display names people see, so the rules read the same on
//! the server, in both clients and in a blueprint.
//!
//! This module is the typed form of `kompress.table_interaction` and checks
//! what needs no catalog. Evaluating rules against a row lives in
//! [`crate::interaction_eval`].

use std::collections::{BTreeSet, HashMap, HashSet};

use serde::{Deserialize, Serialize};

use crate::field_type::FieldType;
use crate::proto::kompress::common::Empty;
use crate::proto::kompress::table_interaction as proto;
use crate::proto::kompress::table_interaction::{
    button_continuation, condition_node, condition_operand, field_value_source,
    interaction_condition,
};

/// Declares how a domain enum maps to its protobuf enum and to its JSON text.
/// Every domain variant has a protobuf variant of the same name; the
/// protobuf `Unspecified` has none and is rejected.
macro_rules! proto_enum {
    ($domain:ident => $proto:ident, $label:literal { $($variant:ident => $text:literal,)+ }) => {
        impl $domain {
            pub const ALL: &'static [Self] = &[$(Self::$variant,)+];

            pub const fn as_str(self) -> &'static str {
                match self {
                    $(Self::$variant => $text,)+
                }
            }

            pub fn parse(value: &str) -> Option<Self> {
                Self::ALL.iter().copied().find(|known| known.as_str() == value)
            }

            pub fn to_proto(self) -> proto::$proto {
                match self {
                    $(Self::$variant => proto::$proto::$variant,)+
                }
            }

            pub fn from_proto(value: i32) -> Result<Self, String> {
                match proto::$proto::try_from(value) {
                    $(Ok(proto::$proto::$variant) => Ok(Self::$variant),)+
                    Ok(proto::$proto::Unspecified) | Err(_) => {
                        Err(format!("{} {} is unknown", $label, value))
                    }
                }
            }
        }

        impl std::fmt::Display for $domain {
            fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
                f.write_str(self.as_str())
            }
        }
    };
}

/// When a rule is checked.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InteractionTriggerEvent {
    BeforeSave,
    BeforeDelete,
}

proto_enum!(InteractionTriggerEvent => InteractionTriggerEvent, "interaction trigger event" {
    BeforeSave => "before_save",
    BeforeDelete => "before_delete",
});

/// Which saves a `before_save` rule is checked on.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum InteractionSaveScope {
    #[default]
    Both,
    /// Only when a new row is saved.
    Create,
    /// Only when an existing row is saved.
    Update,
}

proto_enum!(InteractionSaveScope => InteractionSaveScope, "interaction save scope" {
    Both => "both",
    Create => "create",
    Update => "update",
});

impl InteractionSaveScope {
    /// Whether a save of a new row (`is_new_row`) or of an existing one is in
    /// this scope.
    pub fn covers(self, is_new_row: bool) -> bool {
        match self {
            Self::Both => true,
            Self::Create => is_new_row,
            Self::Update => !is_new_row,
        }
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum DialogTone {
    #[default]
    Info,
    Warning,
    Danger,
}

proto_enum!(DialogTone => DialogTone, "dialog tone" {
    Info => "info",
    Warning => "warning",
    Danger => "danger",
});

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ButtonVariant {
    #[default]
    Default,
    Secondary,
    Outline,
    Destructive,
}

proto_enum!(ButtonVariant => ButtonVariant, "button variant" {
    Default => "default",
    Secondary => "secondary",
    Outline => "outline",
    Destructive => "destructive",
});

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionCombinator {
    /// Every item holds.
    All,
    /// At least one item holds.
    Any,
}

proto_enum!(ConditionCombinator => ConditionCombinator, "condition combinator" {
    All => "all",
    Any => "any",
});

/// How a column is compared. Presets such as "empty or zero" are written by
/// combining these with [`ConditionCombinator::Any`].
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ConditionOperator {
    IsEmpty,
    IsNotEmpty,
    Equals,
    NotEquals,
    LessThan,
    LessThanOrEqual,
    GreaterThan,
    GreaterThanOrEqual,
    /// Text that contains the operand, ignoring case.
    Contains,
}

proto_enum!(ConditionOperator => ConditionOperator, "condition operator" {
    IsEmpty => "is_empty",
    IsNotEmpty => "is_not_empty",
    Equals => "equals",
    NotEquals => "not_equals",
    LessThan => "less_than",
    LessThanOrEqual => "less_than_or_equal",
    GreaterThan => "greater_than",
    GreaterThanOrEqual => "greater_than_or_equal",
    Contains => "contains",
});

impl ConditionOperator {
    /// Whether the operator compares the column with an operand. Only the
    /// emptiness checks stand alone.
    pub fn takes_operand(self) -> bool {
        !matches!(self, Self::IsEmpty | Self::IsNotEmpty)
    }

    /// Whether the operator orders values rather than matching them.
    pub fn is_ordering(self) -> bool {
        matches!(
            self,
            Self::LessThan | Self::LessThanOrEqual | Self::GreaterThan | Self::GreaterThanOrEqual
        )
    }
}

/// What the form does after [`ButtonContinuation::SetFields`] filled its
/// fields.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AfterSetFields {
    /// Save or delete with the new values.
    Proceed,
    /// Keep the form open with the new values.
    StayOnForm,
}

proto_enum!(AfterSetFields => AfterSetFields, "after set fields" {
    Proceed => "proceed",
    StayOnForm => "stay_on_form",
});

/// The right-hand side of a comparison.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ConditionOperand {
    /// Text read as a value of the compared column's type.
    Literal { value: String },
    /// Another column of the same row.
    Column { column: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionClause {
    pub column: String,
    pub operator: ConditionOperator,
    /// `None` exactly when the operator takes no operand.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rhs: Option<ConditionOperand>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum ConditionNode {
    Leaf(ConditionClause),
    Group(ConditionGroup),
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ConditionGroup {
    pub combinator: ConditionCombinator,
    pub items: Vec<ConditionNode>,
}

/// When a rule's dialog is shown.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub enum InteractionCondition {
    /// Comparisons built without code.
    Simple(ConditionGroup),
    /// A Steel script returning `#true`, `#false` or an explicit effect.
    Steel { script: String },
}

/// What a field is filled with.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum FieldValueSource {
    Literal { value: String },
    /// The value another column of the row holds.
    Column { column: String },
    Clear,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct FieldAssignment {
    pub column: String,
    pub value: FieldValueSource,
}

/// What happens when a dialog button is pressed.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum ButtonContinuation {
    /// Go on checking the remaining rules, then save or delete.
    Proceed,
    /// Stop the save or delete, optionally moving to a field.
    Cancel {
        #[serde(default, skip_serializing_if = "Option::is_none")]
        focus_column: Option<String>,
    },
    SetFields {
        assignments: Vec<FieldAssignment>,
        next: AfterSetFields,
    },
    /// Show another dialog of the same table.
    OpenDialog { dialog_id: String },
    /// A Steel script returning an explicit effect.
    Steel { script: String },
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct DialogButton {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub variant: ButtonVariant,
    pub continuation: ButtonContinuation,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct InteractionDialog {
    /// Unique among every dialog of the table.
    pub id: String,
    /// Title and body may name columns in braces, such as `{Price}`, to show
    /// the column's current value.
    pub title: String,
    #[serde(default)]
    pub body: String,
    #[serde(default)]
    pub tone: DialogTone,
    pub buttons: Vec<DialogButton>,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct TableInteractionRule {
    /// Unique among the table's rules.
    pub name: String,
    #[serde(default)]
    pub description: String,
    #[serde(default = "yes")]
    pub enabled: bool,
    /// Rules are checked by position, then by name.
    #[serde(default)]
    pub position: i32,
    pub event: InteractionTriggerEvent,
    #[serde(default)]
    pub save_scope: InteractionSaveScope,
    /// On an update, the rule is checked only when one of these columns
    /// changed. Empty means always.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub only_when_changed_columns: Vec<String>,
    pub condition: InteractionCondition,
    /// The dialog shown when the condition is met.
    pub dialog: InteractionDialog,
    /// Further dialogs that buttons may open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub extra_dialogs: Vec<InteractionDialog>,
}

fn yes() -> bool {
    true
}

impl TableInteractionRule {
    /// The rule's dialogs: its primary dialog, then its extra dialogs.
    pub fn dialogs(&self) -> impl Iterator<Item = &InteractionDialog> {
        std::iter::once(&self.dialog).chain(self.extra_dialogs.iter())
    }

    /// The Steel scripts of the rule: its condition's and its buttons'.
    pub fn steel_scripts(&self) -> impl Iterator<Item = &str> {
        let condition = match &self.condition {
            InteractionCondition::Steel { script } => Some(script.as_str()),
            InteractionCondition::Simple(_) => None,
        };
        condition.into_iter().chain(self.dialogs().flat_map(|dialog| {
            dialog.buttons.iter().filter_map(|button| match &button.continuation {
                ButtonContinuation::Steel { script } => Some(script.as_str()),
                _ => None,
            })
        }))
    }
}

/// The dialog with `dialog_id` among every dialog of `rules`, with its rule.
pub fn find_dialog<'a>(
    rules: &'a [TableInteractionRule],
    dialog_id: &str,
) -> Option<(&'a TableInteractionRule, &'a InteractionDialog)> {
    rules.iter().find_map(|rule| {
        rule.dialogs()
            .find(|dialog| dialog.id == dialog_id)
            .map(|dialog| (rule, dialog))
    })
}

/// What a column of `field_type` is compared as.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum ValueKind {
    /// Whole numbers and decimals, compared exactly.
    Number,
    /// An amount in a currency.
    Money,
    Boolean,
    Date,
    Time,
    /// A civil date and time of day: `raw_datetime`.
    DateTime,
    /// A point in time: `instant` (UTC / offset timestamp).
    Instant,
    /// An exact length of time, which orders.
    Duration,
    /// A calendar period, which only matches.
    Period,
    /// A foreign-key row id referencing another table, which only matches.
    Link,
    /// An enum ledger holding one of its declared options, which only matches.
    EnumLedger,
    /// Text and every other type, compared as text.
    Text,
}

impl ValueKind {
    pub fn of(field_type: &FieldType) -> Self {
        match field_type {
            FieldType::Money => Self::Money,
            field_type if field_type.is_numeric() => Self::Number,
            FieldType::Boolean => Self::Boolean,
            FieldType::Date => Self::Date,
            FieldType::Time(_) => Self::Time,
            FieldType::RawDateTime(_) => Self::DateTime,
            FieldType::Instant(_) => Self::Instant,
            FieldType::Duration(_) => Self::Duration,
            FieldType::Period => Self::Period,
            FieldType::Link(_) => Self::Link,
            FieldType::EnumLedger(_) => Self::EnumLedger,
            _ => Self::Text,
        }
    }

    /// Whether `operator` compares values of this kind.
    pub fn supports(self, operator: ConditionOperator) -> bool {
        match operator {
            ConditionOperator::IsEmpty
            | ConditionOperator::IsNotEmpty
            | ConditionOperator::Equals
            | ConditionOperator::NotEquals => true,
            ConditionOperator::Contains => self == Self::Text,
            _ => !matches!(self, Self::Boolean | Self::Period | Self::Link | Self::EnumLedger),
        }
    }
}

fn is_false(value: &bool) -> bool {
    !*value
}

/// The type and currency of a column, as rules read its values.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ColumnEvalMeta {
    pub field_type: FieldType,
    /// The ISO currency of a money column's amounts, when it is known.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    /// Whether the column is computed or derived and therefore cannot be filled
    /// by `SetFields` or Steel `apply-fields`.
    #[serde(default, skip_serializing_if = "is_false")]
    pub read_only: bool,
}

impl ColumnEvalMeta {
    pub fn new(field_type: FieldType, currency: Option<String>) -> Self {
        Self {
            field_type,
            currency,
            read_only: false,
        }
    }

    pub fn with_read_only(mut self, read_only: bool) -> Self {
        self.read_only = read_only;
        self
    }

    pub fn kind(&self) -> ValueKind {
        ValueKind::of(&self.field_type)
    }
}

pub(crate) fn parse_link_id(trimmed: &str) -> Option<i64> {
    trimmed.parse::<i64>().ok().filter(|id| *id > 0)
}

/// Checks that two columns can be compared or copied into one another.
pub(crate) fn check_compatible_columns(
    left_name: &str,
    left: &ColumnEvalMeta,
    right_name: &str,
    right: &ColumnEvalMeta,
) -> Result<(), String> {
    if left.kind() != right.kind() {
        return Err(format!(
            "{left_name} and {right_name} hold different kinds of values"
        ));
    }
    if let (Some(left_currency), Some(right_currency)) = (&left.currency, &right.currency) {
        if left_currency != right_currency {
            return Err(format!(
                "{left_name} is in {left_currency} but {right_name} is in {right_currency}"
            ));
        }
    }
    if let (Some(left_target), Some(right_target)) =
        (left.field_type.link_target(), right.field_type.link_target())
    {
        if crate::alias::canonical_table_name(left_target)
            != crate::alias::canonical_table_name(right_target)
        {
            return Err(format!(
                "{left_name} links to {left_target} but {right_name} links to {right_target}"
            ));
        }
    }
    if matches!(left.field_type, FieldType::EnumLedger(_)) && left.field_type != right.field_type {
        return Err(format!(
            "{left_name} and {right_name} have different enum options"
        ));
    }
    Ok(())
}

/// Splits a money literal into its amount and, when it names one, its
/// currency: `10.50` or `10.50 EUR`.
pub fn split_money_literal(literal: &str) -> Result<(rust_decimal::Decimal, Option<String>), String> {
    let literal = literal.trim();
    let (amount, currency) = match literal.split_once(char::is_whitespace) {
        Some((amount, currency)) => (amount.trim(), Some(currency.trim())),
        None => (literal, None),
    };
    let amount = crate::decimal::parse_decimal_exact(amount)
        .map_err(|error| format!("'{literal}' is not an amount: {error}"))?;
    let currency = currency
        .map(|code| crate::money::require_iso_currency_code(code).map(|_| code.to_string()))
        .transpose()?;
    Ok((amount, currency))
}

// ---------------------------------------------------------------------------
// Protobuf
// ---------------------------------------------------------------------------

impl From<&ConditionOperand> for proto::ConditionOperand {
    fn from(operand: &ConditionOperand) -> Self {
        let kind = match operand {
            ConditionOperand::Literal { value } => condition_operand::Kind::Literal(value.clone()),
            ConditionOperand::Column { column } => condition_operand::Kind::Column(column.clone()),
        };
        Self { kind: Some(kind) }
    }
}

impl TryFrom<proto::ConditionOperand> for ConditionOperand {
    type Error = String;

    fn try_from(operand: proto::ConditionOperand) -> Result<Self, String> {
        match operand.kind {
            Some(condition_operand::Kind::Literal(value)) => Ok(Self::Literal { value }),
            Some(condition_operand::Kind::Column(column)) => Ok(Self::Column { column }),
            None => Err("a condition operand is a literal or a column".into()),
        }
    }
}

impl From<&ConditionClause> for proto::ConditionClause {
    fn from(clause: &ConditionClause) -> Self {
        Self {
            column: clause.column.clone(),
            operator: clause.operator.to_proto() as i32,
            rhs: clause.rhs.as_ref().map(proto::ConditionOperand::from),
        }
    }
}

impl TryFrom<proto::ConditionClause> for ConditionClause {
    type Error = String;

    fn try_from(clause: proto::ConditionClause) -> Result<Self, String> {
        Ok(Self {
            operator: ConditionOperator::from_proto(clause.operator)
                .map_err(|error| format!("condition on {}: {error}", clause.column))?,
            rhs: clause.rhs.map(ConditionOperand::try_from).transpose()?,
            column: clause.column,
        })
    }
}

impl From<&ConditionGroup> for proto::ConditionGroup {
    fn from(group: &ConditionGroup) -> Self {
        Self {
            combinator: group.combinator.to_proto() as i32,
            items: group
                .items
                .iter()
                .map(|item| proto::ConditionNode {
                    kind: Some(match item {
                        ConditionNode::Leaf(clause) => {
                            condition_node::Kind::Leaf(proto::ConditionClause::from(clause))
                        }
                        ConditionNode::Group(group) => {
                            condition_node::Kind::Group(proto::ConditionGroup::from(group))
                        }
                    }),
                })
                .collect(),
        }
    }
}

impl TryFrom<proto::ConditionGroup> for ConditionGroup {
    type Error = String;

    fn try_from(group: proto::ConditionGroup) -> Result<Self, String> {
        Ok(Self {
            combinator: ConditionCombinator::from_proto(group.combinator)?,
            items: group
                .items
                .into_iter()
                .map(|item| match item.kind {
                    Some(condition_node::Kind::Leaf(clause)) => {
                        ConditionClause::try_from(clause).map(ConditionNode::Leaf)
                    }
                    Some(condition_node::Kind::Group(group)) => {
                        ConditionGroup::try_from(group).map(ConditionNode::Group)
                    }
                    None => Err("a condition item is a comparison or a group".to_string()),
                })
                .collect::<Result<_, _>>()?,
        })
    }
}

impl From<&InteractionCondition> for proto::InteractionCondition {
    fn from(condition: &InteractionCondition) -> Self {
        let kind = match condition {
            InteractionCondition::Simple(group) => {
                interaction_condition::Kind::Simple(proto::ConditionGroup::from(group))
            }
            InteractionCondition::Steel { script } => {
                interaction_condition::Kind::SteelScript(script.clone())
            }
        };
        Self { kind: Some(kind) }
    }
}

impl TryFrom<proto::InteractionCondition> for InteractionCondition {
    type Error = String;

    fn try_from(condition: proto::InteractionCondition) -> Result<Self, String> {
        match condition.kind {
            Some(interaction_condition::Kind::Simple(group)) => {
                ConditionGroup::try_from(group).map(Self::Simple)
            }
            Some(interaction_condition::Kind::SteelScript(script)) => Ok(Self::Steel { script }),
            None => Err("an interaction condition is simple or a Steel script".into()),
        }
    }
}

impl From<&FieldAssignment> for proto::FieldAssignment {
    fn from(assignment: &FieldAssignment) -> Self {
        let kind = match &assignment.value {
            FieldValueSource::Literal { value } => field_value_source::Kind::Literal(value.clone()),
            FieldValueSource::Column { column } => field_value_source::Kind::Column(column.clone()),
            FieldValueSource::Clear => field_value_source::Kind::Clear(Empty {}),
        };
        Self {
            column: assignment.column.clone(),
            value: Some(proto::FieldValueSource { kind: Some(kind) }),
        }
    }
}

impl TryFrom<proto::FieldAssignment> for FieldAssignment {
    type Error = String;

    fn try_from(assignment: proto::FieldAssignment) -> Result<Self, String> {
        let value = match assignment.value.and_then(|value| value.kind) {
            Some(field_value_source::Kind::Literal(value)) => FieldValueSource::Literal { value },
            Some(field_value_source::Kind::Column(column)) => FieldValueSource::Column { column },
            Some(field_value_source::Kind::Clear(_)) => FieldValueSource::Clear,
            None => {
                return Err(format!(
                    "the assignment to {} names its value",
                    assignment.column
                ));
            }
        };
        Ok(Self {
            column: assignment.column,
            value,
        })
    }
}

impl From<&ButtonContinuation> for proto::ButtonContinuation {
    fn from(continuation: &ButtonContinuation) -> Self {
        let kind = match continuation {
            ButtonContinuation::Proceed => button_continuation::Kind::Proceed(Empty {}),
            ButtonContinuation::Cancel { focus_column } => {
                button_continuation::Kind::Cancel(proto::CancelContinuation {
                    focus_column: focus_column.clone(),
                })
            }
            ButtonContinuation::SetFields { assignments, next } => {
                button_continuation::Kind::SetFields(proto::SetFieldsContinuation {
                    assignments: assignments.iter().map(proto::FieldAssignment::from).collect(),
                    next: next.to_proto() as i32,
                })
            }
            ButtonContinuation::OpenDialog { dialog_id } => {
                button_continuation::Kind::OpenDialog(proto::OpenDialogContinuation {
                    dialog_id: dialog_id.clone(),
                })
            }
            ButtonContinuation::Steel { script } => {
                button_continuation::Kind::SteelScript(script.clone())
            }
        };
        Self { kind: Some(kind) }
    }
}

impl TryFrom<proto::ButtonContinuation> for ButtonContinuation {
    type Error = String;

    fn try_from(continuation: proto::ButtonContinuation) -> Result<Self, String> {
        Ok(match continuation.kind {
            Some(button_continuation::Kind::Proceed(_)) => Self::Proceed,
            Some(button_continuation::Kind::Cancel(cancel)) => Self::Cancel {
                focus_column: cancel.focus_column,
            },
            Some(button_continuation::Kind::SetFields(set_fields)) => Self::SetFields {
                assignments: set_fields
                    .assignments
                    .into_iter()
                    .map(FieldAssignment::try_from)
                    .collect::<Result<_, _>>()?,
                next: AfterSetFields::from_proto(set_fields.next)?,
            },
            Some(button_continuation::Kind::OpenDialog(open)) => Self::OpenDialog {
                dialog_id: open.dialog_id,
            },
            Some(button_continuation::Kind::SteelScript(script)) => Self::Steel { script },
            None => return Err("a dialog button says what it does".into()),
        })
    }
}

impl From<&DialogButton> for proto::DialogButton {
    fn from(button: &DialogButton) -> Self {
        Self {
            id: button.id.clone(),
            label: button.label.clone(),
            variant: button.variant.to_proto() as i32,
            continuation: Some(proto::ButtonContinuation::from(&button.continuation)),
        }
    }
}

impl TryFrom<proto::DialogButton> for DialogButton {
    type Error = String;

    fn try_from(button: proto::DialogButton) -> Result<Self, String> {
        let context = |error: String| format!("button {}: {error}", button.id);
        let variant = ButtonVariant::from_proto(button.variant).map_err(context)?;
        let continuation = button
            .continuation
            .ok_or_else(|| "a dialog button says what it does".to_string())
            .and_then(ButtonContinuation::try_from)
            .map_err(context)?;
        Ok(Self {
            id: button.id,
            label: button.label,
            variant,
            continuation,
        })
    }
}

impl From<&InteractionDialog> for proto::InteractionDialog {
    fn from(dialog: &InteractionDialog) -> Self {
        Self {
            id: dialog.id.clone(),
            title: dialog.title.clone(),
            body: dialog.body.clone(),
            tone: dialog.tone.to_proto() as i32,
            buttons: dialog.buttons.iter().map(proto::DialogButton::from).collect(),
        }
    }
}

impl TryFrom<proto::InteractionDialog> for InteractionDialog {
    type Error = String;

    fn try_from(dialog: proto::InteractionDialog) -> Result<Self, String> {
        let context = |error: String| format!("dialog {}: {error}", dialog.id);
        let tone = DialogTone::from_proto(dialog.tone).map_err(context)?;
        let buttons = dialog
            .buttons
            .into_iter()
            .map(DialogButton::try_from)
            .collect::<Result<_, _>>()
            .map_err(context)?;
        Ok(Self {
            id: dialog.id,
            title: dialog.title,
            body: dialog.body,
            tone,
            buttons,
        })
    }
}

impl From<&TableInteractionRule> for proto::TableInteractionRule {
    fn from(rule: &TableInteractionRule) -> Self {
        Self {
            name: rule.name.clone(),
            description: rule.description.clone(),
            enabled: rule.enabled,
            position: rule.position,
            event: rule.event.to_proto() as i32,
            save_scope: rule.save_scope.to_proto() as i32,
            only_when_changed_columns: rule.only_when_changed_columns.clone(),
            condition: Some(proto::InteractionCondition::from(&rule.condition)),
            dialog: Some(proto::InteractionDialog::from(&rule.dialog)),
            extra_dialogs: rule
                .extra_dialogs
                .iter()
                .map(proto::InteractionDialog::from)
                .collect(),
        }
    }
}

impl TryFrom<proto::TableInteractionRule> for TableInteractionRule {
    type Error = String;

    fn try_from(rule: proto::TableInteractionRule) -> Result<Self, String> {
        let context = |error: String| format!("interaction rule {}: {error}", rule.name);
        let event = InteractionTriggerEvent::from_proto(rule.event).map_err(context)?;
        let save_scope = InteractionSaveScope::from_proto(rule.save_scope).map_err(context)?;
        let condition = rule
            .condition
            .ok_or_else(|| "an interaction rule has a condition".to_string())
            .and_then(InteractionCondition::try_from)
            .map_err(context)?;
        let dialog = rule
            .dialog
            .ok_or_else(|| "an interaction rule has a dialog".to_string())
            .and_then(InteractionDialog::try_from)
            .map_err(context)?;
        let extra_dialogs = rule
            .extra_dialogs
            .into_iter()
            .map(InteractionDialog::try_from)
            .collect::<Result<_, _>>()
            .map_err(context)?;
        Ok(Self {
            name: rule.name,
            description: rule.description,
            enabled: rule.enabled,
            position: rule.position,
            event,
            save_scope,
            only_when_changed_columns: rule.only_when_changed_columns,
            condition,
            dialog,
            extra_dialogs,
        })
    }
}

pub fn rules_to_proto(rules: &[TableInteractionRule]) -> Vec<proto::TableInteractionRule> {
    rules.iter().map(proto::TableInteractionRule::from).collect()
}

pub fn rules_from_proto(
    rules: Vec<proto::TableInteractionRule>,
) -> Result<Vec<TableInteractionRule>, String> {
    rules.into_iter().map(TableInteractionRule::try_from).collect()
}

// ---------------------------------------------------------------------------
// Validation
// ---------------------------------------------------------------------------

fn blank(text: &str) -> bool {
    text.trim().is_empty()
}

/// Checks one rule on its own, needing no catalog: names, ids and scripts
/// are not blank, every dialog has buttons with distinct ids, every
/// comparison has an operand exactly when its operator takes one, and no
/// button opens the dialog it sits in. Whether the columns exist and whether
/// a Steel script is valid are checked elsewhere; whether an opened dialog
/// exists is [`validate_table_interactions`]'s check.
pub fn validate_rule_structure(rule: &TableInteractionRule) -> Result<(), String> {
    if blank(&rule.name) {
        return Err("an interaction rule has a name".into());
    }
    let context = |error: String| format!("interaction rule {}: {error}", rule.name);
    validate_rule_inner(rule).map_err(context)
}

fn validate_rule_inner(rule: &TableInteractionRule) -> Result<(), String> {
    if rule.event == InteractionTriggerEvent::BeforeDelete {
        if rule.save_scope != InteractionSaveScope::Both {
            return Err("a before_delete rule applies to every delete, so its save scope is both".into());
        }
        if !rule.only_when_changed_columns.is_empty() {
            return Err("a before_delete rule cannot depend on changed columns".into());
        }
    }
    let mut changed = HashSet::new();
    for column in &rule.only_when_changed_columns {
        if blank(column) {
            return Err("a changed column has a name".into());
        }
        if !changed.insert(column.as_str()) {
            return Err(format!("changed column {column} is listed twice"));
        }
    }
    match &rule.condition {
        InteractionCondition::Simple(group) => validate_group(group)?,
        InteractionCondition::Steel { script } => {
            if blank(script) {
                return Err("the condition script is empty".into());
            }
        }
    }
    let mut dialog_ids = HashSet::new();
    for dialog in rule.dialogs() {
        validate_dialog(dialog)?;
        if !dialog_ids.insert(dialog.id.as_str()) {
            return Err(format!("dialog id {} is used twice", dialog.id));
        }
    }
    Ok(())
}

fn validate_group(group: &ConditionGroup) -> Result<(), String> {
    if group.items.is_empty() {
        return Err("a condition group has at least one item".into());
    }
    for item in &group.items {
        match item {
            ConditionNode::Leaf(clause) => validate_clause(clause)?,
            ConditionNode::Group(group) => validate_group(group)?,
        }
    }
    Ok(())
}

fn validate_clause(clause: &ConditionClause) -> Result<(), String> {
    if blank(&clause.column) {
        return Err("a condition names its column".into());
    }
    let column = &clause.column;
    let operator = clause.operator;
    match (&clause.rhs, operator.takes_operand()) {
        (None, false) => Ok(()),
        (Some(_), false) => Err(format!("condition {column} {operator} takes no operand")),
        (None, true) => Err(format!("condition {column} {operator} needs an operand")),
        (Some(ConditionOperand::Column { column: other }), true) => {
            if blank(other) {
                Err(format!("condition {column} {operator} names the column it compares with"))
            } else {
                Ok(())
            }
        }
        (Some(ConditionOperand::Literal { value }), true) => {
            if blank(value) {
                Err(format!(
                    "condition {column} {operator} compares with nothing; use is_empty or is_not_empty"
                ))
            } else {
                Ok(())
            }
        }
    }
}

fn validate_dialog(dialog: &InteractionDialog) -> Result<(), String> {
    if blank(&dialog.id) {
        return Err("a dialog has an id".into());
    }
    let context = |error: String| format!("dialog {}: {error}", dialog.id);
    if blank(&dialog.title) {
        return Err(context("a dialog has a title".into()));
    }
    if dialog.buttons.is_empty() {
        return Err(context("a dialog has at least one button".into()));
    }
    let mut button_ids = HashSet::new();
    for button in &dialog.buttons {
        if blank(&button.id) {
            return Err(context("a button has an id".into()));
        }
        if !button_ids.insert(button.id.as_str()) {
            return Err(context(format!("button id {} is used twice", button.id)));
        }
        if blank(&button.label) {
            return Err(context(format!("button {} has a label", button.id)));
        }
        validate_continuation(dialog, &button.continuation)
            .map_err(|error| context(format!("button {}: {error}", button.id)))?;
    }
    Ok(())
}

fn validate_continuation(
    dialog: &InteractionDialog,
    continuation: &ButtonContinuation,
) -> Result<(), String> {
    match continuation {
        ButtonContinuation::Proceed => Ok(()),
        ButtonContinuation::Cancel { focus_column } => {
            if focus_column.as_deref().is_some_and(blank) {
                Err("the field to move to has a name".into())
            } else {
                Ok(())
            }
        }
        ButtonContinuation::SetFields { assignments, .. } => {
            if assignments.is_empty() {
                return Err("set fields fills at least one field".into());
            }
            let mut columns = HashSet::new();
            for assignment in assignments {
                if blank(&assignment.column) {
                    return Err("a filled field has a name".into());
                }
                if !columns.insert(assignment.column.as_str()) {
                    return Err(format!("field {} is filled twice", assignment.column));
                }
                if let FieldValueSource::Column { column } = &assignment.value {
                    if blank(column) {
                        return Err(format!(
                            "field {} names the column it copies",
                            assignment.column
                        ));
                    }
                }
            }
            Ok(())
        }
        ButtonContinuation::OpenDialog { dialog_id } => {
            if blank(dialog_id) {
                Err("open dialog names its dialog".into())
            } else if *dialog_id == dialog.id {
                Err("a button cannot open the dialog it is on".into())
            } else {
                Ok(())
            }
        }
        ButtonContinuation::Steel { script } => {
            if blank(script) {
                Err("the button script is empty".into())
            } else {
                Ok(())
            }
        }
    }
}

/// Checks a table's rules together: each rule on its own, rule names and
/// dialog ids unique across the table, and every dialog a button opens is a
/// dialog of the table.
pub fn validate_table_interactions(rules: &[TableInteractionRule]) -> Result<(), String> {
    let mut names = BTreeSet::new();
    let mut dialog_ids = BTreeSet::new();
    for rule in rules {
        validate_rule_structure(rule)?;
        if !names.insert(rule.name.as_str()) {
            return Err(format!("interaction rule {} is listed twice", rule.name));
        }
        for dialog in rule.dialogs() {
            if !dialog_ids.insert(dialog.id.as_str()) {
                return Err(format!(
                    "interaction rule {}: dialog id {} is used by another rule",
                    rule.name, dialog.id
                ));
            }
        }
    }
    for rule in rules {
        for dialog in rule.dialogs() {
            for button in &dialog.buttons {
                if let ButtonContinuation::OpenDialog { dialog_id } = &button.continuation {
                    if !dialog_ids.contains(dialog_id.as_str()) {
                        return Err(format!(
                            "interaction rule {}: button {} opens dialog {dialog_id}, which the table does not have",
                            rule.name, button.id
                        ));
                    }
                }
            }
        }
    }
    Ok(())
}

/// Every column a rule reads or writes, for checking them against a
/// table's columns.
pub fn referenced_columns(rule: &TableInteractionRule) -> BTreeSet<&str> {
    fn group_columns<'a>(group: &'a ConditionGroup, columns: &mut BTreeSet<&'a str>) {
        for item in &group.items {
            match item {
                ConditionNode::Leaf(clause) => {
                    columns.insert(clause.column.as_str());
                    if let Some(ConditionOperand::Column { column }) = &clause.rhs {
                        columns.insert(column.as_str());
                    }
                }
                ConditionNode::Group(group) => group_columns(group, columns),
            }
        }
    }
    let mut columns: BTreeSet<&str> = rule
        .only_when_changed_columns
        .iter()
        .map(String::as_str)
        .collect();
    if let InteractionCondition::Simple(group) = &rule.condition {
        group_columns(group, &mut columns);
    }
    for dialog in rule.dialogs() {
        for button in &dialog.buttons {
            match &button.continuation {
                ButtonContinuation::Cancel {
                    focus_column: Some(column),
                } => {
                    columns.insert(column.as_str());
                }
                ButtonContinuation::SetFields { assignments, .. } => {
                    for assignment in assignments {
                        columns.insert(assignment.column.as_str());
                        if let FieldValueSource::Column { column } = &assignment.value {
                            columns.insert(column.as_str());
                        }
                    }
                }
                _ => {}
            }
        }
    }
    columns
}

/// Checks that a literal text parses as a value of `meta`. A money column
/// without a fixed currency requires the literal to name its currency, such as
/// `10.00 EUR`.
pub fn validate_literal_for_column(
    column: &str,
    meta: &ColumnEvalMeta,
    literal: &str,
) -> Result<(), String> {
    let trimmed = literal.trim();
    let invalid = |error: String| format!("'{literal}' is not a value of {column}: {error}");
    match meta.kind() {
        ValueKind::Number => {
            crate::decimal::parse_decimal_exact(trimmed).map_err(invalid)?;
        }
        ValueKind::Money => {
            let (_, currency) = split_money_literal(trimmed).map_err(invalid)?;
            match (currency, &meta.currency) {
                (Some(written), Some(column_currency)) if written != *column_currency => {
                    return Err(format!(
                        "'{literal}' is in {written} but {column} is in {column_currency}"
                    ));
                }
                (None, None) => {
                    return Err(format!(
                        "{column} has no fixed currency; write the amount with its currency, such as 10.00 EUR"
                    ));
                }
                _ => {}
            }
        }
        ValueKind::Boolean => {
            crate::cell_input::parse_boolean_input(trimmed)
                .ok_or_else(|| invalid(crate::cell_input::BOOLEAN_INPUT_VOCABULARY.to_string()))?;
        }
        ValueKind::Date => {
            trimmed
                .parse::<jiff::civil::Date>()
                .map_err(|error| invalid(error.to_string()))?;
        }
        ValueKind::Time => {
            trimmed
                .parse::<jiff::civil::Time>()
                .map_err(|error| invalid(error.to_string()))?;
        }
        ValueKind::DateTime => {
            trimmed
                .parse::<jiff::civil::DateTime>()
                .map_err(|error| invalid(error.to_string()))?;
        }
        ValueKind::Instant => {
            trimmed
                .parse::<jiff::Timestamp>()
                .map_err(|error| invalid(error.to_string()))?;
        }
        ValueKind::Duration => {
            trimmed
                .parse::<jiff::SignedDuration>()
                .map_err(|error| invalid(error.to_string()))?;
        }
        ValueKind::Period => {
            trimmed
                .parse::<jiff::Span>()
                .map_err(|error| invalid(error.to_string()))?;
        }
        ValueKind::Link => {
            if parse_link_id(trimmed).is_none() {
                return Err(invalid("expected a positive linked row id".into()));
            }
        }
        ValueKind::EnumLedger => {
            if let FieldType::EnumLedger(options) = &meta.field_type {
                if options.position(trimmed).is_none() {
                    return Err(invalid(format!(
                        "expected one of: {}",
                        options.as_slice().join(", ")
                    )));
                }
            }
        }
        ValueKind::Text => {}
    }
    Ok(())
}

/// Checks every column reference, operator, operand type, and field assignment
/// in `rule` against the table's known columns.
pub fn validate_rule_against_columns(
    table_name: &str,
    rule: &TableInteractionRule,
    columns: &HashMap<String, ColumnEvalMeta>,
) -> Result<(), String> {
    fn check_group(
        group: &ConditionGroup,
        columns: &HashMap<String, ColumnEvalMeta>,
    ) -> Result<(), String> {
        for item in &group.items {
            match item {
                ConditionNode::Group(inner) => check_group(inner, columns)?,
                ConditionNode::Leaf(clause) => {
                    let meta = column_meta(columns, &clause.column)?;
                    if !meta.kind().supports(clause.operator) {
                        return Err(format!(
                            "{} cannot be compared with {}",
                            clause.column, clause.operator
                        ));
                    }
                    match &clause.rhs {
                        None => {}
                        Some(ConditionOperand::Literal { value }) => {
                            validate_literal_for_column(&clause.column, meta, value)?;
                        }
                        Some(ConditionOperand::Column { column: other }) => {
                            let other_meta = column_meta(columns, other)?;
                            check_compatible_columns(&clause.column, meta, other, other_meta)?;
                        }
                    }
                }
            }
        }
        Ok(())
    }

    if let Some(column) = referenced_columns(rule)
        .into_iter()
        .find(|column| !columns.contains_key(*column))
    {
        return Err(format!("{column} is not a column of {table_name}"));
    }
    if let InteractionCondition::Simple(group) = &rule.condition {
        check_group(group, columns)?;
    }
    for dialog in rule.dialogs() {
        for button in &dialog.buttons {
            if let ButtonContinuation::SetFields { assignments, .. } = &button.continuation {
                for assignment in assignments {
                    let target_meta = column_meta(columns, &assignment.column)?;
                    if target_meta.read_only {
                        return Err(format!(
                            "field {} is read-only and cannot be filled",
                            assignment.column
                        ));
                    }
                    match &assignment.value {
                        FieldValueSource::Clear => {}
                        FieldValueSource::Literal { value } => {
                            if !blank(value) {
                                validate_literal_for_column(
                                    &assignment.column,
                                    target_meta,
                                    value,
                                )?;
                            }
                        }
                        FieldValueSource::Column { column: source } => {
                            let source_meta = column_meta(columns, source)?;
                            check_compatible_columns(
                                &assignment.column,
                                target_meta,
                                source,
                                source_meta,
                            )?;
                        }
                    }
                }
            }
        }
    }
    Ok(())
}

// ---------------------------------------------------------------------------
// Convert to Steel
// ---------------------------------------------------------------------------

/// `text` as a Steel string literal.
pub fn steel_string(text: &str) -> String {
    let mut literal = String::with_capacity(text.len() + 2);
    literal.push('"');
    for ch in text.chars() {
        match ch {
            '"' => literal.push_str("\\\""),
            '\\' => literal.push_str("\\\\"),
            '\n' => literal.push_str("\\n"),
            '\r' => literal.push_str("\\r"),
            '\t' => literal.push_str("\\t"),
            ch => literal.push(ch),
        }
    }
    literal.push('"');
    literal
}

/// The Steel condition script that holds exactly when `group` does, for the
/// "Convert to Steel" button. Columns are read with `steel_get_column` and
/// compared with the functions of their type: `decimal-*` for numbers,
/// `money-*` for money, `string*` for text and temporal values in their
/// canonical spelling, `equal?` for booleans. Emptiness is checked with
/// `blank?`, and a comparison with an empty column does not hold, as in the
/// no-code evaluator.
///
/// Fails when a column is unknown, an operator does not fit a column's type,
/// a literal does not read as a value of it, or money has no currency.
pub fn condition_to_steel(
    table_name: &str,
    group: &ConditionGroup,
    columns: &HashMap<String, ColumnEvalMeta>,
) -> Result<String, String> {
    group_to_steel(table_name, group, columns, 0)
}

fn group_to_steel(
    table_name: &str,
    group: &ConditionGroup,
    columns: &HashMap<String, ColumnEvalMeta>,
    depth: usize,
) -> Result<String, String> {
    let head = match group.combinator {
        ConditionCombinator::All => "and",
        ConditionCombinator::Any => "or",
    };
    let indent = "  ".repeat(depth + 1);
    let mut text = format!("({head}");
    for item in &group.items {
        text.push('\n');
        text.push_str(&indent);
        text.push_str(&match item {
            ConditionNode::Leaf(clause) => clause_to_steel(table_name, clause, columns)?,
            ConditionNode::Group(group) => group_to_steel(table_name, group, columns, depth + 1)?,
        });
    }
    text.push(')');
    Ok(text)
}

fn column_meta<'a>(
    columns: &'a HashMap<String, ColumnEvalMeta>,
    column: &str,
) -> Result<&'a ColumnEvalMeta, String> {
    columns
        .get(column)
        .ok_or_else(|| format!("column {column} is not a column of the table"))
}

fn clause_to_steel(
    table_name: &str,
    clause: &ConditionClause,
    columns: &HashMap<String, ColumnEvalMeta>,
) -> Result<String, String> {
    let column = clause.column.as_str();
    let operator = clause.operator;
    let meta = column_meta(columns, column)?;
    let kind = meta.kind();
    let is_blank = format!("(blank? {})", steel_string(column));
    match operator {
        ConditionOperator::IsEmpty => return Ok(is_blank),
        ConditionOperator::IsNotEmpty => return Ok(format!("(not {is_blank})")),
        _ => {}
    }
    if !kind.supports(operator) {
        return Err(format!("{column} cannot be compared with {operator}"));
    }
    let read = |column: &str| {
        format!(
            "(steel_get_column {} {})",
            steel_string(table_name),
            steel_string(column)
        )
    };
    let (rhs, rhs_blank) = match &clause.rhs {
        None => return Err(format!("condition {column} {operator} needs an operand")),
        Some(ConditionOperand::Literal { value }) => (literal_to_steel(column, meta, value)?, None),
        Some(ConditionOperand::Column { column: other }) => {
            let other_meta = column_meta(columns, other)?;
            check_compatible_columns(column, meta, other, other_meta)?;
            (read(other.as_str()), Some(format!("(blank? {})", steel_string(other))))
        }
    };
    let lhs = read(column);
    let compare = |operator| compare_to_steel(kind, operator, &lhs, &rhs);
    let equals = || -> Result<String, String> {
        let equal = compare(ConditionOperator::Equals)?;
        Ok(match &rhs_blank {
            None => format!("(and (not {is_blank}) {equal})"),
            Some(rhs_blank) => {
                format!("(if {is_blank} {rhs_blank} (and (not {rhs_blank}) {equal}))")
            }
        })
    };
    Ok(match operator {
        ConditionOperator::Equals => equals()?,
        ConditionOperator::NotEquals => format!("(not {})", equals()?),
        operator => {
            let comparison = compare(operator)?;
            match &rhs_blank {
                None => format!("(and (not {is_blank}) {comparison})"),
                Some(rhs_blank) => {
                    format!("(and (not {is_blank}) (not {rhs_blank}) {comparison})")
                }
            }
        }
    })
}

/// A literal as the Steel value it stands for in a comparison with `column`.
fn literal_to_steel(column: &str, meta: &ColumnEvalMeta, literal: &str) -> Result<String, String> {
    let trimmed = literal.trim();
    let invalid = |error: String| format!("'{literal}' is not a value of {column}: {error}");
    Ok(match meta.kind() {
        ValueKind::Number => {
            let value = crate::decimal::parse_decimal_exact(trimmed).map_err(invalid)?;
            format!("(decimal {})", steel_string(&crate::decimal::format_decimal(&value)))
        }
        ValueKind::Money => {
            let (amount, currency) = split_money_literal(trimmed).map_err(invalid)?;
            let currency = match (currency, &meta.currency) {
                (Some(written), Some(column_currency)) if written != *column_currency => {
                    return Err(format!(
                        "'{literal}' is in {written} but {column} is in {column_currency}"
                    ));
                }
                (Some(currency), _) => currency,
                (None, Some(currency)) => currency.clone(),
                (None, None) => {
                    return Err(format!(
                        "{column} has no fixed currency; write the amount with its currency, such as 10.00 EUR"
                    ));
                }
            };
            format!(
                "(money-new {} (decimal {}))",
                steel_string(&currency),
                steel_string(&crate::decimal::format_decimal(&amount))
            )
        }
        ValueKind::Boolean => {
            let value = crate::cell_input::parse_boolean_input(trimmed)
                .ok_or_else(|| invalid(crate::cell_input::BOOLEAN_INPUT_VOCABULARY.to_string()))?;
            (if value { "#true" } else { "#false" }).to_string()
        }
        ValueKind::Date => steel_string(
            &trimmed
                .parse::<jiff::civil::Date>()
                .map_err(|error| invalid(error.to_string()))?
                .to_string(),
        ),
        ValueKind::Time => steel_string(
            &trimmed
                .parse::<jiff::civil::Time>()
                .map_err(|error| invalid(error.to_string()))?
                .to_string(),
        ),
        ValueKind::DateTime => steel_string(
            &trimmed
                .parse::<jiff::civil::DateTime>()
                .map_err(|error| invalid(error.to_string()))?
                .to_string(),
        ),
        ValueKind::Instant => steel_string(
            &trimmed
                .parse::<jiff::Timestamp>()
                .map_err(|error| invalid(error.to_string()))?
                .to_string(),
        ),
        ValueKind::Duration => steel_string(
            &trimmed
                .parse::<jiff::SignedDuration>()
                .map_err(|error| invalid(error.to_string()))?
                .to_string(),
        ),
        ValueKind::Period => steel_string(
            &trimmed
                .parse::<jiff::Span>()
                .map_err(|error| invalid(error.to_string()))?
                .to_string(),
        ),
        ValueKind::Link => {
            let id = parse_link_id(trimmed)
                .ok_or_else(|| invalid("expected a positive linked row id".into()))?;
            steel_string(&id.to_string())
        }
        ValueKind::EnumLedger => {
            if let FieldType::EnumLedger(options) = &meta.field_type {
                if options.position(trimmed).is_none() {
                    return Err(invalid(format!(
                        "expected one of: {}",
                        options.as_slice().join(", ")
                    )));
                }
            }
            steel_string(trimmed)
        }
        ValueKind::Text => steel_string(literal),
    })
}

fn compare_to_steel(
    kind: ValueKind,
    operator: ConditionOperator,
    lhs: &str,
    rhs: &str,
) -> Result<String, String> {
    use ConditionOperator as Op;
    let ordered = |prefix: &str, suffix: &str| -> Option<String> {
        let name = match operator {
            Op::Equals => "eq",
            Op::LessThan => "lt",
            Op::LessThanOrEqual => "lte",
            Op::GreaterThan => "gt",
            Op::GreaterThanOrEqual => "gte",
            _ => return None,
        };
        Some(format!("({prefix}{name}{suffix} {lhs} {rhs})"))
    };
    let textual = || -> Option<String> {
        let name = match operator {
            Op::Equals => "string=?",
            Op::LessThan => "string<?",
            Op::LessThanOrEqual => "string<=?",
            Op::GreaterThan => "string>?",
            Op::GreaterThanOrEqual => "string>=?",
            _ => return None,
        };
        Some(format!("({name} {lhs} {rhs})"))
    };
    let generated = match kind {
        ValueKind::Number => ordered("decimal-", ""),
        ValueKind::Money => ordered("money-", ""),
        ValueKind::Boolean => {
            (operator == Op::Equals).then(|| format!("(equal? {lhs} {rhs})"))
        }
        // Canonical ISO civil spellings order as their values do.
        ValueKind::Date | ValueKind::Time | ValueKind::DateTime => textual(),
        // Instants (fractional seconds before `Z`) and durations (`PT1H` vs
        // `PT61M`) do not order lexicographically, so compare them via jiff.
        ValueKind::Instant => ordered("instant-", ""),
        ValueKind::Duration => ordered("duration-", ""),
        ValueKind::Period | ValueKind::Link | ValueKind::EnumLedger => {
            (operator == Op::Equals).then(|| format!("(string=? {lhs} {rhs})"))
        }
        ValueKind::Text => match operator {
            Op::Contains => Some(format!(
                "(string-contains? (string-downcase {lhs}) (string-downcase {rhs}))"
            )),
            _ => textual(),
        },
    };
    generated.ok_or_else(|| format!("{operator} has no Steel form for this column type"))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn leaf(column: &str, operator: ConditionOperator, rhs: Option<ConditionOperand>) -> ConditionNode {
        ConditionNode::Leaf(ConditionClause {
            column: column.into(),
            operator,
            rhs,
        })
    }

    fn literal(value: &str) -> Option<ConditionOperand> {
        Some(ConditionOperand::Literal { value: value.into() })
    }

    fn button(id: &str, continuation: ButtonContinuation) -> DialogButton {
        DialogButton {
            id: id.into(),
            label: id.to_uppercase(),
            variant: ButtonVariant::Default,
            continuation,
        }
    }

    fn dialog(id: &str, buttons: Vec<DialogButton>) -> InteractionDialog {
        InteractionDialog {
            id: id.into(),
            title: format!("{id} title"),
            body: "Price is {PC}".into(),
            tone: DialogTone::Warning,
            buttons,
        }
    }

    fn sample_rule() -> TableInteractionRule {
        TableInteractionRule {
            name: "zero price".into(),
            description: "warn about a missing price".into(),
            enabled: true,
            position: 3,
            event: InteractionTriggerEvent::BeforeSave,
            save_scope: InteractionSaveScope::Update,
            only_when_changed_columns: vec!["PC".into()],
            condition: InteractionCondition::Simple(ConditionGroup {
                combinator: ConditionCombinator::Any,
                items: vec![
                    leaf("PC", ConditionOperator::IsEmpty, None),
                    ConditionNode::Group(ConditionGroup {
                        combinator: ConditionCombinator::All,
                        items: vec![
                            leaf("PC", ConditionOperator::Equals, literal("0")),
                            leaf(
                                "PC",
                                ConditionOperator::LessThan,
                                Some(ConditionOperand::Column { column: "NC".into() }),
                            ),
                        ],
                    }),
                ],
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
                        "fill",
                        ButtonContinuation::SetFields {
                            assignments: vec![
                                FieldAssignment {
                                    column: "PC".into(),
                                    value: FieldValueSource::Column { column: "NC".into() },
                                },
                                FieldAssignment {
                                    column: "Note".into(),
                                    value: FieldValueSource::Literal {
                                        value: "copied".into(),
                                    },
                                },
                                FieldAssignment {
                                    column: "Discount".into(),
                                    value: FieldValueSource::Clear,
                                },
                            ],
                            next: AfterSetFields::StayOnForm,
                        },
                    ),
                    button(
                        "more",
                        ButtonContinuation::OpenDialog {
                            dialog_id: "explain".into(),
                        },
                    ),
                    button(
                        "script",
                        ButtonContinuation::Steel {
                            script: "(proceed)".into(),
                        },
                    ),
                ],
            ),
            extra_dialogs: vec![dialog("explain", vec![button("ok", ButtonContinuation::Proceed)])],
        }
    }

    #[test]
    fn a_rule_round_trips_through_proto() {
        let rule = sample_rule();
        let proto = proto::TableInteractionRule::from(&rule);
        assert_eq!(proto.event, proto::InteractionTriggerEvent::BeforeSave as i32);
        assert_eq!(proto.save_scope, proto::InteractionSaveScope::Update as i32);
        assert_eq!(TableInteractionRule::try_from(proto), Ok(rule.clone()));
        let steel = TableInteractionRule {
            condition: InteractionCondition::Steel {
                script: "(blank? \"PC\")".into(),
            },
            ..rule
        };
        assert_eq!(
            TableInteractionRule::try_from(proto::TableInteractionRule::from(&steel)),
            Ok(steel)
        );
    }

    #[test]
    fn proto_rejects_unspecified_and_unknown_enums_and_missing_parts() {
        let valid = proto::TableInteractionRule::from(&sample_rule());
        let mut invalid = Vec::new();
        invalid.push(proto::TableInteractionRule { event: 0, ..valid.clone() });
        invalid.push(proto::TableInteractionRule { save_scope: 99, ..valid.clone() });
        invalid.push(proto::TableInteractionRule { condition: None, ..valid.clone() });
        invalid.push(proto::TableInteractionRule { dialog: None, ..valid.clone() });
        let mut no_tone = valid.clone();
        no_tone.dialog.as_mut().unwrap().tone = 0;
        invalid.push(no_tone);
        let mut no_continuation = valid.clone();
        no_continuation.dialog.as_mut().unwrap().buttons[0].continuation = None;
        invalid.push(no_continuation);
        let mut empty_kind = valid.clone();
        empty_kind.condition = Some(proto::InteractionCondition { kind: None });
        invalid.push(empty_kind);
        let mut bad_operator = valid.clone();
        if let Some(interaction_condition::Kind::Simple(group)) =
            &mut bad_operator.condition.as_mut().unwrap().kind
        {
            if let Some(condition_node::Kind::Leaf(clause)) = &mut group.items[0].kind {
                clause.operator = 42;
            }
        }
        invalid.push(bad_operator);
        for rule in invalid {
            assert!(TableInteractionRule::try_from(rule.clone()).is_err(), "{rule:?}");
        }
    }

    #[test]
    fn serde_spells_rules_as_tagged_objects() {
        let rule = sample_rule();
        let value = serde_json::to_value(&rule).unwrap();
        assert_eq!(value["event"], "before_save");
        assert_eq!(value["save_scope"], "update");
        assert_eq!(value["condition"]["kind"], "simple");
        assert_eq!(value["condition"]["combinator"], "any");
        assert_eq!(
            value["condition"]["items"][0],
            serde_json::json!({ "kind": "leaf", "column": "PC", "operator": "is_empty" })
        );
        assert_eq!(
            value["condition"]["items"][1]["items"][1]["rhs"],
            serde_json::json!({ "kind": "column", "column": "NC" })
        );
        assert_eq!(value["dialog"]["tone"], "warning");
        assert_eq!(
            value["dialog"]["buttons"][1]["continuation"],
            serde_json::json!({ "kind": "cancel", "focus_column": "PC" })
        );
        assert_eq!(
            value["dialog"]["buttons"][2]["continuation"]["assignments"][2],
            serde_json::json!({ "column": "Discount", "value": { "kind": "clear" } })
        );
        assert_eq!(value["dialog"]["buttons"][2]["continuation"]["next"], "stay_on_form");
        let back: TableInteractionRule = serde_json::from_value(value).unwrap();
        assert_eq!(back, rule);
    }

    #[test]
    fn serde_fills_defaults_and_refuses_unknown_fields() {
        let minimal = serde_json::json!({
            "name": "r",
            "event": "before_delete",
            "condition": { "kind": "steel", "script": "#true" },
            "dialog": {
                "id": "d",
                "title": "Sure?",
                "buttons": [{ "id": "ok", "label": "OK", "continuation": { "kind": "proceed" } }],
            },
        });
        let rule: TableInteractionRule = serde_json::from_value(minimal.clone()).unwrap();
        assert!(rule.enabled);
        assert_eq!(rule.save_scope, InteractionSaveScope::Both);
        assert_eq!(rule.dialog.tone, DialogTone::Info);
        assert_eq!(rule.dialog.buttons[0].variant, ButtonVariant::Default);
        assert_eq!(validate_table_interactions(&[rule]), Ok(()));
        let mut unknown = minimal;
        unknown["colour"] = "red".into();
        assert!(serde_json::from_value::<TableInteractionRule>(unknown).is_err());
    }

    #[test]
    fn validation_accepts_the_sample_and_refuses_broken_rules() {
        let rule = sample_rule();
        assert_eq!(validate_table_interactions(std::slice::from_ref(&rule)), Ok(()));

        let mut broken: Vec<(&str, TableInteractionRule)> = Vec::new();
        broken.push(("blank name", TableInteractionRule { name: " ".into(), ..rule.clone() }));
        let mut no_buttons = rule.clone();
        no_buttons.dialog.buttons.clear();
        broken.push(("no buttons", no_buttons));
        let mut twin_buttons = rule.clone();
        twin_buttons.dialog.buttons[1].id = "save".into();
        broken.push(("twin buttons", twin_buttons));
        let mut no_title = rule.clone();
        no_title.dialog.title = String::new();
        broken.push(("no title", no_title));
        let mut empty_group = rule.clone();
        empty_group.condition = InteractionCondition::Simple(ConditionGroup {
            combinator: ConditionCombinator::All,
            items: Vec::new(),
        });
        broken.push(("empty group", empty_group));
        let mut operand_on_empty = rule.clone();
        operand_on_empty.condition = InteractionCondition::Simple(ConditionGroup {
            combinator: ConditionCombinator::All,
            items: vec![leaf("PC", ConditionOperator::IsEmpty, literal("0"))],
        });
        broken.push(("is_empty with operand", operand_on_empty));
        let mut missing_operand = rule.clone();
        missing_operand.condition = InteractionCondition::Simple(ConditionGroup {
            combinator: ConditionCombinator::All,
            items: vec![leaf("PC", ConditionOperator::GreaterThan, None)],
        });
        broken.push(("comparison without operand", missing_operand));
        let mut dangling = rule.clone();
        dangling.extra_dialogs.clear();
        broken.push(("open dialog that does not exist", dangling));
        let mut self_open = rule.clone();
        self_open.dialog.buttons[3].continuation = ButtonContinuation::OpenDialog {
            dialog_id: "zero-price".into(),
        };
        broken.push(("button opens its own dialog", self_open));
        let mut delete_scope = rule.clone();
        delete_scope.event = InteractionTriggerEvent::BeforeDelete;
        broken.push(("before_delete with a save scope", delete_scope));
        let mut empty_script = rule.clone();
        empty_script.condition = InteractionCondition::Steel { script: "  ".into() };
        broken.push(("empty script", empty_script));
        let mut no_fields = rule.clone();
        no_fields.dialog.buttons[2].continuation = ButtonContinuation::SetFields {
            assignments: Vec::new(),
            next: AfterSetFields::Proceed,
        };
        broken.push(("set fields without fields", no_fields));
        for (case, rule) in broken {
            assert!(validate_table_interactions(&[rule]).is_err(), "{case} must be refused");
        }

        let mut other = sample_rule();
        other.name = "other".into();
        assert!(
            validate_table_interactions(&[rule.clone(), other.clone()]).is_err(),
            "dialog ids are unique across rules"
        );
        assert!(validate_table_interactions(&[rule.clone(), rule.clone()]).is_err());

        // A button may open a dialog of another rule.
        other.dialog.id = "other-dialog".into();
        other.extra_dialogs.clear();
        other.dialog.buttons[3].continuation = ButtonContinuation::OpenDialog {
            dialog_id: "explain".into(),
        };
        assert_eq!(validate_table_interactions(&[rule, other]), Ok(()));
    }

    #[test]
    fn referenced_columns_cover_conditions_and_buttons() {
        let columns = referenced_columns(&sample_rule());
        assert_eq!(
            columns.into_iter().collect::<Vec<_>>(),
            vec!["Discount", "NC", "Note", "PC"]
        );
    }

    fn columns() -> HashMap<String, ColumnEvalMeta> {
        HashMap::from([
            ("PC".to_string(), ColumnEvalMeta::new(FieldType::Money, Some("EUR".into()))),
            ("NC".to_string(), ColumnEvalMeta::new(FieldType::Money, Some("EUR".into()))),
            ("Qty".to_string(), ColumnEvalMeta::new(FieldType::Numeric, None)),
            ("Paid".to_string(), ColumnEvalMeta::new(FieldType::Boolean, None)),
            ("Due".to_string(), ColumnEvalMeta::new(FieldType::Date, None)),
            ("Note".to_string(), ColumnEvalMeta::new(FieldType::Text, None)),
            ("Loose".to_string(), ColumnEvalMeta::new(FieldType::Money, None)),
        ])
    }

    #[test]
    fn empty_or_zero_money_converts_to_steel() {
        let group = ConditionGroup {
            combinator: ConditionCombinator::Any,
            items: vec![
                leaf("PC", ConditionOperator::IsEmpty, None),
                leaf("PC", ConditionOperator::Equals, literal("0")),
            ],
        };
        assert_eq!(
            condition_to_steel("Items", &group, &columns()).unwrap(),
            "(or\n  (blank? \"PC\")\n  (and (not (blank? \"PC\")) (money-eq (steel_get_column \"Items\" \"PC\") (money-new \"EUR\" (decimal \"0\")))))"
        );
    }

    #[test]
    fn each_type_converts_with_its_own_functions() {
        let convert = |clause: ConditionNode| {
            condition_to_steel(
                "T",
                &ConditionGroup {
                    combinator: ConditionCombinator::All,
                    items: vec![clause],
                },
                &columns(),
            )
        };
        let steel = convert(leaf(
            "PC",
            ConditionOperator::LessThan,
            Some(ConditionOperand::Column { column: "NC".into() }),
        ))
        .unwrap();
        assert!(steel.contains(
            "(and (not (blank? \"PC\")) (not (blank? \"NC\")) (money-lt (steel_get_column \"T\" \"PC\") (steel_get_column \"T\" \"NC\")))"
        ), "{steel}");
        let steel = convert(leaf("Qty", ConditionOperator::GreaterThanOrEqual, literal("1.50"))).unwrap();
        assert!(steel.contains("(decimal-gte (steel_get_column \"T\" \"Qty\") (decimal \"1.50\"))"), "{steel}");
        let steel = convert(leaf("Paid", ConditionOperator::NotEquals, literal("yes"))).unwrap();
        assert!(steel.contains("(not (and (not (blank? \"Paid\")) (equal? (steel_get_column \"T\" \"Paid\") #true)))"), "{steel}");
        let steel = convert(leaf("Due", ConditionOperator::LessThan, literal("2026-01-31"))).unwrap();
        assert!(steel.contains("(string<? (steel_get_column \"T\" \"Due\") \"2026-01-31\")"), "{steel}");
        let steel = convert(leaf("Note", ConditionOperator::Contains, literal("Rush \"A\""))).unwrap();
        assert!(steel.contains(
            "(string-contains? (string-downcase (steel_get_column \"T\" \"Note\")) (string-downcase \"Rush \\\"A\\\"\"))"
        ), "{steel}");
        let steel = convert(leaf("Loose", ConditionOperator::Equals, literal("5 USD"))).unwrap();
        assert!(steel.contains("(money-new \"USD\" (decimal \"5\"))"), "{steel}");

        assert!(convert(leaf("Paid", ConditionOperator::LessThan, literal("true"))).is_err());
        assert!(convert(leaf("Qty", ConditionOperator::Contains, literal("1"))).is_err());
        assert!(convert(leaf("Qty", ConditionOperator::Equals, literal("abc"))).is_err());
        assert!(convert(leaf("Loose", ConditionOperator::Equals, literal("5"))).is_err());
        assert!(convert(leaf("PC", ConditionOperator::Equals, literal("5 USD"))).is_err());
        assert!(convert(leaf("Missing", ConditionOperator::IsEmpty, None)).is_err());
        assert!(convert(leaf(
            "PC",
            ConditionOperator::Equals,
            Some(ConditionOperand::Column { column: "Qty".into() })
        ))
        .is_err());
    }

    #[test]
    fn money_literals_may_name_their_currency() {
        assert_eq!(
            split_money_literal(" 10.50 EUR "),
            Ok((rust_decimal::Decimal::new(1050, 2), Some("EUR".into())))
        );
        assert_eq!(split_money_literal("7"), Ok((rust_decimal::Decimal::new(7, 0), None)));
        assert!(split_money_literal("10 eur").is_err());
        assert!(split_money_literal("ten").is_err());
    }

    #[test]
    fn link_enum_read_only_and_variable_currency_rules_are_validated() {
        let mut cols = columns();
        cols.insert(
            "Customer".into(),
            ColumnEvalMeta::new(FieldType::Link("Customers".into()), None),
        );
        cols.insert(
            "OtherCustomer".into(),
            ColumnEvalMeta::new(FieldType::Link("customers".into()), None),
        );
        cols.insert(
            "Vendor".into(),
            ColumnEvalMeta::new(FieldType::Link("Vendors".into()), None),
        );
        cols.insert(
            "Stage".into(),
            ColumnEvalMeta::new(FieldType::parse("enum_ledger(draft, sent)").unwrap(), None),
        );
        cols.insert(
            "Total".into(),
            ColumnEvalMeta::new(FieldType::Money, Some("EUR".into())).with_read_only(true),
        );
        cols.insert(
            "Wait".into(),
            ColumnEvalMeta::new(FieldType::Duration(crate::field_type::FieldPrecision::default()), None),
        );
        cols.insert(
            "UpdatedAt".into(),
            ColumnEvalMeta::new(FieldType::Instant(crate::field_type::FieldPrecision::default()), None),
        );

        let rule_with = |condition: ConditionGroup, continuation: ButtonContinuation| TableInteractionRule {
            name: "check".into(),
            description: String::new(),
            enabled: true,
            position: 0,
            event: InteractionTriggerEvent::BeforeSave,
            save_scope: InteractionSaveScope::Both,
            only_when_changed_columns: Vec::new(),
            condition: InteractionCondition::Simple(condition),
            dialog: dialog("d", vec![button("ok", continuation)]),
            extra_dialogs: Vec::new(),
        };
        let one = |node| ConditionGroup {
            combinator: ConditionCombinator::All,
            items: vec![node],
        };

        // Valid link, enum, and variable-currency money comparisons.
        assert!(validate_rule_against_columns(
            "Orders",
            &rule_with(one(leaf("Customer", ConditionOperator::Equals, literal("42"))), ButtonContinuation::Proceed),
            &cols,
        ).is_ok());
        assert!(validate_rule_against_columns(
            "Orders",
            &rule_with(
                one(leaf("Customer", ConditionOperator::Equals, Some(ConditionOperand::Column { column: "OtherCustomer".into() }))),
                ButtonContinuation::Proceed,
            ),
            &cols,
        ).is_ok());
        assert!(validate_rule_against_columns(
            "Orders",
            &rule_with(one(leaf("Stage", ConditionOperator::Equals, literal("draft"))), ButtonContinuation::Proceed),
            &cols,
        ).is_ok());
        assert!(validate_rule_against_columns(
            "Orders",
            &rule_with(one(leaf("Loose", ConditionOperator::Equals, literal("10 USD"))), ButtonContinuation::Proceed),
            &cols,
        ).is_ok());

        // Invalid link literal, cross-target link comparison, ordering on link/enum,
        // unknown enum option, bare variable-currency literal, and SetFields into read-only/link.
        let invalid_cases = [
            rule_with(one(leaf("Customer", ConditionOperator::Equals, literal("abc"))), ButtonContinuation::Proceed),
            rule_with(one(leaf("Customer", ConditionOperator::Equals, literal("0"))), ButtonContinuation::Proceed),
            rule_with(one(leaf("Customer", ConditionOperator::LessThan, literal("5"))), ButtonContinuation::Proceed),
            rule_with(
                one(leaf("Customer", ConditionOperator::Equals, Some(ConditionOperand::Column { column: "Vendor".into() }))),
                ButtonContinuation::Proceed,
            ),
            rule_with(one(leaf("Stage", ConditionOperator::Equals, literal("closed"))), ButtonContinuation::Proceed),
            rule_with(one(leaf("Stage", ConditionOperator::Contains, literal("dr"))), ButtonContinuation::Proceed),
            rule_with(one(leaf("Loose", ConditionOperator::Equals, literal("10"))), ButtonContinuation::Proceed),
            rule_with(
                one(leaf("Note", ConditionOperator::IsEmpty, None)),
                ButtonContinuation::SetFields {
                    assignments: vec![FieldAssignment {
                        column: "Total".into(),
                        value: FieldValueSource::Literal { value: "5".into() },
                    }],
                    next: AfterSetFields::Proceed,
                },
            ),
            rule_with(
                one(leaf("Note", ConditionOperator::IsEmpty, None)),
                ButtonContinuation::SetFields {
                    assignments: vec![FieldAssignment {
                        column: "Customer".into(),
                        value: FieldValueSource::Column { column: "Note".into() },
                    }],
                    next: AfterSetFields::Proceed,
                },
            ),
            rule_with(
                one(leaf("Note", ConditionOperator::IsEmpty, None)),
                ButtonContinuation::SetFields {
                    assignments: vec![FieldAssignment {
                        column: "Customer".into(),
                        value: FieldValueSource::Literal { value: "not-an-id".into() },
                    }],
                    next: AfterSetFields::Proceed,
                },
            ),
        ];
        for rule in invalid_cases {
            assert!(validate_rule_against_columns("Orders", &rule, &cols).is_err(), "{rule:?}");
        }

        // Duration and Instant convert cleanly to jiff-backed Steel comparators.
        let duration_steel = condition_to_steel(
            "Orders",
            &one(leaf("Wait", ConditionOperator::GreaterThan, literal("PT1H"))),
            &cols,
        )
        .unwrap();
        assert!(duration_steel.contains("(duration-gt (steel_get_column \"Orders\" \"Wait\") \"PT1H\")"), "{duration_steel}");

        let instant_steel = condition_to_steel(
            "Orders",
            &one(leaf("UpdatedAt", ConditionOperator::LessThan, literal("2026-01-01T00:00:00Z"))),
            &cols,
        )
        .unwrap();
        assert!(instant_steel.contains("(instant-lt (steel_get_column \"Orders\" \"UpdatedAt\") \"2026-01-01T00:00:00Z\")"), "{instant_steel}");
    }
}

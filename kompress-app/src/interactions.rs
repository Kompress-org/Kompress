//! Interactive dialogs for the frontends: stepping a save or delete through
//! a table's interaction rules, checking rules before they are stored, and
//! the editor's "Convert to Steel".
//!
//! Frontends describe columns by the type names the server reports; they
//! are parsed into `FieldType` here, once, and the rest stays typed.

use std::collections::HashMap;

use anyhow::{Result, anyhow};
use common::field_type::FieldType;
use common::interaction::{
    ColumnEvalMeta, ConditionGroup, TableInteractionRule, condition_to_steel,
    validate_rule_against_columns, validate_table_interactions,
};
use common::interaction_eval::{
    InteractionEvalRequest, InteractionStepOutcome, step_interactions,
    validate_interaction_steel_script,
};
use serde::{Deserialize, Serialize};

/// A column as a frontend knows it.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct InteractionColumn {
    /// The column's display name, as rules name it.
    pub name: String,
    /// The type name the server reports, such as `money` or `link(orders)`.
    pub field_type: String,
    /// The currency of a money column's amounts, when it is fixed.
    #[serde(default)]
    pub currency: Option<String>,
    /// Whether the column is computed or derived and cannot be filled by rules.
    #[serde(default)]
    pub read_only: bool,
}

/// The columns by name, their types parsed.
pub fn column_metas(columns: &[InteractionColumn]) -> Result<HashMap<String, ColumnEvalMeta>> {
    columns
        .iter()
        .map(|column| {
            let field_type = FieldType::parse(&column.field_type).map_err(|error| {
                anyhow!("column {} has an unknown type: {error}", column.name)
            })?;
            let currency = column.currency.clone().filter(|code| !code.is_empty());
            if let Some(code) = &currency {
                common::money::require_iso_currency_code(code).map_err(|error| anyhow!(error))?;
            }
            Ok((
                column.name.clone(),
                ColumnEvalMeta::new(field_type, currency).with_read_only(column.read_only),
            ))
        })
        .collect()
}

/// The next step of a save or delete: proceed, cancel, fill fields, show a
/// dialog or block. Call it again with the pressed button until it says to
/// proceed or stops.
pub fn step_table_interactions(
    rules: &[TableInteractionRule],
    request: &InteractionEvalRequest,
) -> Result<InteractionStepOutcome> {
    step_interactions(rules, request).map_err(|error| anyhow!(error))
}

/// The Steel condition that holds exactly when `group` does.
pub fn convert_condition_to_steel(
    table_name: &str,
    group: &ConditionGroup,
    columns: &[InteractionColumn],
) -> Result<String> {
    condition_to_steel(table_name, group, &column_metas(columns)?).map_err(|error| anyhow!(error))
}

/// Checks a table's rules before they are stored: their structure, that
/// every column they name is a column of the table, and that every Steel
/// script is allowed.
pub fn validate_table_interaction_rules(
    table_name: &str,
    rules: &[TableInteractionRule],
    columns: &[InteractionColumn],
) -> Result<()> {
    validate_table_interactions(rules).map_err(|error| anyhow!(error))?;
    let columns = column_metas(columns)?;
    for rule in rules {
        validate_rule_against_columns(table_name, rule, &columns)
            .map_err(|error| anyhow!("interaction rule {}: {error}", rule.name))?;
        for script in rule.steel_scripts() {
            validate_interaction_steel_script(script, table_name)
                .map_err(|error| anyhow!("interaction rule {}: {error}", rule.name))?;
        }
    }
    Ok(())
}

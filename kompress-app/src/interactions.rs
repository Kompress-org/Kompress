//! Save warning rules for the frontends: evaluating a table's warning rules
//! against a form before saving, and validating rules before they are stored.

use std::collections::HashMap;

use anyhow::{Result, anyhow};
use common::field_type::FieldType;
use common::interaction::{
    ColumnEvalMeta, InteractionEvalRequest, TableInteractionRule, TriggeredWarning,
    evaluate_save_warnings, validate_interaction_steel_script, validate_rule_against_columns,
    validate_table_interactions,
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
            Ok((column.name.clone(), ColumnEvalMeta::new(field_type, currency)))
        })
        .collect()
}

/// Evaluates all applicable save-warning rules and returns the warnings whose
/// Steel conditions returned `#true`.
pub fn evaluate_table_warnings(
    rules: &[TableInteractionRule],
    request: &InteractionEvalRequest,
) -> Result<Vec<TriggeredWarning>> {
    evaluate_save_warnings(rules, request).map_err(|error| anyhow!(error))
}

/// Checks a table's warning rules before they are stored: structure, column
/// references, and Steel script allowlist.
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
        validate_interaction_steel_script(&rule.condition_script, table_name)
            .map_err(|error| anyhow!("interaction rule {}: {error}", rule.name))?;
    }
    Ok(())
}

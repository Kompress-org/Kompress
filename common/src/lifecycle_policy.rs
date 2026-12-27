//! Table-specific ownership, approval and numeric ledger restrictions.

use serde::{Deserialize, Serialize};
use std::collections::BTreeSet;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileApprovalPolicy {
    #[default]
    SealAllRows,
    KeepOpen,
}

#[derive(Clone, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TableLifecyclePolicy {
    /// Physical in storage, a public alias in blueprints and RPCs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_link_column: Option<String>,
    /// Refuse changes in closed periods. A public date alias, physical in storage.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub closed_period_date_column: Option<String>,
    pub on_profile_approval: ProfileApprovalPolicy,
    /// An absent restriction preserves the behavior of older blueprints.
    /// Physical names in storage, public aliases in blueprints and RPCs.
    #[serde(skip_serializing_if = "BTreeSet::is_empty")]
    pub nonnegative_ledger_columns: BTreeSet<String>,
}

impl TableLifecyclePolicy {
    /// Older catalogs and blueprints wrote every default explicitly. Accept
    /// equivalent settings but never weaken a restriction or invent ownership.
    pub fn deserialize_stored<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        use serde::de::Error;

        let mut value = serde_json::Value::deserialize(input)?;
        if let Some(fields) = value.as_object_mut() {
            if let Some(previous) = fields.remove("allow_ledger_projections_when_frozen") {
                bool::deserialize(previous).map_err(D::Error::custom)?;
            }
            for (key, default) in [
                ("freeze_mode", "manual"),
                ("unfreeze_policy", "allowed"),
                ("retirement", "enabled"),
            ] {
                if let Some(old) = fields.remove(key) && old.as_str() != Some(default) {
                    return Err(D::Error::custom(format!(
                        "Unsupported lifecycle_policy.{key} = {old}. Review the restriction before removing it to use the standard record actions."
                    )));
                }
            }
            if let Some(parent) = fields.remove("parent_freeze_link_column")
                && !parent.is_null()
                && fields.get("owner_link_column") != Some(&parent)
            {
                return Err(D::Error::custom(format!(
                    "Review lifecycle_policy.parent_freeze_link_column = {parent}. Use owner_link_column only for a true owner, or remove the parent lock for an ordinary reference."
                )));
            }
        }
        let policy = Self::deserialize(value).map_err(D::Error::custom)?;
        policy.validate_invariants().map_err(D::Error::custom)?;
        Ok(policy)
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    pub fn validate_invariants(&self) -> Result<(), &'static str> {
        if self.owner_link_column.as_deref().is_some_and(|alias| alias.trim().is_empty()) {
            return Err("owner_link_column must not be blank");
        }
        if self.closed_period_date_column.as_deref().is_some_and(|alias| alias.trim().is_empty()) {
            return Err("closed_period_date_column must not be blank");
        }
        if self.nonnegative_ledger_columns.iter().any(|name| name.trim().is_empty()) {
            return Err("nonnegative_ledger_columns must not contain blank names");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn stored_defaults_normalize_without_changing_approval_or_ownership() {
        let policy = TableLifecyclePolicy::deserialize_stored(json!({
            "freeze_mode": "manual",
            "unfreeze_policy": "allowed",
            "retirement": "enabled",
            "parent_freeze_link_column": "col_2",
            "owner_link_column": "col_2",
            "on_profile_approval": "keep_open"
        })).unwrap();
        assert_eq!(serde_json::to_value(policy).unwrap(), json!({
            "owner_link_column": "col_2", "on_profile_approval": "keep_open"
        }));
        assert!(TableLifecyclePolicy::deserialize_stored(json!({})).unwrap().is_default());
    }

    #[test]
    fn ledger_restrictions_round_trip_without_changing_legacy_defaults() {
        let value = json!({"nonnegative_ledger_columns":["Money", "Stock"]});
        let policy = TableLifecyclePolicy::deserialize_stored(value.clone()).unwrap();
        assert_eq!(serde_json::to_value(policy).unwrap()["nonnegative_ledger_columns"],
            value["nonnegative_ledger_columns"]);
        assert!(TableLifecyclePolicy::deserialize_stored(json!({
            "nonnegative_ledger_columns": [" "]
        })).is_err());
    }

    #[test]
    fn obsolete_restrictions_need_an_explicit_decision() {
        for (field, value) in [
            ("freeze_mode", "on_insert"),
            ("freeze_mode", "workflow_or_module"),
            ("freeze_mode", "none"),
            ("unfreeze_policy", "forbidden"),
            ("unfreeze_policy", "audited_with_reason"),
            ("retirement", "disabled"),
            ("parent_freeze_link_column", "customer"),
        ] {
            let error = TableLifecyclePolicy::deserialize_stored(json!({(field): value})).unwrap_err();
            assert!(error.to_string().contains(field));
        }
    }
}

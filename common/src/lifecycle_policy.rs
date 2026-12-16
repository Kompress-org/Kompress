//! Per-table row lifecycle policy data model shared by the server, blueprints,
//! and clients.
//!
//! `{}` deserializes as the default [`TableLifecyclePreset::Record`] policy.

use serde::{Deserialize, Serialize};

/// A named starting point for a table's lifecycle policy.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TableLifecyclePreset {
    /// Ordinary editable records.
    Record,
    /// A workflow can freeze these rows permanently.
    Document,
    /// Rows are sealed as they are written and never change.
    AppendOnly,
}

/// How rows get frozen.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum FreezeMode {
    /// Rows are never frozen by hand.
    None,
    /// A user freezes a row.
    #[default]
    Manual,
    /// A workflow or module freezes a row, e.g. when it issues a document.
    WorkflowOrModule,
    /// Every row is sealed as soon as it is inserted.
    OnInsert,
}

/// Whether a manually frozen row may be reopened.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum UnfreezePolicy {
    #[default]
    Allowed,
    /// Only with a reason; the frozen state is saved as a version first.
    AuditedWithReason,
    Forbidden,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RetirementPolicy {
    #[default]
    Enabled,
    Disabled,
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ProfileApprovalPolicy {
    #[default]
    SealAllRows,
    KeepOpen,
}

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct TableLifecyclePolicy {
    pub freeze_mode: FreezeMode,
    pub unfreeze_policy: UnfreezePolicy,
    /// Link column whose target row freezes this row while the parent is
    /// frozen or sealed. Stored as a physical column name in the catalog and as
    /// a display alias in public APIs and blueprints.
    pub parent_freeze_link_column: Option<String>,
    /// The one stored link that owns each row, independent of freeze and link modes.
    /// Physical in storage, a public alias in blueprints and RPCs.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub owner_link_column: Option<String>,
    pub retirement: RetirementPolicy,
    pub on_profile_approval: ProfileApprovalPolicy,
}

impl Default for TableLifecyclePolicy {
    fn default() -> Self {
        Self::from_preset(TableLifecyclePreset::Record)
    }
}

impl TableLifecyclePolicy {
    /// The retired projection switch was written to both catalog JSON and
    /// profile blueprints. Neither Boolean value grants permission to mutate
    /// a locked record. Keep the rest of the policy strictly validated.
    pub fn deserialize_stored<'de, D: serde::Deserializer<'de>>(input: D) -> Result<Self, D::Error> {
        let mut value = serde_json::Value::deserialize(input)?;
        if let Some(fields) = value.as_object_mut()
            && let Some(previous) = fields.remove("allow_ledger_projections_when_frozen")
        {
            bool::deserialize(previous).map_err(serde::de::Error::custom)?;
        }
        Self::deserialize(value).map_err(serde::de::Error::custom)
    }

    pub fn from_preset(preset: TableLifecyclePreset) -> Self {
        let record = Self {
            freeze_mode: FreezeMode::Manual,
            unfreeze_policy: UnfreezePolicy::Allowed,
            parent_freeze_link_column: None,
            owner_link_column: None,
            retirement: RetirementPolicy::Enabled,
            on_profile_approval: ProfileApprovalPolicy::SealAllRows,
        };
        match preset {
            TableLifecyclePreset::Record => record,
            TableLifecyclePreset::Document => Self {
                freeze_mode: FreezeMode::WorkflowOrModule,
                unfreeze_policy: UnfreezePolicy::Forbidden,
                ..record
            },
            TableLifecyclePreset::AppendOnly => Self {
                freeze_mode: FreezeMode::OnInsert,
                unfreeze_policy: UnfreezePolicy::Forbidden,
                retirement: RetirementPolicy::Disabled,
                ..record
            },
        }
    }

    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }

    /// Checks policy-level invariants that do not depend on database state.
    pub fn validate_invariants(&self) -> Result<(), &'static str> {
        if self.owner_link_column.as_deref().is_some_and(|alias| alias.trim().is_empty()) {
            return Err("owner_link_column must not be blank");
        }
        if self.freeze_mode == FreezeMode::OnInsert && self.unfreeze_policy != UnfreezePolicy::Forbidden {
            return Err("an append-only table must forbid unfreezing");
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_default_policy_is_the_record_preset_and_reads_from_an_empty_object() {
        let record = TableLifecyclePolicy::from_preset(TableLifecyclePreset::Record);
        assert_eq!(TableLifecyclePolicy::default(), record);
        assert!(record.is_default());
        assert_eq!(
            serde_json::from_value::<TableLifecyclePolicy>(serde_json::json!({})).unwrap(),
            record
        );
        assert_eq!(
            record.on_profile_approval,
            ProfileApprovalPolicy::SealAllRows
        );
    }

    #[test]
    fn policies_round_trip_in_snake_case_and_reject_unknown_fields() {
        let policy = TableLifecyclePolicy {
            parent_freeze_link_column: Some("Order".into()),
            ..TableLifecyclePolicy::from_preset(TableLifecyclePreset::Document)
        };
        assert!(!policy.is_default());
        let value = serde_json::to_value(&policy).unwrap();
        assert!(value.get("versioning_mode").is_none());
        assert_eq!(value["freeze_mode"], "workflow_or_module");
        assert_eq!(value["unfreeze_policy"], "forbidden");
        assert_eq!(
            serde_json::from_value::<TableLifecyclePolicy>(value).unwrap(),
            policy
        );
        assert!(
            serde_json::from_value::<TableLifecyclePolicy>(serde_json::json!({"freeze": "manual"}))
                .is_err()
        );
    }

    #[test]
    fn the_append_only_preset_seals_on_insert() {
        let policy = TableLifecyclePolicy::from_preset(TableLifecyclePreset::AppendOnly);
        assert_eq!(policy.freeze_mode, FreezeMode::OnInsert);
        assert_eq!(policy.unfreeze_policy, UnfreezePolicy::Forbidden);
        assert_eq!(policy.retirement, RetirementPolicy::Disabled);
        assert!(policy.validate_invariants().is_ok());
    }
}

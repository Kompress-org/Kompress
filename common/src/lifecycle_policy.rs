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
    /// Reference data uses the same history rule as other records.
    MasterData,
    /// A workflow can freeze these rows permanently.
    Document,
    /// Rows are sealed as they are written and never change.
    AppendOnly,
}

/// Keep the declared mode in exported blueprints, including older declarations.
/// Editable records with history now share one automatic rule.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum VersioningMode {
    Manual,
    /// Preserve referenced versions and states unchanged for at least 24 hours.
    #[default]
    AutoOnCopiedImpact,
    AutoOnEveryEdit,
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
    pub versioning_mode: VersioningMode,
    pub freeze_mode: FreezeMode,
    pub unfreeze_policy: UnfreezePolicy,
    /// Whether a frozen row still accepts ledger projections into its
    /// ledger-backed columns.
    pub allow_ledger_projections_when_frozen: bool,
    /// Link column whose target row freezes this row while the parent is
    /// frozen or sealed. Stored as a physical column name in the catalog and as
    /// a display alias in public APIs and blueprints.
    pub parent_freeze_link_column: Option<String>,
    pub retirement: RetirementPolicy,
    pub on_profile_approval: ProfileApprovalPolicy,
}

impl Default for TableLifecyclePolicy {
    fn default() -> Self {
        Self::from_preset(TableLifecyclePreset::Record)
    }
}

impl TableLifecyclePolicy {
    pub fn from_preset(preset: TableLifecyclePreset) -> Self {
        let record = Self {
            versioning_mode: VersioningMode::AutoOnCopiedImpact,
            freeze_mode: FreezeMode::Manual,
            unfreeze_policy: UnfreezePolicy::Allowed,
            allow_ledger_projections_when_frozen: true,
            parent_freeze_link_column: None,
            retirement: RetirementPolicy::Enabled,
            on_profile_approval: ProfileApprovalPolicy::SealAllRows,
        };
        match preset {
            TableLifecyclePreset::Record | TableLifecyclePreset::MasterData => record,
            TableLifecyclePreset::Document => Self {
                freeze_mode: FreezeMode::WorkflowOrModule,
                unfreeze_policy: UnfreezePolicy::Forbidden,
                ..record
            },
            TableLifecyclePreset::AppendOnly => Self {
                freeze_mode: FreezeMode::OnInsert,
                unfreeze_policy: UnfreezePolicy::Forbidden,
                allow_ledger_projections_when_frozen: false,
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
        if self.freeze_mode == FreezeMode::OnInsert {
            if self.unfreeze_policy != UnfreezePolicy::Forbidden {
                return Err("an append-only table must forbid unfreezing");
            }
            if self.allow_ledger_projections_when_frozen {
                return Err("a sealed append-only row accepts no ledger projection");
            }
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
        assert!(record.allow_ledger_projections_when_frozen);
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
        assert_eq!(value["versioning_mode"], "auto_on_copied_impact");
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
    fn editable_presets_agree_and_old_blueprint_declarations_round_trip() {
        for preset in [TableLifecyclePreset::Record, TableLifecyclePreset::MasterData, TableLifecyclePreset::Document] {
            assert_eq!(TableLifecyclePolicy::from_preset(preset).versioning_mode, VersioningMode::AutoOnCopiedImpact);
        }
        for mode in ["manual", "auto_on_every_edit"] {
            let policy: TableLifecyclePolicy = serde_json::from_value(serde_json::json!({
                "versioning_mode": mode,
            })).unwrap();
            assert_eq!(serde_json::to_value(policy).unwrap()["versioning_mode"], mode);
        }
    }

    #[test]
    fn the_append_only_preset_seals_on_insert() {
        let policy = TableLifecyclePolicy::from_preset(TableLifecyclePreset::AppendOnly);
        assert_eq!(policy.freeze_mode, FreezeMode::OnInsert);
        assert_eq!(policy.unfreeze_policy, UnfreezePolicy::Forbidden);
        assert!(!policy.allow_ledger_projections_when_frozen);
        assert_eq!(policy.retirement, RetirementPolicy::Disabled);
        assert!(policy.validate_invariants().is_ok());
    }
}

//! The profile blueprint file: what a superadmin declared to build a profile,
//! saved so another profile can be built from it.
//!
//! A blueprint holds declarations only: each table as the create-table request
//! that makes it, in display names, plus the settings applied to it
//! afterwards. Physical names, generated companions, default validation and
//! module bookkeeping are never stored; the importing server derives them
//! again through the same creation path the builder uses.
//!
//! The server and the clients read a blueprint with [`parse`]. It checks only
//! the file itself; whether the blueprint fits a destination is the server's
//! decision.

use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use serde_json::Value;
use uuid::Uuid;

use crate::carry::CarryTransfer;
use crate::field_type::FieldType;
use crate::lifecycle_policy::TableLifecyclePolicy;
use crate::qr_input_config::TableQrInputConfig;
use crate::ui_helper::TableUiHelperConfig;
use crate::money::MoneyRounding;
use crate::proto::kompress::analytics::ReportDefinition;
use crate::proto::kompress::common::CurrencyFill;
use crate::proto::kompress::table_definition::{
    AccountingDefinition, BooleanLedgerOperator, ColumnDefinition, ExchangeRateDefinition,
    GeneratedColumnAlias, LedgerPostingDefinition,
    LedgerPostingDirection as ProtoLedgerPostingDirection, LinkMode, LinkedValueDefinition,
    PostTableDefinitionRequest, RowCurrencyDefinition,
};
use crate::proto::kompress::table_script::ScriptEnforcement as ProtoScriptEnforcement;
use crate::row_currency::CurrencySource;

pub const FORMAT: &str = "kompress-profile-blueprint";
/// The current, and only accepted, profile blueprint contract.
pub const VERSION: u32 = 5;
/// The largest blueprint file accepted, in bytes.
pub const MAX_SIZE: usize = 16 * 1024 * 1024;

/// Settings a module adds to a profile, by name. Only the module reading them
/// knows their shape.
pub type BlueprintSettings = BTreeMap<String, Value>;

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct Blueprint {
    pub format: String,
    pub version: u32,
    pub source_profile: String,
    pub profile: ProfileContract,
    pub tables: Vec<TableDeclaration>,
    pub reports: Vec<ReportContract>,
    pub modules: Vec<String>,
    pub module_tables: Vec<ModuleTableCustomization>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub version_actions: Vec<VersionActions>,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct VersionActions {
    pub table: String,
    pub global: bool,
    pub manual: bool,
    pub buttons: Vec<String>,
    pub script: String,
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
pub struct ProfileContract {
    pub description: Option<String>,
    pub is_active: bool,
    #[serde(flatten, deserialize_with = "deserialize_blueprint_settings")]
    pub settings: BlueprintSettings,
}

/// One table as the superadmin declared it: the request that creates it and
/// the settings they applied to it afterwards, all in display names.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct TableDeclaration {
    pub name: String,
    #[serde(default, skip_serializing_if = "is_false")]
    pub global: bool,
    /// False for a table the blueprint needs but does not create: a local
    /// dependency the destination must already have, or a shared global
    /// table that is created only where it is missing.
    #[serde(default = "yes", skip_serializing_if = "is_true")]
    pub create: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub root_table: Option<String>,
    /// The currency money columns without their own currency take.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub default_currency: Option<String>,
    pub columns: Vec<ColumnDeclaration>,
    /// Names for generated columns, keyed by the name the server would give
    /// them, exactly as the builder sends them.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub generated_aliases: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub indexes: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub unique_groups: Vec<crate::proto::kompress::table_definition::UniqueGroup>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub row_display_columns: Vec<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub hidden_from_forms: Vec<String>,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub option_aliases: BTreeMap<String, Vec<OptionAliasContract>>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub validations: Vec<ValidationDeclaration>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scripts: Vec<ScriptDeclaration>,
    /// What the fields of a new record are filled with when it is opened
    /// from a record of this table.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub carry: Vec<CarryTransfer>,
    /// Dialogs shown before a save or delete, and what their buttons do.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub interactions: Vec<crate::interaction::TableInteractionRule>,
    /// Ownership by public column alias and the profile approval rule.
    #[serde(
        default,
        deserialize_with = "TableLifecyclePolicy::deserialize_stored",
        skip_serializing_if = "TableLifecyclePolicy::is_default"
    )]
    pub lifecycle_policy: TableLifecyclePolicy,
    /// Client-side QR input configuration for this table (`column_name` uses
    /// the column's public display alias).
    #[serde(default, skip_serializing_if = "TableQrInputConfig::is_default")]
    pub qr_input_config: TableQrInputConfig,
    /// Client-side UI helper configuration (such as Data Menu items) for this
    /// table; column references use public display aliases.
    #[serde(default, skip_serializing_if = "TableUiHelperConfig::is_default")]
    pub ui_helper: TableUiHelperConfig,
}

impl TableDeclaration {
    /// The create-table request this declaration stands for.
    pub fn to_request(&self, profile_name: &str) -> PostTableDefinitionRequest {
        PostTableDefinitionRequest {
            table_name: self.name.clone(),
            columns: self.columns.iter().map(ColumnDeclaration::to_definition).collect(),
            indexes: self.indexes.clone(),
            unique_groups: self.unique_groups.clone(),
            profile_name: if self.global {
                String::new()
            } else {
                profile_name.to_owned()
            },
            row_display_columns: self.row_display_columns.clone(),
            accounting_currency: self.default_currency.clone().unwrap_or_default(),
            global: self.global,
            generated_aliases: self
                .generated_aliases
                .iter()
                .map(|(generated_name, alias)| GeneratedColumnAlias {
                    generated_name: generated_name.clone(),
                    alias: alias.clone(),
                })
                .collect(),
            ..Default::default()
        }
    }

    /// The tables this declaration links to, by name. A linked value travels
    /// one of these links, so it adds none of its own.
    pub fn link_targets(&self) -> impl Iterator<Item = &str> + '_ {
        self.columns
            .iter()
            .filter_map(|column| column.field_type.as_ref()?.link_target())
    }

    /// Whether a declared column has this type, arguments aside.
    pub fn has_column_type(&self, field_type: &FieldType) -> bool {
        self.columns.iter().any(|column| {
            column
                .field_type
                .as_ref()
                .is_some_and(|declared| declared.same_type(field_type))
        })
    }

    /// The name a generated column carries: its alias, or the server's name.
    pub fn generated_name<'a>(&'a self, generated: &'a str) -> &'a str {
        self.generated_aliases
            .get(generated)
            .map(String::as_str)
            .unwrap_or(generated)
    }
}

/// One column of the create-table request.
#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ColumnDeclaration {
    pub name: String,
    /// `None` only for a linked value, whose type comes from its source.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub field_type: Option<FieldType>,
    /// How a LINK column keeps the row it points at.
    #[serde(default = "lookup", skip_serializing_if = "is_lookup")]
    pub link_mode: LinkMode,
    #[serde(default, rename = "where", skip_serializing_if = "BTreeMap::is_empty")]
    pub link_conditions: BTreeMap<String, String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub linked_value: Option<LinkedValueDeclaration>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub required: bool,
    #[serde(default, skip_serializing_if = "is_false")]
    pub unique: bool,
    #[serde(
        default = "no_rounding",
        with = "crate::money::rounding_serde",
        skip_serializing_if = "is_no_rounding"
    )]
    pub rounding: MoneyRounding,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub currency: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_currency: Option<RowCurrencyDeclaration>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub quantity_ledger: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub boolean_ledger: Option<BooleanLedger>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub ledger_postings: Vec<LedgerPostingDeclaration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accounting: Option<AccountingDeclaration>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub exchange_rate: Option<ExchangeRateDefinition>,
}

impl ColumnDeclaration {
    /// A plain column of this type, everything else left at its default.
    pub fn new(name: impl Into<String>, field_type: FieldType) -> Self {
        Self {
            name: name.into(),
            field_type: Some(field_type),
            link_mode: LinkMode::Lookup,
            link_conditions: BTreeMap::new(),
            linked_value: None,
            required: false,
            unique: false,
            rounding: MoneyRounding::None,
            currency: None,
            row_currency: None,
            quantity_ledger: false,
            boolean_ledger: None,
            ledger_postings: Vec::new(),
            accounting: None,
            exchange_rate: None,
        }
    }

    pub fn from_definition(definition: &ColumnDefinition) -> Result<Self, String> {
        if definition.child_reference.is_some() {
            return Err("Child reference columns are made by the server".into());
        }
        let mut link_conditions = BTreeMap::new();
        for condition in &definition.link_conditions {
            if link_conditions.insert(condition.linked_column.clone(), condition.own_column.clone()).is_some() {
                return Err(format!("Repeated linked column '{}' on '{}'", condition.linked_column, definition.name));
            }
        }
        let field_type = if definition.field_type.is_empty() {
            if definition.linked_value.is_none() {
                return Err("A column without a type must be a linked value".into());
            }
            None
        } else {
            Some(FieldType::parse(&definition.field_type).map_err(|error| error.to_string())?)
        };
        BooleanLedgerOperator::try_from(definition.boolean_ledger)
            .map_err(|error| error.to_string())?;
        Ok(Self {
            name: definition.name.clone(),
            link_conditions,
            field_type,
            link_mode: LinkMode::try_from(definition.link_mode).map_err(|error| error.to_string())?,
            linked_value: definition
                .linked_value
                .as_ref()
                .map(|linked| {
                    let declaration = LinkedValueDeclaration {
                        link_column: linked.link_column.clone(),
                        source_column: linked.source_column.clone(),
                        mode: LinkMode::try_from(linked.mode).map_err(|error| error.to_string())?,
                        overridable: linked.overridable,
                    };
                    declaration.check()?;
                    Ok::<_, String>(declaration)
                })
                .transpose()?,
            required: definition.required,
            unique: definition.unique,
            rounding: MoneyRounding::try_from(definition.rounding).map_err(|error| error.to_string())?,
            currency: (!definition.currency.is_empty()).then(|| definition.currency.clone()),
            row_currency: definition
                .row_currency
                .as_ref()
                .map(RowCurrencyDeclaration::from_definition)
                .transpose()?,
            quantity_ledger: definition.quantity_ledger,
            boolean_ledger: BooleanLedger::from_proto(definition.boolean_ledger),
            ledger_postings: definition
                .ledger_postings
                .iter()
                .map(LedgerPostingDeclaration::from_definition)
                .collect::<Result<Vec<_>, _>>()?,
            exchange_rate: definition.exchange_rate.clone(),
            accounting: definition
                .accounting
                .as_ref()
                .and_then(AccountingDeclaration::from_definition),
        })
    }

    pub fn to_definition(&self) -> ColumnDefinition {
        ColumnDefinition {
            name: self.name.clone(),
            field_type: self
                .field_type
                .as_ref()
                .map(ToString::to_string)
                .unwrap_or_default(),
            link_mode: self.link_mode as i32,
            link_conditions: self.link_conditions.iter().map(|(linked, own)| {
                crate::proto::kompress::table_definition::LinkCondition {
                    linked_column: linked.clone(),
                    own_column: own.clone(),
                }
            }).collect(),
            rounding: self.rounding as i32,
            quantity_ledger: self.quantity_ledger,
            currency: self.currency.clone().unwrap_or_default(),
            required: self.required,
            unique: self.unique,
            boolean_ledger: BooleanLedger::to_proto(self.boolean_ledger),
            linked_value: self
                .linked_value
                .as_ref()
                .map(|linked| LinkedValueDefinition {
                    link_column: linked.link_column.clone(),
                    source_column: linked.source_column.clone(),
                    mode: linked.mode as i32,
                    overridable: linked.overridable,
                }),
            row_currency: self.row_currency.as_ref().map(RowCurrencyDeclaration::to_definition),
            ledger_postings: self
                .ledger_postings
                .iter()
                .map(|posting| LedgerPostingDefinition {
                    link_column: posting.link_column.clone(),
                    target_column: posting.target_column.clone(),
                    date_column: posting.date_column.clone().unwrap_or_default(),
                    direction: posting.direction.to_proto(),
                })
                .collect(),
            child_reference: None,
            exchange_rate: self.exchange_rate.clone(),
            accounting: self.accounting.as_ref().map(AccountingDeclaration::to_definition),
        }
    }
}

/// Optional column bindings for an ACCOUNTING column declaration.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct AccountingDeclaration {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub name_column: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tax_point_date_column: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub accounting_amount_column: Option<String>,
}

impl AccountingDeclaration {
    pub fn from_definition(definition: &AccountingDefinition) -> Option<Self> {
        let name_column = (!definition.name_column.is_empty()).then(|| definition.name_column.clone());
        let tax_point_date_column = (!definition.tax_point_date_column.is_empty())
            .then(|| definition.tax_point_date_column.clone());
        let accounting_amount_column = (!definition.accounting_amount_column.is_empty())
            .then(|| definition.accounting_amount_column.clone());
        (name_column.is_some() || tax_point_date_column.is_some() || accounting_amount_column.is_some()).then_some(Self {
            name_column,
            tax_point_date_column,
            accounting_amount_column,
        })
    }

    pub fn to_definition(&self) -> AccountingDefinition {
        AccountingDefinition {
            name_column: self.name_column.clone().unwrap_or_default(),
            tax_point_date_column: self.tax_point_date_column.clone().unwrap_or_default(),
            accounting_amount_column: self.accounting_amount_column.clone().unwrap_or_default(),
        }
    }
}

/// A column showing a value of the row a LINK column points at.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LinkedValueDeclaration {
    pub link_column: String,
    pub source_column: String,
    /// COPIED reads the value at the version its link saved.
    #[serde(default = "lookup", skip_serializing_if = "is_lookup")]
    pub mode: LinkMode,
    /// COPIED only: the row may keep its own value instead of the copied one.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub overridable: bool,
}

impl LinkedValueDeclaration {
    /// Only a COPIED value can be overridden: a LOOKUP value always reads its row.
    pub fn check(&self) -> Result<(), String> {
        if self.overridable && self.mode == LinkMode::Lookup {
            return Err(format!(
                "linked value from '{}' must be COPIED to be overridable",
                self.link_column
            ));
        }
        Ok(())
    }
}

#[derive(Clone, Copy, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum BooleanLedger {
    Any,
    All,
}

impl BooleanLedger {
    pub fn from_proto(value: i32) -> Option<Self> {
        match BooleanLedgerOperator::try_from(value).ok()? {
            BooleanLedgerOperator::Any => Some(Self::Any),
            BooleanLedgerOperator::All => Some(Self::All),
            BooleanLedgerOperator::Unspecified => None,
        }
    }

    pub fn to_proto(value: Option<Self>) -> i32 {
        match value {
            Some(Self::Any) => BooleanLedgerOperator::Any as i32,
            Some(Self::All) => BooleanLedgerOperator::All as i32,
            None => BooleanLedgerOperator::Unspecified as i32,
        }
    }
}

/// A money column whose currency differs per row.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct RowCurrencyDeclaration {
    /// The name of the generated currency column; empty for the server's.
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub column: String,
    pub fill: CurrencyFillDeclaration,
}

/// Who fills a row's currency. Sources are named by display names.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(tag = "kind", rename_all = "snake_case", deny_unknown_fields)]
pub enum CurrencyFillDeclaration {
    Manual,
    DefaultFromSource { source: CurrencySource },
    LockedToSource { source: CurrencySource },
}

impl RowCurrencyDeclaration {
    pub fn from_definition(definition: &RowCurrencyDefinition) -> Result<Self, String> {
        let source = CurrencySource {
            link_column: definition.source_link_column.clone(),
            source_column: definition.source_column.clone(),
        };
        let fill = match CurrencyFill::try_from(definition.fill).map_err(|error| error.to_string())? {
            CurrencyFill::Unspecified => return Err("Unspecified currency fill".into()),
            CurrencyFill::Manual => CurrencyFillDeclaration::Manual,
            CurrencyFill::DefaultFromSource => CurrencyFillDeclaration::DefaultFromSource { source },
            CurrencyFill::LockedToSource => CurrencyFillDeclaration::LockedToSource { source },
        };
        Ok(Self {
            column: definition.column.clone(),
            fill,
        })
    }

    pub fn to_definition(&self) -> RowCurrencyDefinition {
        let (fill, source) = match &self.fill {
            CurrencyFillDeclaration::Manual => (CurrencyFill::Manual, None),
            CurrencyFillDeclaration::DefaultFromSource { source } => {
                (CurrencyFill::DefaultFromSource, Some(source))
            }
            CurrencyFillDeclaration::LockedToSource { source } => {
                (CurrencyFill::LockedToSource, Some(source))
            }
        };
        RowCurrencyDefinition {
            column: self.column.clone(),
            fill: fill as i32,
            source_link_column: source.map(|source| source.link_column.clone()).unwrap_or_default(),
            source_column: source.map(|source| source.source_column.clone()).unwrap_or_default(),
        }
    }
}

/// How a quantity or money column posts into a quantity ledger: `add` posts
/// `x` as given, `subtract` flips the sign and posts `-x`.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, Ord, PartialEq, PartialOrd, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum LedgerPostingDirection {
    #[default]
    Add,
    Subtract,
}

impl LedgerPostingDirection {
    pub fn is_add(&self) -> bool {
        matches!(self, Self::Add)
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::Add => "add",
            Self::Subtract => "subtract",
        }
    }

    pub fn parse_str(value: &str) -> Result<Self, String> {
        match value {
            "add" => Ok(Self::Add),
            "subtract" => Ok(Self::Subtract),
            other => Err(format!("Unknown ledger posting direction '{other}'")),
        }
    }

    pub fn from_proto(value: i32) -> Result<Self, String> {
        match ProtoLedgerPostingDirection::try_from(value) {
            Ok(ProtoLedgerPostingDirection::Add) => Ok(Self::Add),
            Ok(ProtoLedgerPostingDirection::Subtract) => Ok(Self::Subtract),
            Err(_) => Err(format!("Unknown ledger posting direction {value}")),
        }
    }

    pub fn to_proto(self) -> i32 {
        match self {
            Self::Add => ProtoLedgerPostingDirection::Add as i32,
            Self::Subtract => ProtoLedgerPostingDirection::Subtract as i32,
        }
    }
}

/// A posting to a linked row, or to the same row for a money column.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct LedgerPostingDeclaration {
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub link_column: String,
    pub target_column: String,
    /// The DATE column dating each push, for ENUM_LEDGER targets only.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub date_column: Option<String>,
    /// Quantity ledger targets only: `add` (default) adds `x`, `subtract` adds `-x`.
    #[serde(default, skip_serializing_if = "LedgerPostingDirection::is_add")]
    pub direction: LedgerPostingDirection,
}

impl LedgerPostingDeclaration {
    pub fn from_definition(definition: &LedgerPostingDefinition) -> Result<Self, String> {
        Ok(Self {
            link_column: definition.link_column.clone(),
            target_column: definition.target_column.clone(),
            date_column: (!definition.date_column.is_empty()).then(|| definition.date_column.clone()),
            direction: LedgerPostingDirection::from_proto(definition.direction)?,
        })
    }
}

#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Ord, PartialOrd, Serialize)]
#[serde(deny_unknown_fields)]
pub struct OptionAliasContract {
    pub canonical_value: String,
    pub display_alias: String,
}

/// What the superadmin changed in a column's validation: the fields of its
/// validation document that differ from the one the server creates with the
/// column. Everything else stays the importing server's default.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ValidationDeclaration {
    pub column: String,
    #[serde(default, skip_serializing_if = "serde_json::Map::is_empty")]
    pub changes: serde_json::Map<String, Value>,
    #[serde(default, skip_serializing_if = "is_false")]
    pub locked: bool,
}

/// A Steel script in the aliases its author writes.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ScriptDeclaration {
    pub column: String,
    pub script: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// The equation shown for the script. Absent when it is the one the
    /// server suggests from the script, which importing suggests again.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub display_equation: Option<String>,
    #[serde(default, skip_serializing_if = "ScriptEnforcement::is_strict")]
    pub enforcement: ScriptEnforcement,
}

impl ScriptDeclaration {
    /// The display equation a blueprint records for `script`, written in
    /// aliases: `equation` trimmed, or none when it is empty or the one the
    /// server would suggest anyway.
    pub fn declared_equation(equation: Option<&str>, script: &str) -> Option<String> {
        let equation = equation.map(str::trim).filter(|equation| !equation.is_empty())?;
        (equation != crate::steel::formula::suggested_equation(script))
            .then(|| equation.to_string())
    }
}

/// Whether a row may keep an explicit manual value for this script target.
#[derive(Clone, Copy, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(rename_all = "snake_case")]
pub enum ScriptEnforcement {
    /// A differing value is rejected.
    #[default]
    Strict,
    /// An explicit manual value stays pinned even when it matches the script result.
    Overridable,
}

impl ScriptEnforcement {
    pub fn is_strict(&self) -> bool {
        *self == Self::Strict
    }

    pub fn from_proto(value: i32) -> Option<Self> {
        match ProtoScriptEnforcement::try_from(value).ok()? {
            ProtoScriptEnforcement::Strict => Some(Self::Strict),
            ProtoScriptEnforcement::Overridable => Some(Self::Overridable),
        }
    }

    pub fn to_proto(self) -> i32 {
        match self {
            Self::Strict => ProtoScriptEnforcement::Strict as i32,
            Self::Overridable => ProtoScriptEnforcement::Overridable as i32,
        }
    }

    /// The name stored in `table_scripts.enforcement`.
    pub fn as_db(self) -> &'static str {
        match self {
            Self::Strict => "strict",
            Self::Overridable => "overridable",
        }
    }

    pub fn from_db(value: &str) -> Option<Self> {
        match value {
            "strict" => Some(Self::Strict),
            "overridable" => Some(Self::Overridable),
            _ => None,
        }
    }
}

impl TryFrom<String> for ScriptEnforcement {
    type Error = serde::de::value::Error;

    fn try_from(value: String) -> Result<Self, Self::Error> {
        Self::from_db(&value).ok_or_else(|| {
            <Self::Error as serde::de::Error>::custom(format!("unknown script enforcement {value:?}"))
        })
    }
}

#[derive(Clone, Debug, Deserialize, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ReportContract {
    pub id: Uuid,
    pub definition: ReportDefinition,
}

/// What the superadmin changed in a table a module owns, relative to what the
/// module declares. Columns are keyed by the module's physical names, which
/// are the module's own contract; anything not listed keeps whatever default
/// the installed module gives it.
#[derive(Clone, Debug, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleTableCustomization {
    pub module: String,
    pub table: String,
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub columns: BTreeMap<String, ModuleColumnCustomization>,
    /// Physical names, replacing the module's row display columns.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub row_display_columns: Option<Vec<String>>,
    /// Validation changes, by physical column.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub validations: Vec<ValidationDeclaration>,
    /// Scripts in display names, by physical target column.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub scripts: Vec<ScriptDeclaration>,
}

#[derive(Clone, Debug, Default, Deserialize, Eq, PartialEq, Serialize)]
#[serde(deny_unknown_fields)]
pub struct ModuleColumnCustomization {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub alias: Option<String>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub required: Option<bool>,
    /// Whether forms hide the column, where that differs from the module's
    /// default.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hidden_from_forms: Option<bool>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub option_aliases: Vec<OptionAliasContract>,
}

impl ModuleColumnCustomization {
    pub fn is_empty(&self) -> bool {
        *self == Self::default()
    }
}

impl ModuleTableCustomization {
    pub fn is_empty(&self) -> bool {
        self.columns.is_empty()
            && self.row_display_columns.is_none()
            && self.validations.is_empty()
            && self.scripts.is_empty()
    }

    /// Every physical column this customization names.
    pub fn physical_columns(&self) -> impl Iterator<Item = &str> {
        self.columns
            .keys()
            .map(String::as_str)
            .chain(self.row_display_columns.iter().flatten().map(String::as_str))
            .chain(self.validations.iter().map(|item| item.column.as_str()))
            .chain(self.scripts.iter().map(|item| item.column.as_str()))
    }
}

/// Why a file is not a blueprint this version reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum ParseError {
    /// Larger than [`MAX_SIZE`].
    TooLarge,
    /// Not JSON, or JSON not shaped like a blueprint. Holds the parser's detail.
    Invalid(String),
    /// Another file kind, or another blueprint version.
    Unsupported { format: String, version: u32 },
}

/// Reads a blueprint file, refusing other kinds and versions and any field
/// the contract does not have.
pub fn parse(json: &str) -> Result<Blueprint, ParseError> {
    if json.len() > MAX_SIZE {
        return Err(ParseError::TooLarge);
    }
    #[derive(Deserialize)]
    struct Header {
        format: String,
        version: u32,
    }
    let header: Header =
        serde_json::from_str(json).map_err(|error| ParseError::Invalid(error.to_string()))?;
    if header.format != FORMAT || header.version != VERSION {
        return Err(ParseError::Unsupported {
            format: header.format,
            version: header.version,
        });
    }
    let mut blueprint: Blueprint =
        serde_json::from_str(json).map_err(|error| ParseError::Invalid(error.to_string()))?;
    normalize_documents(&mut blueprint)?;
    for table in &blueprint.tables {
        check_column_types(table)?;
        crate::carry::validate(&table.carry).map_err(|error| {
            ParseError::Invalid(format!("table '{}': {error}", table.name))
        })?;
        crate::interaction::validate_table_interactions(&table.interactions).map_err(|error| {
            ParseError::Invalid(format!("table '{}': {error}", table.name))
        })?;
    }
    Ok(blueprint)
}

/// Earlier files selected one renderer for every template in the profile.
fn normalize_documents(blueprint: &mut Blueprint) -> Result<(), ParseError> {
    for (old, format) in [("documents_text", "plain_text"), ("documents_typst", "typst")] {
        let Some(index) = blueprint.modules.iter().position(|module| module == old) else {
            continue;
        };
        if blueprint.modules.iter().any(|module| module == "documents")
            || blueprint.profile.settings.contains_key("documents")
        {
            return Err(ParseError::Invalid(format!(
                "Conflicting modules {old} and documents. Move the templates, bindings and activations into profile.documents and specify each template's format."
            )));
        }
        blueprint.modules[index] = "documents".into();
        for table in &mut blueprint.module_tables {
            if table.module == old {
                table.module = "documents".into();
            }
        }
        if let Some(mut settings) = blueprint.profile.settings.remove(old) {
            if let Some(templates) = settings.get_mut("templates").and_then(Value::as_array_mut) {
                for (index, template) in templates.iter_mut().enumerate() {
                    let Some(fields) = template.as_object_mut() else {
                        return Err(ParseError::Invalid(format!("Invalid profile.{old}.templates[{index}]")));
                    };
                    if fields.get("format").is_some_and(|value| value.as_str() != Some(format)) {
                        return Err(ParseError::Invalid(format!(
                            "profile.{old}.templates[{index}].format must be {format}. Use the documents module for mixed formats."
                        )));
                    }
                    fields.insert("format".into(), Value::String(format.into()));
                }
            }
            blueprint.profile.settings.insert("documents".into(), settings);
        }
    }
    Ok(())
}

/// Restore the normal module setting before the existing blueprint review and import.
pub fn parse_with_connections(json: &str, connections: &str) -> Result<Blueprint, ParseError> {
    #[derive(Deserialize)]
    #[serde(deny_unknown_fields)]
    struct Connections {
        format: String,
        version: u32,
        table_connections: Vec<Value>,
    }

    if json.len() + connections.len() > MAX_SIZE {
        return Err(ParseError::TooLarge);
    }
    let mut blueprint = parse(json)?;
    let file: Connections = serde_json::from_str(connections)
        .map_err(|error| ParseError::Invalid(error.to_string()))?;
    if file.format != "kompress-table-connections" || file.version != 1
        || file.table_connections.is_empty()
        || !blueprint.modules.iter().any(|module| module == "connect_tables")
        || blueprint.profile.settings.contains_key("table_connections")
    {
        return Err(ParseError::Invalid("Invalid connections file for this blueprint".into()));
    }
    blueprint.profile.settings.insert("table_connections".into(), Value::Array(file.table_connections));
    Ok(blueprint)
}

/// Checks that every declared column has a type, except a linked value, which
/// takes its source's.
fn check_column_types(table: &TableDeclaration) -> Result<(), ParseError> {
    for column in &table.columns {
        if column.field_type.is_some() == column.linked_value.is_some() {
            return Err(ParseError::Invalid(format!(
                "table '{}', column '{}': a column has a type unless it is a linked value",
                table.name, column.name
            )));
        }
        if let Some(linked) = &column.linked_value {
            linked.check().map_err(|error| {
                ParseError::Invalid(format!(
                    "table '{}', column '{}': {error}",
                    table.name, column.name
                ))
            })?;
        }
        if column
            .field_type
            .as_ref()
            .is_some_and(FieldType::is_child_reference)
        {
            return Err(ParseError::Invalid(format!(
                "table '{}', column '{}': child reference columns are made by the server",
                table.name, column.name
            )));
        }
    }
    Ok(())
}

fn is_false(value: &bool) -> bool {
    !*value
}

fn is_true(value: &bool) -> bool {
    *value
}

fn yes() -> bool {
    true
}

fn lookup() -> LinkMode {
    LinkMode::Lookup
}

fn is_lookup(mode: &LinkMode) -> bool {
    *mode == LinkMode::Lookup
}

fn no_rounding() -> MoneyRounding {
    MoneyRounding::None
}

fn is_no_rounding(value: &MoneyRounding) -> bool {
    *value == MoneyRounding::None
}

/// Reads flattened settings, refusing a name given twice.
pub fn deserialize_blueprint_settings<'de, D>(deserializer: D) -> Result<BlueprintSettings, D::Error>
where
    D: serde::Deserializer<'de>,
{
    struct SettingsVisitor;
    impl<'de> serde::de::Visitor<'de> for SettingsVisitor {
        type Value = BlueprintSettings;

        fn expecting(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            formatter.write_str("unique blueprint setting fields")
        }

        fn visit_map<A>(self, mut map: A) -> Result<Self::Value, A::Error>
        where
            A: serde::de::MapAccess<'de>,
        {
            let mut settings = BlueprintSettings::new();
            while let Some((key, value)) = map.next_entry::<String, Value>()? {
                if settings.insert(key.clone(), value).is_some() {
                    return Err(serde::de::Error::custom(format!(
                        "duplicate blueprint setting '{key}'"
                    )));
                }
            }
            Ok(settings)
        }
    }
    deserializer.deserialize_map(SettingsVisitor)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn link_conditions_round_trip_and_reject_duplicate_keys() {
        let mut link = ColumnDeclaration::new("Address", FieldType::Link("Addresses".into()));
        assert!(serde_json::to_value(&link).unwrap().get("where").is_none());
        link.link_conditions.insert("Owner".into(), "Buyer".into());
        assert_eq!(serde_json::to_value(&link).unwrap()["where"]["Owner"], "Buyer");
        let mut definition = link.to_definition();
        assert_eq!(ColumnDeclaration::from_definition(&definition), Ok(link));
        definition.link_conditions.push(definition.link_conditions[0].clone());
        assert!(ColumnDeclaration::from_definition(&definition).is_err());
    }

    #[test]
    fn copy_advice_preserves_both_table_scopes_and_only_travels_with_the_plan() {
        use crate::proto::kompress::table_definition::{
            BlueprintCopySuggestion, BlueprintTableRef, ImportProfileBlueprintRequest,
            PlanProfileBlueprintImportRequest, PlanProfileBlueprintImportResponse,
        };
        use prost::Message;

        let plan = PlanProfileBlueprintImportResponse {
            copy_suggestions: vec![BlueprintCopySuggestion {
                table: Some(BlueprintTableRef { name: "Products".into(), global: false }),
                column: "Price".into(),
                link_column: "Catalog".into(),
                source_table: Some(BlueprintTableRef { name: "Products".into(), global: true }),
                source_column: "List price".into(),
                overridable: true,
            }],
            ..Default::default()
        };
        let wire = plan.encode_to_vec();
        assert_eq!(wire[0], (4 << 3) | 2);
        let decoded = PlanProfileBlueprintImportResponse::decode(wire.as_slice()).unwrap();
        assert_eq!(decoded, plan);
        let json = serde_json::to_value(decoded).unwrap();
        let advice = &json["copy_suggestions"][0];
        assert_eq!(advice["table"]["global"], false);
        assert_eq!(advice["source_table"]["global"], true);
        assert_eq!(advice["overridable"], true);
        for request in [
            serde_json::to_value(PlanProfileBlueprintImportRequest::default()).unwrap(),
            serde_json::to_value(ImportProfileBlueprintRequest::default()).unwrap(),
        ] {
            assert!(request.get("copy_suggestions").is_none());
        }
    }

    #[test]
    fn money_posting_without_a_link_round_trips_as_a_local_balance() {
        let json = serde_json::json!({
            "name": "Total", "field_type": "money", "currency": "EUR",
            "ledger_postings": [{"target_column": "Outstanding"}]
        });
        let column: ColumnDeclaration = serde_json::from_value(json.clone()).unwrap();
        let definition = column.to_definition();
        assert!(definition.ledger_postings[0].link_column.is_empty());
        let restored = ColumnDeclaration::from_definition(&definition).unwrap();
        assert_eq!(serde_json::to_value(restored).unwrap(), json);
    }

    #[test]
    fn column_declarations_round_trip_through_definitions() {
        let mut plain = ColumnDeclaration::new("Name", FieldType::Text);
        plain.required = true;
        plain.unique = true;
        let mut manual = ColumnDeclaration::new("Amount", FieldType::Money);
        manual.rounding = MoneyRounding::HalfUp;
        manual.row_currency = Some(RowCurrencyDeclaration {
            column: "Currency".into(),
            fill: CurrencyFillDeclaration::Manual,
        });
        let mut locked = manual.clone();
        locked.row_currency = Some(RowCurrencyDeclaration {
            column: String::new(),
            fill: CurrencyFillDeclaration::LockedToSource {
                source: CurrencySource { link_column: "Account".into(), source_column: "Currency".into() },
            },
        });
        let mut defaulted = manual.clone();
        defaulted.row_currency.as_mut().unwrap().fill = CurrencyFillDeclaration::DefaultFromSource {
            source: CurrencySource { link_column: "Account".into(), source_column: "Currency".into() },
        };
        let mut posting = ColumnDeclaration::new("Posted", FieldType::Boolean);
        posting.boolean_ledger = Some(BooleanLedger::All);
        posting.ledger_postings = vec![LedgerPostingDeclaration {
            link_column: "Account".into(), target_column: "Balance".into(), date_column: Some("Date".into()),
            direction: LedgerPostingDirection::Add,
        }, LedgerPostingDeclaration {
            link_column: "Account".into(), target_column: "Total".into(), date_column: None,
            direction: LedgerPostingDirection::Subtract,
        }];
        let mut linked = ColumnDeclaration::new("Account name", FieldType::Text);
        linked.field_type = None;
        linked.linked_value = Some(LinkedValueDeclaration {
            link_column: "Account".into(), source_column: "Name".into(), mode: LinkMode::Copied,
            overridable: false,
        });
        let mut overridable = linked.clone();
        overridable.name = "Account note".into();
        overridable.linked_value.as_mut().unwrap().overridable = true;
        let mut link = ColumnDeclaration::new("Account", FieldType::Link("Accounts".into()));
        link.link_mode = LinkMode::Copied;
        for column in [plain, manual, locked, defaulted, posting, linked, overridable, link] {
            assert_eq!(ColumnDeclaration::from_definition(&column.to_definition()), Ok(column));
        }
    }

    #[test]
    fn definitions_reject_unknown_enums_and_missing_types() {
        let valid = ColumnDeclaration::new("Name", FieldType::Text).to_definition();
        for invalid in [
            ColumnDefinition { link_mode: 99, ..valid.clone() },
            ColumnDefinition { rounding: 99, ..valid.clone() },
            ColumnDefinition { boolean_ledger: 99, ..valid.clone() },
            ColumnDefinition { field_type: String::new(), ..valid.clone() },
            ColumnDefinition { field_type: "unknown".into(), ..valid.clone() },
            ColumnDefinition {
                linked_value: Some(LinkedValueDefinition { mode: 99, ..Default::default() }),
                ..valid.clone()
            },
            ColumnDefinition {
                linked_value: Some(LinkedValueDefinition { overridable: true, ..Default::default() }),
                ..valid.clone()
            },
            ColumnDefinition {
                row_currency: Some(RowCurrencyDefinition { fill: 99, ..Default::default() }),
                ..valid.clone()
            },
            ColumnDefinition {
                ledger_postings: vec![LedgerPostingDefinition {
                    link_column: "Account".into(), target_column: "Total".into(), date_column: String::new(), direction: 99,
                }],
                ..valid
            },
        ] {
            assert!(ColumnDeclaration::from_definition(&invalid).is_err());
        }
    }

    fn minimal() -> Value {
        serde_json::json!({
            "format": FORMAT,
            "version": VERSION,
            "source_profile": "dev",
            "profile": { "description": null, "is_active": true },
            "tables": [],
            "reports": [],
            "modules": [],
            "module_tables": [],
        })
    }

    fn with_tables(tables: Value) -> Result<Blueprint, ParseError> {
        let mut blueprint = minimal();
        blueprint["tables"] = tables;
        parse(&blueprint.to_string())
    }

    #[test]
    fn legacy_document_modules_preserve_settings_and_table_customizations() {
        for (old, format) in [("documents_text", "plain_text"), ("documents_typst", "typst")] {
            let mut input = minimal();
            input["modules"] = serde_json::json!([old]);
            input["module_tables"] = serde_json::json!([{
                "module": old, "table": "doc_runs", "columns": { "id": { "alias": "Number" } }
            }]);
            let mut settings = serde_json::json!({
                "templates": [{"name": "Invoice", "source_code": "original", "renderer_version": "v1"}],
                "enabled_templates": [{"root_table": "orders"}],
                "invoice_bindings": [{"field_path": "number"}]
            });
            input["profile"][old] = settings.clone();
            let parsed = parse(&input.to_string()).unwrap();
            assert_eq!(parsed.modules, ["documents"]);
            assert_eq!(parsed.module_tables[0].module, "documents");
            assert_eq!(parsed.module_tables[0].columns["id"].alias.as_deref(), Some("Number"));
            settings["templates"][0]["format"] = format.into();
            assert_eq!(parsed.profile.settings["documents"], settings);
            assert!(!parsed.profile.settings.contains_key(old));
            assert_eq!(parse(&serde_json::to_string(&parsed).unwrap()).unwrap(), parsed);
        }
    }

    #[test]
    fn legacy_document_modules_reject_conflicting_settings() {
        let mut input = minimal();
        input["modules"] = serde_json::json!(["documents_text"]);
        input["profile"]["documents_text"] = serde_json::json!({"templates": [{"format": "typst"}]});
        assert!(matches!(parse(&input.to_string()), Err(ParseError::Invalid(detail))
            if detail.contains("profile.documents_text.templates[0].format")));
        input["profile"]["documents"] = serde_json::json!({"templates": []});
        assert!(matches!(parse(&input.to_string()), Err(ParseError::Invalid(detail))
            if detail.contains("profile.documents")));
    }

    #[test]
    fn a_blueprint_round_trips() {
        let blueprint = parse(&minimal().to_string()).unwrap();
        assert_eq!(serde_json::to_value(&blueprint).unwrap(), minimal());
    }

    #[test]
    fn declarations_round_trip_leaving_defaults_out() {
        let tables = serde_json::json!([{
            "name": "orders",
            "columns": [
                { "name": "Customer", "field_type": "link(customers)", "link_mode": "Copied",
                  "required": true },
                { "name": "City", "linked_value": {
                    "link_column": "Customer", "source_column": "City", "mode": "Copied" } },
                { "name": "Note", "linked_value": {
                    "link_column": "Customer", "source_column": "Note", "mode": "Copied",
                    "overridable": true } },
                { "name": "Code", "field_type": "text", "unique": true },
                { "name": "Ordered", "field_type": "date" },
                { "name": "Total", "field_type": "money", "rounding": "half_up",
                  "row_currency": { "fill": { "kind": "default_from_source", "source": {
                      "link_column": "Customer", "source_column": "Currency" } } } },
                { "name": "Pieces", "field_type": "int", "ledger_postings": [
                    { "link_column": "Customer", "target_column": "Ordered pieces" }] },
                { "name": "Paid", "field_type": "boolean", "boolean_ledger": "all" },
            ],
            "generated_aliases": { "currency": "Order currency" },
            "hidden_from_forms": ["Code"],
            "validations": [{ "column": "Code", "changes": { "required": true }, "locked": true }],
            "scripts": [
                { "column": "Total", "script": "(+ 1 1)" },
                { "column": "Pieces", "script": "(+ 2 2)", "enforcement": "overridable" },
            ],
            "carry": [
                { "destination": { "kind": "this" },
                  "fields": { "Code": { "rule": "increment", "source": "Code" },
                              "Ordered": { "rule": "today" } } },
                { "destination": { "kind": "parent", "link_column": "Customer" },
                  "fields": { "City": { "rule": "copy", "source": "City" } } },
            ],
        }]);
        let blueprint = with_tables(tables.clone()).unwrap();
        let table = &blueprint.tables[0];
        assert!(table.create && !table.global);
        assert_eq!(table.columns[0].link_mode, LinkMode::Copied);
        assert_eq!(table.columns[1].field_type, None);
        assert!(!table.columns[1].linked_value.as_ref().unwrap().overridable);
        assert!(table.columns[2].linked_value.as_ref().unwrap().overridable);
        assert_eq!(table.link_targets().collect::<Vec<_>>(), ["customers"]);
        assert!(table.has_column_type(&FieldType::Money));
        assert_eq!(table.generated_name("currency"), "Order currency");
        assert_eq!(table.scripts[0].enforcement, ScriptEnforcement::Strict);
        assert_eq!(table.scripts[1].enforcement, ScriptEnforcement::Overridable);
        assert_eq!(serde_json::to_value(&blueprint).unwrap()["tables"], tables);
        assert!(table.lifecycle_policy.is_default());
    }

    #[test]
    fn script_display_equations_round_trip_and_stay_optional() {
        let tables = serde_json::json!([{
            "name": "orders",
            "columns": [
                { "name": "Total", "field_type": "int" },
                { "name": "Pieces", "field_type": "int" },
            ],
            "scripts": [
                { "column": "Total", "script": "(+ 1 1)" },
                { "column": "Pieces", "script": "(+ 2 2)", "display_equation": "two pairs" },
            ],
        }]);
        let blueprint = with_tables(tables.clone()).unwrap();
        assert_eq!(blueprint.tables[0].scripts[0].display_equation, None);
        assert_eq!(
            blueprint.tables[0].scripts[1].display_equation.as_deref(),
            Some("two pairs")
        );
        assert_eq!(serde_json::to_value(&blueprint).unwrap()["tables"], tables);

        let script = r#"(decimal-mul (steel_get_column "Price") 2)"#;
        assert_eq!(ScriptDeclaration::declared_equation(None, script), None);
        assert_eq!(ScriptDeclaration::declared_equation(Some("  "), script), None);
        assert_eq!(
            ScriptDeclaration::declared_equation(Some(" Price × 2 "), script),
            None
        );
        assert_eq!(
            ScriptDeclaration::declared_equation(Some(" Price doubled "), script),
            Some("Price doubled".to_string())
        );
    }

    #[test]
    fn version_actions_default_off_and_round_trip_global_buttons_and_events() {
        let mut profile = minimal();
        let empty = parse(&profile.to_string()).unwrap();
        assert!(empty.version_actions.is_empty());
        assert!(serde_json::to_value(empty).unwrap().get("version_actions").is_none());
        profile["version_actions"] = serde_json::json!([{
            "table": "Invoices", "global": true, "manual": false, "buttons": ["Reviewed"],
            "script": r#"(when (changed-to? "Stav" "k") (create-version "Order confirmed"))"#,
        }]);
        let configured = parse(&profile.to_string()).unwrap();
        assert_eq!(serde_json::to_value(configured).unwrap()["version_actions"], profile["version_actions"]);
        profile["version_actions"][0]["snapshots"] = serde_json::json!([]);
        assert!(parse(&profile.to_string()).is_err());
    }

    #[test]
    fn lifecycle_policy_round_trips_and_omits_default_record_policy() {
        let legacy = serde_json::json!([{
            "name": "notes",
            "columns": [{ "name": "Body", "field_type": "text" }],
        }]);
        let parsed_legacy = with_tables(legacy.clone()).unwrap();
        assert!(parsed_legacy.tables[0].lifecycle_policy.is_default());
        assert_eq!(serde_json::to_value(&parsed_legacy).unwrap()["tables"], legacy);

        let with_policy = serde_json::json!([{
            "name": "invoices",
            "columns": [
                { "name": "Customer", "field_type": "link(customers)" },
                { "name": "Total", "field_type": "money" },
            ],
            "lifecycle_policy": {
                "on_profile_approval": "keep_open",
            },
        }]);
        let parsed = with_tables(with_policy.clone()).unwrap();
        assert_eq!(serde_json::to_value(&parsed).unwrap()["tables"], with_policy);
        let mut older = with_policy.clone();
        older[0]["lifecycle_policy"] = serde_json::json!({
            "freeze_mode": "manual", "unfreeze_policy": "allowed", "retirement": "enabled",
            "parent_freeze_link_column": null, "on_profile_approval": "keep_open",
        });
        assert_eq!(serde_json::to_value(with_tables(older).unwrap()).unwrap()["tables"], with_policy);
        let mut restricted = with_policy.clone();
        restricted[0]["lifecycle_policy"]["parent_freeze_link_column"] = "Customer".into();
        assert!(matches!(
            with_tables(restricted),
            Err(ParseError::Invalid(detail)) if detail.contains("parent_freeze_link_column")
        ));

        for previous in [true, false] {
            let mut older = with_policy.clone();
            older[0]["lifecycle_policy"]["allow_ledger_projections_when_frozen"] = previous.into();
            let imported = with_tables(older).unwrap();
            assert_eq!(serde_json::to_value(imported).unwrap()["tables"], with_policy);
        }
        let mut invalid = with_policy.clone();
        invalid[0]["lifecycle_policy"]["allow_ledger_projections_when_frozen"] = "yes".into();
        assert!(with_tables(invalid).is_err());

        assert!(parsed.tables[0].lifecycle_policy.owner_link_column.is_none());
        let mut owned = with_policy.clone();
        owned[0]["lifecycle_policy"]["owner_link_column"] = serde_json::json!("Customer");
        let parsed = with_tables(owned.clone()).unwrap();
        assert_eq!(parsed.tables[0].lifecycle_policy.owner_link_column.as_deref(), Some("Customer"));
        assert_eq!(serde_json::to_value(&parsed).unwrap()["tables"], owned);
        owned[0]["lifecycle_policy"]["owner_link_column"] = serde_json::json!(["Customer", "Other"]);
        assert!(with_tables(owned).is_err());
        let mut obsolete = with_policy;
        obsolete[0]["lifecycle_policy"]["versioning_mode"] = serde_json::json!("manual");
        assert!(matches!(
            with_tables(obsolete),
            Err(ParseError::Invalid(detail)) if detail.contains("versioning_mode")
        ));
    }

    #[test]
    fn script_enforcement_round_trips_through_proto_and_db() {
        for enforcement in [ScriptEnforcement::Strict, ScriptEnforcement::Overridable] {
            assert_eq!(ScriptEnforcement::from_proto(enforcement.to_proto()), Some(enforcement));
            assert_eq!(ScriptEnforcement::from_db(enforcement.as_db()), Some(enforcement));
        }
        assert_eq!(ScriptEnforcement::from_proto(99), None);
        assert_eq!(ScriptEnforcement::from_db("loose"), None);
    }

    #[test]
    fn carry_rules_out_of_order_are_refused() {
        let tables = serde_json::json!([{
            "name": "orders",
            "columns": [{ "name": "Code", "field_type": "text" }],
            "carry": [
                { "destination": { "kind": "parent", "link_column": "Customer" },
                  "fields": { "Code": { "rule": "clear" } } },
                { "destination": { "kind": "this" },
                  "fields": { "Code": { "rule": "clear" } } },
            ],
        }]);
        assert!(matches!(with_tables(tables), Err(ParseError::Invalid(_))));
    }

    #[test]
    fn interaction_rules_round_trip_and_are_validated() {
        let rule = serde_json::json!({
            "name": "zero price",
            "condition_script": "(or (blank? \"Price\") (money-eq @Price (money-new \"EUR\" 0)))",
            "title": "Price is {Price}",
            "body": "Save anyway?",
            "tone": "warning",
            "focus_column": "Price",
        });
        let tables = serde_json::json!([{
            "name": "orders",
            "columns": [{ "name": "Price", "field_type": "money" }],
            "interactions": [rule],
        }]);
        let blueprint = with_tables(tables).unwrap();
        let interactions = &blueprint.tables[0].interactions;
        assert_eq!(interactions.len(), 1);
        assert!(interactions[0].enabled);
        let written = serde_json::to_value(&blueprint).unwrap();
        assert_eq!(
            written["tables"][0]["interactions"][0]["condition_script"],
            rule["condition_script"]
        );
        assert_eq!(parse(&written.to_string()).unwrap(), blueprint);

        let without = with_tables(serde_json::json!([{
            "name": "orders",
            "columns": [{ "name": "Price", "field_type": "money" }],
        }]))
        .unwrap();
        assert!(without.tables[0].interactions.is_empty());
        assert!(serde_json::to_value(&without).unwrap()["tables"][0].get("interactions").is_none());

        let mut empty_script = rule.clone();
        empty_script["condition_script"] = serde_json::json!("  ");
        assert!(matches!(
            with_tables(serde_json::json!([{
                "name": "orders",
                "columns": [{ "name": "Price", "field_type": "money" }],
                "interactions": [empty_script],
            }])),
            Err(ParseError::Invalid(_))
        ));
    }

    #[test]
    fn a_declaration_is_the_request_that_creates_it() {
        let blueprint = with_tables(serde_json::json!([{
            "name": "orders",
            "default_currency": "EUR",
            "columns": [
                { "name": "Customer", "field_type": "link(customers)", "link_mode": "Copied" },
                { "name": "City", "linked_value": {
                    "link_column": "Customer", "source_column": "City" } },
                { "name": "Total", "field_type": "money", "row_currency": {
                    "column": "Cur", "fill": { "kind": "manual" } } },
            ],
        }]))
        .unwrap();
        let request = blueprint.tables[0].to_request("dev");
        assert_eq!(request.profile_name, "dev");
        assert_eq!(request.accounting_currency, "EUR");
        let [customer, city, total] = request.columns.as_slice() else {
            panic!("three columns");
        };
        assert_eq!(customer.field_type, "link(customers)");
        assert_eq!(customer.link_mode, LinkMode::Copied as i32);
        assert_eq!(city.field_type, "");
        assert_eq!(city.linked_value.as_ref().unwrap().mode, LinkMode::Lookup as i32);
        let row_currency = total.row_currency.as_ref().unwrap();
        assert_eq!(row_currency.fill, CurrencyFill::Manual as i32);
        assert_eq!(row_currency.column, "Cur");
    }

    #[test]
    fn only_a_copied_linked_value_can_be_overridable() {
        let tables = serde_json::json!([{ "name": "orders", "columns": [
            { "name": "City", "linked_value": {
                "link_column": "Customer", "source_column": "City", "overridable": true } },
        ] }]);
        assert!(matches!(with_tables(tables), Err(ParseError::Invalid(_))));
        let definition = ColumnDefinition {
            name: "City".into(),
            linked_value: Some(LinkedValueDefinition {
                link_column: "Customer".into(),
                source_column: "City".into(),
                mode: LinkMode::Copied as i32,
                overridable: true,
            }),
            ..Default::default()
        };
        let declaration = ColumnDeclaration::from_definition(&definition).unwrap();
        assert!(declaration.linked_value.as_ref().unwrap().overridable);
        assert_eq!(declaration.to_definition().linked_value, definition.linked_value);
    }

    #[test]
    fn a_column_has_a_type_unless_it_is_a_linked_value() {
        for column in [
            serde_json::json!({ "name": "Nothing" }),
            serde_json::json!({ "name": "Both", "field_type": "text", "linked_value": {
                "link_column": "Customer", "source_column": "City" } }),
        ] {
            let tables = serde_json::json!([{ "name": "orders", "columns": [column] }]);
            assert!(matches!(with_tables(tables), Err(ParseError::Invalid(_))));
        }
    }

    #[test]
    fn other_kinds_and_versions_are_refused() {
        let mut older = minimal();
        older["version"] = (VERSION - 1).into();
        assert_eq!(
            parse(&older.to_string()),
            Err(ParseError::Unsupported { format: FORMAT.into(), version: VERSION - 1 })
        );
        let mut other = minimal();
        other["format"] = "something-else".into();
        assert!(matches!(parse(&other.to_string()), Err(ParseError::Unsupported { .. })));
        assert!(matches!(parse("{}"), Err(ParseError::Invalid(_))));
        assert!(matches!(parse("not json"), Err(ParseError::Invalid(_))));
    }

    #[test]
    fn unknown_fields_and_types_are_refused() {
        let mut extra = minimal();
        extra["extra"] = true.into();
        assert!(matches!(parse(&extra.to_string()), Err(ParseError::Invalid(_))));
        for column in [
            serde_json::json!({ "name": "A", "field_type": "text", "extra": 1 }),
            serde_json::json!({ "name": "A", "field_type": "nope" }),
            serde_json::json!({ "name": "A", "field_type": "text", "link_mode": "Sometimes" }),
        ] {
            let tables = serde_json::json!([{ "name": "orders", "columns": [column] }]);
            assert!(matches!(with_tables(tables), Err(ParseError::Invalid(_))));
        }
    }

    #[test]
    fn separate_connections_match_an_embedded_blueprint() {
        let mut profile = minimal();
        profile["modules"] = serde_json::json!(["connect_tables"]);
        let file = serde_json::json!({
            "format": "kompress-table-connections", "version": 1,
            "table_connections": [{"name": "Invoice", "groups": [{"targets": [{"on_issue": []}]}]}],
        });
        let split = parse_with_connections(&profile.to_string(), &file.to_string()).unwrap();
        profile["profile"]["table_connections"] = file["table_connections"].clone();
        assert_eq!(split, parse(&profile.to_string()).unwrap());
        assert!(parse_with_connections(&profile.to_string(), &file.to_string()).is_err());
    }

    #[test]
    fn separate_connections_require_the_module_and_a_valid_file() {
        let mut profile = minimal();
        let file = serde_json::json!({
            "format": "kompress-table-connections", "version": 1, "table_connections": [{"name": "Invoice"}],
        });
        assert!(parse_with_connections(&profile.to_string(), &file.to_string()).is_err());
        profile["modules"] = serde_json::json!(["connect_tables"]);
        for (key, value) in [
            ("format", Value::from(FORMAT)), ("version", Value::from(2)),
            ("table_connections", serde_json::json!([])), ("extra", Value::Null),
        ] {
            let mut invalid = file.clone();
            invalid[key] = value;
            assert!(parse_with_connections(&profile.to_string(), &invalid.to_string()).is_err());
        }
    }

    #[test]
    fn a_setting_given_twice_is_refused() {
        let json = minimal().to_string().replacen(
            "\"is_active\":true",
            "\"is_active\":true,\"accounting\":1,\"accounting\":2",
            1,
        );
        let Err(ParseError::Invalid(detail)) = parse(&json) else {
            panic!("a duplicate setting was read");
        };
        assert!(detail.contains("duplicate blueprint setting 'accounting'"), "{detail}");
    }

    #[test]
    fn oversized_files_are_refused() {
        assert_eq!(parse(&" ".repeat(MAX_SIZE + 1)), Err(ParseError::TooLarge));
    }

    #[test]
    fn accounting_bindings_round_trip_through_column_definition() {
        let mut column = ColumnDeclaration::new(
            "accounting",
            FieldType::Accounting(crate::field_type::AccountingField::Accounting),
        );
        column.accounting = Some(AccountingDeclaration {
            name_column: Some("C.dokladu".into()),
            tax_point_date_column: Some("Datum".into()),
            accounting_amount_column: Some("EUR".into()),
        });
        let proto = column.to_definition();
        assert_eq!(
            proto.accounting,
            Some(AccountingDefinition {
                name_column: "C.dokladu".into(),
                tax_point_date_column: "Datum".into(),
                accounting_amount_column: "EUR".into(),
            })
        );
        let restored = ColumnDeclaration::from_definition(&proto).unwrap();
        assert_eq!(restored, column);
    }

    #[test]
    fn table_ui_helper_defaults_and_round_trips_in_blueprint() {
        let mut json = minimal();
        json["tables"] = serde_json::json!([{
            "name": "Tovar",
            "columns": [{ "name": "C.Karty", "field_type": "link(Skladova_karta)" }],
            "ui_helper": {
                "data_menu": [
                    { "kind": "linked_column", "link_column": "C.Karty", "source_column": "Datum", "label": "Dátum karty" },
                    { "kind": "linked_column", "link_column": "C.Karty", "source_column": "Pocet_MJ", "label": "Na sklade" }
                ]
            }
        }]);
        let parsed = parse(&json.to_string()).unwrap();
        assert_eq!(parsed.tables[0].ui_helper.data_menu.len(), 2);
        let reencoded = serde_json::to_string(&parsed).unwrap();
        assert_eq!(parse(&reencoded).unwrap(), parsed);
    }
}

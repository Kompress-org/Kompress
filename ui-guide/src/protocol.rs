//! Socket and MCP allowlists. No session, profile, row, error arguments, or opaque JSON.
pub use crate::types::GuideError;
use crate::{
    snapshot::{ActiveKey, NavEntry, ScreenSection},
    types::*,
};
use serde::{Deserialize, Serialize};

macro_rules! message {
    ($name:ident { $($field:ident : $ty:ty),* $(,)? }) => {
        #[derive(Clone, Debug, Serialize, Deserialize)]
        #[cfg_attr(feature = "schemas", derive(schemars::JsonSchema))]
        #[serde(deny_unknown_fields)]
        pub struct $name { $(pub $field: $ty),* }
    };
}

message!(Empty {});
message!(PermissionResource { kind: ResourceKind, table: Option<UserText>, area: Option<StructArea> });
message!(ExplainKeyRequest { key: String });
message!(ExplainFieldRequest {
    table: UserText,
    column: UserText
});
message!(ExplainErrorRequest { key: FluentKey });
message!(SearchHelpRequest { query: String });
message!(ModuleStatusRequest { module: Option<String> });
message!(InspectSchemaRequest { table: UserText });
message!(ExplainAuthorityRequest {
    role: UserText,
    resource: PermissionResource,
    action: PermissionAction
});
message!(InspectValidationRequest { table: UserText, column: Option<UserText> });
message!(DiagnosticSummaryRequest { component: Option<DiagnosticComponent> });

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "tool",
    content = "arguments",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum GuideRequest {
    WhereAmI(Empty),
    ActiveKeys(Empty),
    ExplainKey(ExplainKeyRequest),
    Navigation(Empty),
    ListTables(Empty),
    ExplainField(ExplainFieldRequest),
    ExplainError(ExplainErrorRequest),
    SearchHelp(SearchHelpRequest),
    MyPermissions(Empty),
    AccountingState(Empty),
    ModuleStatus(ModuleStatusRequest),
    InspectSchema(InspectSchemaRequest),
    ExplainAuthority(ExplainAuthorityRequest),
    InspectValidation(InspectValidationRequest),
    DiagnosticSummary(DiagnosticSummaryRequest),
}

impl GuideRequest {
    /// The only public JSON parser. Never expose serde's input-bearing errors.
    pub fn parse(bytes: &[u8]) -> Result<Self, GuideError> {
        if bytes.len() > MAX_MESSAGE_BYTES {
            return Err(GuideError::InvalidRequest);
        }
        let request: Self =
            serde_json::from_slice(bytes).map_err(|_| GuideError::InvalidRequest)?;
        request.validate()?;
        Ok(request)
    }

    /// Shape checks supplement the closed enum vocabulary; actual permission and
    /// identifier existence checks remain on the server.
    pub fn validate(&self) -> Result<(), GuideError> {
        let valid_name = |name: &UserText| !name.as_str().is_empty();
        let valid = match self {
            Self::ExplainKey(request) => {
                !request.key.is_empty() && request.key.chars().count() <= 128
            }
            Self::SearchHelp(request) => request.query.len() <= 512,
            Self::ModuleStatus(request) => {
                request.module.as_deref().is_none_or(is_slug)
            }
            Self::ExplainField(request) => {
                valid_name(&request.table) && valid_name(&request.column)
            }
            Self::InspectSchema(request) => valid_name(&request.table),
            Self::ExplainAuthority(request) => {
                valid_name(&request.role)
                    && request.resource.valid()
                    && request.resource.accepts(request.action)
            }
            Self::InspectValidation(request) => {
                valid_name(&request.table) && request.column.as_ref().is_none_or(valid_name)
            }
            Self::WhereAmI(_)
            | Self::ActiveKeys(_)
            | Self::Navigation(_)
            | Self::ListTables(_)
            | Self::ExplainError(_)
            | Self::MyPermissions(_)
            | Self::AccountingState(_)
            | Self::DiagnosticSummary(_) => true,
        };
        if valid {
            Ok(())
        } else {
            Err(GuideError::InvalidRequest)
        }
    }

    pub fn tool_name(&self) -> &'static str {
        match self {
            Self::WhereAmI(_) => "where_am_i",
            Self::ActiveKeys(_) => "active_keys",
            Self::ExplainKey(_) => "explain_key",
            Self::Navigation(_) => "navigation",
            Self::ListTables(_) => "list_tables",
            Self::ExplainField(_) => "explain_field",
            Self::ExplainError(_) => "explain_error",
            Self::SearchHelp(_) => "search_help",
            Self::MyPermissions(_) => "my_permissions",
            Self::AccountingState(_) => "accounting_state",
            Self::ModuleStatus(_) => "module_status",
            Self::InspectSchema(_) => "inspect_schema",
            Self::ExplainAuthority(_) => "explain_authority",
            Self::InspectValidation(_) => "inspect_validation",
            Self::DiagnosticSummary(_) => "diagnostic_summary",
        }
    }

    pub fn is_local(&self) -> bool {
        matches!(
            self,
            Self::WhereAmI(_)
                | Self::ActiveKeys(_)
                | Self::ExplainKey(_)
                | Self::Navigation(_)
        )
    }
}

pub const MAX_MESSAGE_BYTES: usize = 64 * 1024;
/// A listing's share of a message; the rest is room for the envelope around it.
const MAX_LISTING_BYTES: usize = MAX_MESSAGE_BYTES - 1024;
/// Keeps the leading items that fit in one message, and says whether any were left out.
pub fn fit_listing<T: Serialize>(items: Vec<T>) -> (Vec<T>, bool) {
    let total = items.len();
    let mut used = 0;
    let kept: Vec<T> = items
        .into_iter()
        .take_while(|item| {
            // The separator between items is one byte.
            used += serde_json::to_vec(item).map_or(MAX_LISTING_BYTES, |json| json.len()) + 1;
            used <= MAX_LISTING_BYTES
        })
        .collect();
    let truncated = kept.len() < total;
    (kept, truncated)
}

macro_rules! output {
    ($name:ident { $($(#[$meta:meta])* $field:ident : $ty:ty),* $(,)? }) => {
        #[derive(Clone, Debug, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)] pub struct $name { $($(#[$meta])* pub $field: $ty),* }
    };
}

output!(Location {
    page: String,
    mode: ModeKind,
    focus: FocusKind,
    overlay: OverlayKind,
    current_table: Option<UserText>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    title: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    sections: Vec<ScreenSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    actions: Vec<String>,
});
output!(Keys { active_keys: Vec<ActiveKey> });
output!(KeyExplanation { binding: Option<ActiveKey> });
output!(Navigation { items: Vec<NavEntry> });
output!(VisibleTable {
    name: UserText,
    kind: TableKind
});
output!(Tables { tables: Vec<VisibleTable>, truncated: bool });
output!(Permission {
    resource: PermissionResource,
    action: PermissionAction,
    effect: PermissionEffect
});
output!(FieldType { kind: String, precision: Option<u32> });
output!(FieldExplanation {
    field_type: FieldType,
    required: bool,
    required_by: Vec<String>,
    format_hint: FormatHint,
    meaning: FieldMeaning
});
output!(ErrorExplanation { known: bool, template: Option<String> });
output!(HelpEntry { id: String, title_key: FluentKey, text: String });
output!(HelpResults { entries: Vec<HelpEntry> });
output!(Permissions { rules: Vec<Permission> });
output!(AccountingPeriod {
    kind: PeriodKind,
    start: String,
    end: String,
    open: bool,
    predecessor_closed: bool
});
output!(AccountingState { periods: Vec<AccountingPeriod>, profile_approved: bool });
output!(ModuleState { module: String, enabled: bool, missing_setup: Vec<SetupStepCategory> });
output!(Modules { modules: Vec<ModuleState> });
output!(SchemaColumn {
    name: UserText,
    field_type: FieldType,
    required: bool,
    required_by: Vec<String>,
    hidden: bool
});
output!(SchemaLink {
    column: UserText,
    target_table: UserText
});
output!(SchemaIndex { columns: Vec<UserText> });
output!(Schema { columns: Vec<SchemaColumn>, links: Vec<SchemaLink>, indexes: Vec<SchemaIndex>, script_target_columns: Vec<UserText> });
output!(Authority {
    allowed: bool,
    origin: DecisionOrigin,
    grantable: bool
});
output!(ValidationRule {
    column: UserText,
    category: ValidationCategory,
    assigned: bool,
    required: bool,
    locked: bool
});
output!(Validation { rules: Vec<ValidationRule> });
output!(ComponentHealth { component: DiagnosticComponent, healthy: bool });
output!(Diagnostics { components: Vec<ComponentHealth> });

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "tool",
    content = "result",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum GuideResponse {
    WhereAmI(Location),
    ActiveKeys(Keys),
    ExplainKey(KeyExplanation),
    Navigation(Navigation),
    ListTables(Tables),
    ExplainField(FieldExplanation),
    ExplainError(ErrorExplanation),
    SearchHelp(HelpResults),
    MyPermissions(Permissions),
    AccountingState(AccountingState),
    ModuleStatus(Modules),
    InspectSchema(Schema),
    ExplainAuthority(Authority),
    InspectValidation(Validation),
    DiagnosticSummary(Diagnostics),
}

impl GuideResponse {
    pub fn tool_name(&self) -> &'static str {
        match self {
            Self::WhereAmI(_) => "where_am_i",
            Self::ActiveKeys(_) => "active_keys",
            Self::ExplainKey(_) => "explain_key",
            Self::Navigation(_) => "navigation",
            Self::ListTables(_) => "list_tables",
            Self::ExplainField(_) => "explain_field",
            Self::ExplainError(_) => "explain_error",
            Self::SearchHelp(_) => "search_help",
            Self::MyPermissions(_) => "my_permissions",
            Self::AccountingState(_) => "accounting_state",
            Self::ModuleStatus(_) => "module_status",
            Self::InspectSchema(_) => "inspect_schema",
            Self::ExplainAuthority(_) => "explain_authority",
            Self::InspectValidation(_) => "inspect_validation",
            Self::DiagnosticSummary(_) => "diagnostic_summary",
        }
    }
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "status",
    content = "result",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum WireResponse {
    Ok(GuideResponse),
    Error(GuideError),
}

impl PermissionResource {
    pub fn accepts(&self, action: PermissionAction) -> bool {
        match action {
            PermissionAction::Manage => self.kind == ResourceKind::StructuralArea,
            PermissionAction::Create | PermissionAction::EditOwn | PermissionAction::DeleteOwn => {
                self.kind == ResourceKind::Templates
            }
            _ => !matches!(self.kind, ResourceKind::StructuralArea | ResourceKind::Templates),
        }
    }

    pub fn valid(&self) -> bool {
        match self.kind {
            ResourceKind::Table => {
                self.table.as_ref().is_some_and(|t| !t.as_str().is_empty()) && self.area.is_none()
            }
            ResourceKind::StructuralArea => self.table.is_none() && self.area.is_some(),
            ResourceKind::Profile
            | ResourceKind::Templates
            | ResourceKind::Journal
            | ResourceKind::ExchangeRates
            | ResourceKind::Diagnostics
            | ResourceKind::AllData
            | ResourceKind::AllJournals
            | ResourceKind::AllExchangeRates => self.table.is_none() && self.area.is_none(),
        }
    }
}

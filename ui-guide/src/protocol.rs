//! Socket and MCP allowlists. No session, profile, row, error arguments, or opaque JSON.
pub use crate::types::GuideError;
use crate::{
    catalog::{DestinationRef, Step},
    snapshot::ActiveKey,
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
#[derive(Clone, Debug, Serialize, Deserialize)]
#[cfg_attr(feature = "schemas", derive(schemars::JsonSchema))]
#[serde(
    tag = "kind",
    content = "id",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum BlockTarget {
    Action(ActionId),
    Workflow(WorkflowId),
}
message!(Empty {});
message!(PermissionResource { kind: ResourceKind, table: Option<UserText>, area: Option<StructArea> });
message!(ExplainKeyRequest { key: String });
message!(FindDestinationRequest { query: String });
message!(RouteToRequest { destination: DestinationRef });
message!(HowToRequest { workflow: WorkflowId });
message!(WhyBlockedRequest {
    target: BlockTarget
});
message!(ExplainFieldRequest {
    table: UserText,
    column: UserText
});
message!(ExplainErrorRequest { key: FluentKey });
message!(SearchHelpRequest { query: String });
message!(ModuleStatusRequest { module: Option<ModuleId> });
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
    ListTables(Empty),
    FindDestination(FindDestinationRequest),
    RouteTo(RouteToRequest),
    HowTo(HowToRequest),
    WhyBlocked(WhyBlockedRequest),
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
            Self::FindDestination(request) => request.query.len() <= 512,
            Self::SearchHelp(request) => request.query.len() <= 512,
            Self::RouteTo(request) => request.destination.valid(),
            Self::ExplainField(request) => {
                valid_name(&request.table) && valid_name(&request.column)
            }
            Self::InspectSchema(request) => valid_name(&request.table),
            Self::ExplainAuthority(request) => {
                valid_name(&request.role)
                    && request.resource.valid()
                    && ((request.resource.kind == ResourceKind::StructuralArea)
                        == (request.action == PermissionAction::Manage))
            }
            Self::InspectValidation(request) => {
                valid_name(&request.table) && request.column.as_ref().is_none_or(valid_name)
            }
            Self::WhereAmI(_)
            | Self::ActiveKeys(_)
            | Self::ListTables(_)
            | Self::HowTo(_)
            | Self::WhyBlocked(_)
            | Self::ExplainError(_)
            | Self::MyPermissions(_)
            | Self::AccountingState(_)
            | Self::ModuleStatus(_)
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
            Self::ListTables(_) => "list_tables",
            Self::FindDestination(_) => "find_destination",
            Self::RouteTo(_) => "route_to",
            Self::HowTo(_) => "how_to",
            Self::WhyBlocked(_) => "why_blocked",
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
            Self::WhereAmI(_) | Self::ActiveKeys(_) | Self::ExplainKey(_)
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
    ($name:ident { $($field:ident : $ty:ty),* $(,)? }) => {
        #[derive(Clone, Debug, Serialize, Deserialize)]
        #[serde(deny_unknown_fields)] pub struct $name { $(pub $field: $ty),* }
    };
}
output!(Location { page: PageKind, mode: ModeKind, focus: FocusKind, overlay: OverlayKind, current_table: Option<UserText> });
output!(Keys { active_keys: Vec<ActiveKey> });
output!(KeyExplanation { binding: Option<ActiveKey> });
output!(VisibleTable {
    name: UserText,
    kind: TableKind
});
output!(Tables { tables: Vec<VisibleTable>, truncated: bool });
output!(DestinationMatch {
    destination: DestinationRef,
    label_key: FluentKey,
    label: String
});
output!(Destinations { destinations: Vec<DestinationMatch>, truncated: bool });
// The keys that do this action on a page once the user is not typing. A key bound only
// in a mode the user would not be in is left out, since pressing it would do nothing.
output!(ActionKeys { action: ActionId, keys: Vec<String> });
// The words that run a command in this client's command line.
output!(CommandWords { alias: CommandAlias, words: Vec<String> });
output!(Route { reachable: bool, steps: Vec<Step> });
output!(WorkflowHelp { available: bool, steps: Vec<Step>, preconditions: Vec<PreconditionId>, confirmations: Vec<ConfirmationId>, effects: Vec<EffectId>, blockers: Vec<BlockReason> });
output!(Permission {
    resource: PermissionResource,
    action: PermissionAction,
    effect: PermissionEffect
});
output!(BlockReason { kind: BlockReasonKind, precondition: Option<PreconditionId>, module: Option<ModuleId>, required_permission: Option<Permission>, remediation: Option<DestinationRef> });
output!(BlockExplanation { reasons: Vec<BlockReason>, to_check: Vec<PreconditionId> });
output!(FieldType { kind: FieldKind, precision: Option<u32> });
output!(FieldExplanation {
    field_type: FieldType,
    required: bool,
    required_by: Vec<String>,
    format_hint: FormatHint,
    meaning: FieldMeaning
});
output!(ErrorExplanation { known: bool, template: Option<String> });
output!(HelpEntry { id: HelpTopicId, title_key: FluentKey, text: String, destination: Option<DestinationRef> });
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
output!(ModuleState { module: ModuleId, enabled: bool, missing_setup: Vec<SetupStepCategory> });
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
output!(ComponentHealth { component: DiagnosticComponent, healthy: bool, fix_destination: Option<DestinationRef> });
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
    ListTables(Tables),
    FindDestination(Destinations),
    RouteTo(Route),
    HowTo(WorkflowHelp),
    WhyBlocked(BlockExplanation),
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
            Self::ListTables(_) => "list_tables",
            Self::FindDestination(_) => "find_destination",
            Self::RouteTo(_) => "route_to",
            Self::HowTo(_) => "how_to",
            Self::WhyBlocked(_) => "why_blocked",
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
    pub fn valid(&self) -> bool {
        match self.kind {
            ResourceKind::Table => {
                self.table.as_ref().is_some_and(|t| !t.as_str().is_empty()) && self.area.is_none()
            }
            ResourceKind::StructuralArea => self.table.is_none() && self.area.is_some(),
            ResourceKind::Profile
            | ResourceKind::Journal
            | ResourceKind::ExchangeRates
            | ResourceKind::Diagnostics
            | ResourceKind::AllData
            | ResourceKind::AllJournals
            | ResourceKind::AllExchangeRates => self.table.is_none() && self.area.is_none(),
        }
    }
}

impl WorkflowHelp {
    /// Shared by unmapped and denied workflows, without revealing which case.
    pub fn unavailable() -> Self {
        Self {
            available: false,
            steps: Vec::new(),
            preconditions: Vec::new(),
            confirmations: Vec::new(),
            effects: Vec::new(),
            blockers: Vec::new(),
        }
    }
}

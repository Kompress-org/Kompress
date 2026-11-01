//! Explicit allowlist. Client builders must exhaustively match their page enum;
//! never serialize a page, buffer, form, or Debug representation into this type.
use crate::types::*;
use serde::{Deserialize, Serialize};

/// Macro bodies and alias history have no representation here.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "id",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum ActiveAction {
    Action(ActionId),
    Command(CommandAlias),
    Macro(UserText),
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
#[serde(default, deny_unknown_fields)]
pub struct UiGuideConfig {
    pub enabled: bool,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ActiveKey {
    pub keys: Vec<String>,
    pub action: ActiveAction,
    /// Curated description only, never a widget's value or dynamic error text.
    pub description: String,
}
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiSnapshot {
    pub client_kind: ClientKind,
    pub logged_in: bool,
    pub page: PageKind,
    pub current_table: Option<UserText>,
    pub mode: ModeKind,
    pub focus: FocusKind,
    pub overlay: OverlayKind,
    pub active_keys: Vec<ActiveKey>,
    pub language: Language,
}
impl UiSnapshot {
    /// Enforces the table-page invariant without accepting any underlying state.
    pub fn set_current_table(&mut self, name: Option<&str>) {
        self.current_table = match self.page {
            PageKind::TableForm => name.map(UserText::new),
            PageKind::Welcome
            | PageKind::Connections
            | PageKind::Intro
            | PageKind::Auth
            | PageKind::Login
            | PageKind::Register
            | PageKind::ChangePassword
            | PageKind::SshAuth
            | PageKind::Security
            | PageKind::Admin
            | PageKind::NonAdmin
            | PageKind::Print
            | PageKind::PrintPreview
            | PageKind::AddValidation
            | PageKind::AddValidationSet
            | PageKind::AddValidationRule
            | PageKind::AddValidationRulePicker
            | PageKind::AddLogic
            | PageKind::AddTable
            | PageKind::Import
            | PageKind::Export
            | PageKind::Accounting
            | PageKind::Preview
            | PageKind::Scratch
            | PageKind::Home
            | PageKind::Tables
            | PageKind::DataEntrySettings
            | PageKind::KeybindingDiagnostics
            | PageKind::Settings
            | PageKind::Documents
            | PageKind::History
            | PageKind::Permissions
            | PageKind::PostingTemplates
            | PageKind::TableSettings
            | PageKind::ProfileSettings
            | PageKind::CreateTable
            | PageKind::Logic
            | PageKind::Validation
            | PageKind::ExchangeRates
            | PageKind::Sales
            | PageKind::Eshop
            | PageKind::BankReconciliation
            | PageKind::Pricing
            | PageKind::Einvoicing
            | PageKind::LegalArchive
            | PageKind::Inventory
            | PageKind::Errors
            | PageKind::Analytics
            | PageKind::Server => None,
        };
    }
    pub fn location(&self) -> crate::protocol::Location {
        crate::protocol::Location {
            page: self.page,
            mode: self.mode,
            focus: self.focus,
            overlay: self.overlay,
            current_table: if self.page == PageKind::TableForm {
                self.current_table.clone()
            } else {
                None
            },
        }
    }
}

/// Mode ids are strings in the keymap, parsed here at the edge. Modes that only sit
/// above a real one, such as company completion, name nothing.
pub fn mode_kind(mode: &str) -> Option<ModeKind> {
    Some(match mode {
        "nor" => ModeKind::Normal,
        "ins" => ModeKind::Insert,
        "sel" => ModeKind::Select,
        "command" => ModeKind::Command,
        "form_search" => ModeKind::Search,
        "picker" | "carry" => ModeKind::Picker,
        "palette" => ModeKind::Palette,
        "intro" => ModeKind::Intro,
        "common" => ModeKind::Common,
        "global" => ModeKind::Global,
        "general" => ModeKind::General,
        _ => return None,
    })
}

/// One configured key for one action, in one mode.
pub struct ModeBinding<'a> {
    pub mode: &'a str,
    /// Steps separated by spaces, such as `g s`.
    pub key: &'a str,
    pub action: ActionId,
    pub description: &'a str,
}

/// The keys that do something now, per action. `modes` is the active stack, best
/// first: a key bound in an earlier mode hides the same key in a later one, and a
/// key that fires hides longer sequences starting with it.
pub fn effective_keys(modes: &[impl AsRef<str>], bindings: &[ModeBinding]) -> Vec<ActiveKey> {
    let rank = |binding: &ModeBinding| modes.iter().position(|mode| mode.as_ref() == binding.mode);
    let active: Vec<(usize, &ModeBinding)> = bindings
        .iter()
        .filter_map(|binding| Some((rank(binding)?, binding)))
        .collect();
    let mut output: Vec<ActiveKey> = Vec::new();
    for (position, binding) in &active {
        let hidden = active.iter().any(|(other_position, other)| {
            (other.key == binding.key && other_position < position)
                || binding
                    .key
                    .strip_prefix(other.key)
                    .is_some_and(|rest| rest.starts_with(' '))
        });
        if hidden {
            continue;
        }
        let action = ActiveAction::Action(binding.action);
        let existing = output
            .iter_mut()
            .find(|row| matches!(row.action, ActiveAction::Action(id) if id == binding.action));
        match existing {
            Some(row) => {
                if !row.keys.iter().any(|key| key == binding.key) {
                    row.keys.push(binding.key.to_string());
                }
            }
            None => output.push(ActiveKey {
                keys: vec![binding.key.to_string()],
                action,
                description: binding.description.to_string(),
            }),
        }
    }
    output
}

/// Pure local projection: nothing outside the allowlisted snapshot is reachable.
pub fn answer_local(
    snapshot: &UiSnapshot,
    request: &crate::protocol::GuideRequest,
) -> Option<crate::protocol::GuideResponse> {
    use crate::protocol::*;
    match request {
        GuideRequest::WhereAmI(_) => Some(GuideResponse::WhereAmI(snapshot.location())),
        GuideRequest::ActiveKeys(_) => Some(GuideResponse::ActiveKeys(Keys {
            active_keys: snapshot.active_keys.clone(),
        })),
        GuideRequest::ExplainKey(request) => Some(GuideResponse::ExplainKey(KeyExplanation {
            binding: snapshot
                .active_keys
                .iter()
                .find(|binding| binding.keys.iter().any(|key| key == &request.key))
                .cloned(),
        })),
        GuideRequest::ListTables(_)
        | GuideRequest::FindDestination(_)
        | GuideRequest::RouteTo(_)
        | GuideRequest::HowTo(_)
        | GuideRequest::WhyBlocked(_)
        | GuideRequest::ExplainField(_)
        | GuideRequest::ExplainError(_)
        | GuideRequest::SearchHelp(_)
        | GuideRequest::MyPermissions(_)
        | GuideRequest::AccountingState(_)
        | GuideRequest::ModuleStatus(_)
        | GuideRequest::InspectSchema(_)
        | GuideRequest::ExplainAuthority(_)
        | GuideRequest::InspectValidation(_)
        | GuideRequest::DiagnosticSummary(_) => None,
    }
}

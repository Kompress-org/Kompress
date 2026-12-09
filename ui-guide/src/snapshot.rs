//! Explicit allowlist. Never serialize a page, buffer, form, or Debug representation
//! into this type.
use crate::types::*;
use serde::{Deserialize, Serialize};

/// Page identifier for an open table record form.
pub const TABLE_FORM_PAGE: &str = "table_form";

/// Macro bodies and alias history have no representation here.
#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(
    tag = "kind",
    content = "id",
    rename_all = "snake_case",
    deny_unknown_fields
)]
pub enum ActiveAction {
    Action(String),
    Command(String),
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

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NavEntry {
    pub page: String,
    /// Localized label from the running client (never row data).
    pub label: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub section: Option<String>,
    pub availability: ItemAvailability,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ScreenSection {
    pub id: String,
    /// Localized tab or section label from the running client (never row data).
    pub label: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub availability: Option<ItemAvailability>,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct UiSnapshot {
    pub client_kind: ClientKind,
    pub logged_in: bool,
    pub page: String,
    pub current_table: Option<UserText>,
    pub mode: ModeKind,
    pub focus: FocusKind,
    pub overlay: OverlayKind,
    pub active_keys: Vec<ActiveKey>,
    #[serde(default)]
    pub navigation: Vec<NavEntry>,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub screen_title: Option<String>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screen_sections: Vec<ScreenSection>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub screen_actions: Vec<String>,
    pub language: Language,
}

impl UiSnapshot {
    /// Enforces the table-page invariant without accepting any underlying state.
    pub fn set_current_table(&mut self, name: Option<&str>) {
        self.current_table = if self.page == TABLE_FORM_PAGE {
            name.map(UserText::new)
        } else {
            None
        };
    }

    pub fn location(&self) -> crate::protocol::Location {
        crate::protocol::Location {
            page: self.page.clone(),
            mode: self.mode,
            focus: self.focus,
            overlay: self.overlay,
            current_table: if self.page == TABLE_FORM_PAGE {
                self.current_table.clone()
            } else {
                None
            },
            title: self.screen_title.clone(),
            sections: self.screen_sections.clone(),
            actions: self.screen_actions.clone(),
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
    pub action: &'a str,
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
        let existing = output
            .iter_mut()
            .find(|row| matches!(&row.action, ActiveAction::Action(id) if id == binding.action));
        match existing {
            Some(row) => {
                if !row.keys.iter().any(|key| key == binding.key) {
                    row.keys.push(binding.key.to_string());
                }
            }
            None => output.push(ActiveKey {
                keys: vec![binding.key.to_string()],
                action: ActiveAction::Action(binding.action.to_string()),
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
        GuideRequest::Navigation(_) => Some(GuideResponse::Navigation(Navigation {
            items: snapshot.navigation.clone(),
        })),
        GuideRequest::ListTables(_)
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

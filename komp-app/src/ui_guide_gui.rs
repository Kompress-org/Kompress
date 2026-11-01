//! What the UI guide may know about the GUI, built from the user's keymap and the route.
//! The route is reduced to a closed page enum here, so a path never reaches the guide.
use crate::gui_keymap::{self, Keymap, Step};
use std::str::FromStr;
use ui_guide::protocol::ActionKeys;
use ui_guide::snapshot::{ActiveAction, ActiveKey, UiGuideConfig, UiSnapshot};
use ui_guide::types::{
    ActionId, ClientKind, FocusKind, GuiRoute, Language, ModeKind, OverlayKind, PageKind,
};

struct KeyRow {
    action: ActionId,
    mode: String,
    keys: Vec<String>,
}

pub struct GuiGuideInputs {
    pub config: UiGuideConfig,
    keys: Vec<KeyRow>,
    language: Language,
}

#[derive(serde::Deserialize, Default)]
struct GuideSettings {
    #[serde(default)]
    ui_guide: UiGuideConfig,
    #[serde(default)]
    i18n: GuideLanguage,
}

#[derive(serde::Deserialize, Default)]
struct GuideLanguage {
    #[serde(default)]
    language: String,
}

impl GuiGuideInputs {
    /// `None` when the guide is off. A config it cannot read also leaves it off:
    /// guidance is optional, so it must not stop the app from starting.
    pub fn read(client_defaults: &str, user: &str) -> Option<Self> {
        let settings: GuideSettings = toml::from_str(user).ok()?;
        if !settings.ui_guide.enabled {
            return None;
        }
        let keymap = gui_keymap::resolve(client_defaults, user).ok()?;
        Some(Self {
            config: settings.ui_guide,
            keys: key_rows(&keymap),
            // The guide has no Hungarian labels, so that language reads as English.
            language: Language::from_str(&settings.i18n.language).unwrap_or(Language::English),
        })
    }

    pub fn action_keys(&self) -> Vec<ActionKeys> {
        action_keys(&self.keys)
    }

    pub fn snapshot(&self, path: &str, logged_in: bool, table: Option<&str>) -> UiSnapshot {
        let page = page_kind(path, logged_in);
        let mut snapshot = UiSnapshot {
            client_kind: ClientKind::Gui,
            logged_in,
            page,
            current_table: None,
            mode: ModeKind::General,
            focus: FocusKind::None,
            overlay: OverlayKind::None,
            active_keys: active_keys(&self.keys, page),
            language: self.language,
            last_error_key: None,
        };
        snapshot.set_current_table(table);
        snapshot
    }
}

fn route_page(route: GuiRoute) -> PageKind {
    match route {
        GuiRoute::Home => PageKind::Home,
        GuiRoute::Tables => PageKind::Tables,
        GuiRoute::DataEntrySettings => PageKind::DataEntrySettings,
        GuiRoute::Record => PageKind::TableForm,
        GuiRoute::KeybindingDiagnostics => PageKind::KeybindingDiagnostics,
        GuiRoute::Settings => PageKind::Settings,
        GuiRoute::Import => PageKind::Import,
        GuiRoute::Export => PageKind::Export,
        GuiRoute::Documents => PageKind::Documents,
        GuiRoute::History => PageKind::History,
        GuiRoute::Print => PageKind::Print,
        GuiRoute::Permissions => PageKind::Permissions,
        GuiRoute::Admin => PageKind::Admin,
        GuiRoute::PostingTemplates => PageKind::PostingTemplates,
        GuiRoute::TableSettings => PageKind::TableSettings,
        GuiRoute::ProfileSettings => PageKind::ProfileSettings,
        GuiRoute::CreateTable => PageKind::CreateTable,
        GuiRoute::Logic => PageKind::Logic,
        GuiRoute::Validation => PageKind::Validation,
        GuiRoute::ExchangeRates => PageKind::ExchangeRates,
        GuiRoute::Sales => PageKind::Sales,
        GuiRoute::Eshop => PageKind::Eshop,
        GuiRoute::BankReconciliation => PageKind::BankReconciliation,
        GuiRoute::Pricing => PageKind::Pricing,
        GuiRoute::Einvoicing => PageKind::Einvoicing,
        GuiRoute::LegalArchive => PageKind::LegalArchive,
        GuiRoute::Inventory => PageKind::Inventory,
        GuiRoute::Errors => PageKind::Errors,
        GuiRoute::Analytics => PageKind::Analytics,
        GuiRoute::Accounting => PageKind::Accounting,
        GuiRoute::Server => PageKind::Server,
        GuiRoute::Security => PageKind::Security,
    }
}

/// Longest match wins, so `/table-settings/data-entry` is not `/table-settings`.
fn known_route(path: &str) -> Option<GuiRoute> {
    GuiRoute::ALL
        .iter()
        .copied()
        .filter(|route| {
            path.strip_prefix(route.path())
                .is_some_and(|rest| rest.is_empty() || rest.starts_with('/'))
        })
        .max_by_key(|route| route.path().len())
}

fn page_kind(path: &str, logged_in: bool) -> PageKind {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    if let Some(route) = known_route(path) {
        return route_page(route);
    }
    match path {
        "/connections" => PageKind::Connections,
        "/register" => PageKind::Register,
        _ if logged_in => PageKind::Home,
        _ => PageKind::Login,
    }
}

fn key_text(step: &Step) -> String {
    let mut parts = Vec::new();
    for (held, name) in [
        (step.ctrl, "ctrl"),
        (step.alt, "alt"),
        (step.shift, "shift"),
        (step.meta, "meta"),
    ] {
        if held {
            parts.push(name);
        }
    }
    parts.push(&step.key);
    parts.join("+")
}

/// Only actions in the guide's vocabulary pass.
fn key_rows(keymap: &Keymap) -> Vec<KeyRow> {
    let mut rows = Vec::new();
    for (mode, bindings) in &keymap.modes {
        for binding in bindings {
            let Ok(action) = ActionId::from_str(&binding.action) else {
                continue;
            };
            rows.push(KeyRow {
                action,
                mode: mode.clone(),
                keys: binding
                    .sequences
                    .iter()
                    .map(|sequence| sequence.iter().map(key_text).collect::<Vec<_>>().join(" "))
                    .collect(),
            });
        }
    }
    rows
}

/// The modes in effect outside a record's fields, best first.
const RESTING_MODES: [&str; 5] = ["global", "general", "common", "tauri", "nor"];

/// One action's keys from the first resting mode that binds it, so a key that only works
/// in another mode is never offered.
fn action_keys(rows: &[KeyRow]) -> Vec<ActionKeys> {
    let mut output: Vec<ActionKeys> = Vec::new();
    for row in rows {
        if !output.iter().any(|entry| entry.action == row.action) {
            let of_mode = |mode: &str| -> Vec<String> {
                rows.iter()
                    .filter(|other| other.action == row.action && other.mode == mode)
                    .flat_map(|other| other.keys.iter().cloned())
                    .collect()
            };
            let mut keys = RESTING_MODES
                .iter()
                .map(|mode| of_mode(mode))
                .find(|keys| !keys.is_empty())
                .unwrap_or_else(|| {
                    rows.iter()
                        .filter(|other| other.action == row.action)
                        .flat_map(|other| other.keys.iter().cloned())
                        .collect()
                });
            keys.sort();
            keys.dedup();
            output.push(ActionKeys {
                action: row.action,
                keys,
            });
        }
    }
    output
}

/// The modes that always apply, plus the record page's own.
fn active_keys(rows: &[KeyRow], page: PageKind) -> Vec<ActiveKey> {
    rows.iter()
        .filter(|row| {
            matches!(row.mode.as_str(), "general" | "global" | "common" | "tauri")
                || (page == PageKind::TableForm && row.mode == "nor")
        })
        .map(|row| ActiveKey {
            keys: row.keys.clone(),
            action: ActiveAction::Action(row.action),
            description: row.action.as_str().replace('_', " "),
        })
        .collect()
}

#[cfg(test)]
mod ui_guide_tests {
    use super::*;

    const DEFAULTS: &str = include_str!("../../client-gui2/default_config.toml");

    #[test]
    fn ui_guide_paths_reduce_to_a_page() {
        assert_eq!(page_kind("/record", true), PageKind::TableForm);
        assert_eq!(page_kind("/record?id=7", true), PageKind::TableForm);
        assert_eq!(page_kind("/table-settings", true), PageKind::TableSettings);
        assert_eq!(
            page_kind("/table-settings/data-entry", true),
            PageKind::DataEntrySettings
        );
        assert_eq!(page_kind("/recording", true), PageKind::Home);
        assert_eq!(page_kind("/nothing", false), PageKind::Login);
    }

    /// A route the app has and the guide does not would be reported as the wrong page.
    #[test]
    fn ui_guide_every_app_route_is_known() {
        let app = include_str!("../../client-gui2/src/App.tsx");
        let mut missing = Vec::new();
        for part in app.split("<Route path=\"/").skip(1) {
            let path = format!("/{}", part.split('"').next().unwrap());
            if known_route(&path).is_none()
                && !["/connections", "/login", "/register"].contains(&path.as_str())
            {
                missing.push(path);
            }
        }
        assert!(missing.is_empty(), "routes unknown to the guide: {missing:?}");
    }

    #[test]
    fn ui_guide_is_off_unless_turned_on() {
        assert!(GuiGuideInputs::read(DEFAULTS, "").is_none());
        assert!(GuiGuideInputs::read(DEFAULTS, "[ui_guide]\nenabled = false\n").is_none());
        assert!(GuiGuideInputs::read(DEFAULTS, "[ui_guide]\nenabled = true\n").is_some());
    }

    #[test]
    fn ui_guide_keys_follow_the_users_config() {
        let keys = |user: &str| {
            GuiGuideInputs::read(DEFAULTS, &format!("[ui_guide]\nenabled = true\n{user}"))
                .unwrap()
                .action_keys()
                .into_iter()
                .find(|entry| entry.action == ActionId::Save)
                .map(|entry| entry.keys)
                .unwrap_or_default()
        };
        assert!(!keys("").contains(&"ctrl+alt+x".to_string()));
        let changed = keys("[keybindings.common]\nsave = ['ctrl+alt+x']\n");
        assert!(changed.contains(&"ctrl+alt+x".to_string()), "{changed:?}");
    }

    /// The table name is the only thing from the page that may reach the guide.
    #[test]
    fn ui_guide_snapshot_never_holds_the_path() {
        let inputs = GuiGuideInputs::read(DEFAULTS, "[ui_guide]\nenabled = true\n").unwrap();
        let snapshot = inputs.snapshot("/record?secret=HOSTILE", true, Some("orders"));
        assert_eq!(snapshot.page, PageKind::TableForm);
        assert_eq!(snapshot.current_table.as_ref().unwrap().as_str(), "orders");
        assert!(!serde_json::to_string(&snapshot).unwrap().contains("HOSTILE"));
        let elsewhere = inputs.snapshot("/home", true, Some("orders"));
        assert!(elsewhere.current_table.is_none());
    }

    /// Every action the catalog tells a GUI user to press must exist in the GUI keymap.
    #[test]
    fn ui_guide_gui_catalog_actions_have_keys() {
        use ui_guide::catalog::StepKind;
        let inputs = GuiGuideInputs::read(DEFAULTS, "[ui_guide]\nenabled = true\n").unwrap();
        let known = inputs.action_keys();
        let catalog = ui_guide::catalog::data::seed();
        let edges = catalog
            .edges
            .iter()
            .filter(|edge| edge.client == ClientKind::Gui)
            .map(|edge| &edge.step);
        let steps = catalog
            .workflows
            .iter()
            .flat_map(|workflow| &workflow.variants)
            .filter(|variant| variant.client == ClientKind::Gui)
            .flat_map(|variant| &variant.steps);
        let mut missing: Vec<&str> = edges
            .chain(steps)
            .filter_map(|step| match step {
                StepKind::Action(action)
                    if !known.iter().any(|entry| entry.action == *action) =>
                {
                    Some(action.as_str())
                }
                _ => None,
            })
            .collect();
        missing.sort();
        missing.dedup();
        assert!(missing.is_empty(), "no GUI key for: {missing:?}");
    }
}

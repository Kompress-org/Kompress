//! What the UI guide may know about the GUI, built from the user's keymap and the route.
//! The route is reduced to a closed page enum here, so a path never reaches the guide.
use crate::gui_keymap::{self, Keymap, Step};
use std::str::FromStr;
use ui_guide::protocol::ActionKeys;
use ui_guide::snapshot::{
    ActiveKey, ModeBinding, UiGuideConfig, UiSnapshot, effective_keys, mode_kind,
};
use ui_guide::types::{
    ActionId, ClientKind, FocusKind, GuiRoute, Language, ModeKind, OverlayKind, PageKind,
};

/// What the keyboard is doing now, as the frontend's dispatcher sees it. Mode names only
/// pick from closed lists here, so nothing the page holds can pass through them.
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct GuiSurface {
    /// The active stack, best first. Empty means the dispatcher's resting modes.
    pub modes: Vec<String>,
    /// Focus is in a text control: the dispatcher lets plain keys through to it.
    pub typing: bool,
    /// A dialog holds focus, or asks for an answer: the dispatcher ignores shortcuts.
    pub dialog: bool,
    /// A menu or list holds focus: the dispatcher ignores shortcuts here too.
    pub list: bool,
    /// Action names with a live registered handler on the current screen.
    /// When present, `active_keys` only reports actions in this set.
    #[serde(default)]
    pub actions: Option<Vec<String>>,
}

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

    /// For the in-app helper, which needs snapshots whether or not the socket is on.
    /// A user config it cannot read falls back to the defaults and English.
    pub fn read_for_in_process(client_defaults: &str, user: &str) -> Self {
        let settings: GuideSettings = toml::from_str(user).unwrap_or_default();
        let keymap = gui_keymap::resolve(client_defaults, user)
            .or_else(|_| gui_keymap::resolve(client_defaults, ""))
            .ok();
        Self {
            config: settings.ui_guide,
            keys: keymap.as_ref().map(key_rows).unwrap_or_default(),
            language: Language::from_str(&settings.i18n.language).unwrap_or(Language::English),
        }
    }

    pub fn action_keys(&self) -> Vec<ActionKeys> {
        action_keys(&self.keys)
    }

    pub fn snapshot(
        &self,
        path: &str,
        logged_in: bool,
        table: Option<&str>,
        surface: &GuiSurface,
    ) -> UiSnapshot {
        let page = page_kind(path, logged_in);
        let overlay = overlay_kind(surface);
        let mode = if surface.list {
            ModeKind::Picker
        } else {
            surface
                .modes
                .iter()
                .find_map(|mode| mode_kind(mode))
                .unwrap_or(ModeKind::General)
        };
        let mut snapshot = UiSnapshot {
            client_kind: ClientKind::Gui,
            logged_in,
            page,
            current_table: None,
            mode,
            focus: focus_kind(surface, overlay, mode),
            overlay,
            active_keys: active_keys(&self.keys, surface),
            language: self.language,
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

fn overlay_kind(surface: &GuiSurface) -> OverlayKind {
    if surface.dialog {
        return OverlayKind::Dialog;
    }
    if surface.list {
        return OverlayKind::Picker;
    }
    match surface.modes.first().map(String::as_str) {
        Some("confirm") => OverlayKind::Dialog,
        Some("picker" | "carry" | "form_search") => OverlayKind::Picker,
        Some("palette") => OverlayKind::Palette,
        Some("company_completion") => OverlayKind::Completion,
        _ => OverlayKind::None,
    }
}

fn focus_kind(surface: &GuiSurface, overlay: OverlayKind, mode: ModeKind) -> FocusKind {
    match overlay {
        OverlayKind::Dialog => FocusKind::Dialog,
        OverlayKind::Picker | OverlayKind::Palette | OverlayKind::Completion => FocusKind::Menu,
        _ if mode == ModeKind::Command => FocusKind::CommandLine,
        _ if surface.typing => FocusKind::Input,
        _ => FocusKind::None,
    }
}

/// The dispatcher's modes when no surface has pushed its own.
const RESTING_STACK: [&str; 2] = ["general", "global"];

/// While typing only these reach the dispatcher: the rest go to the text control.
fn works_while_typing(key: &str) -> bool {
    let first = key.split(' ').next().unwrap_or_default();
    let plain = first.rsplit('+').next().unwrap_or_default();
    ["ctrl+", "alt+", "meta+"].iter().any(|held| first.contains(held))
        || plain == "esc"
        || plain
            .strip_prefix('f')
            .and_then(|number| number.parse::<u8>().ok())
            .is_some_and(|number| (1..=12).contains(&number))
}

/// What the dispatcher would run now, so a key that is hidden, ignored, or has no
/// live handler on this screen is not offered.
fn active_keys(rows: &[KeyRow], surface: &GuiSurface) -> Vec<ActiveKey> {
    if surface.dialog || surface.list {
        return Vec::new();
    }
    let descriptions: Vec<String> = rows
        .iter()
        .map(|row| row.action.as_str().replace('_', " "))
        .collect();
    let bindings: Vec<ModeBinding> = rows
        .iter()
        .zip(&descriptions)
        .filter(|(row, _)| {
            surface
                .actions
                .as_ref()
                .is_none_or(|actions| actions.iter().any(|name| name == row.action.as_str()))
        })
        .flat_map(|(row, description)| {
            row.keys.iter().map(move |key| ModeBinding {
                mode: &row.mode,
                key,
                action: row.action,
                description,
            })
        })
        .filter(|binding| !surface.typing || works_while_typing(binding.key))
        .collect();
    if surface.modes.is_empty() {
        effective_keys(&RESTING_STACK, &bindings)
    } else {
        effective_keys(&surface.modes, &bindings)
    }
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

    /// The in-app helper sees the screen even with the socket off or a broken config.
    #[test]
    fn ui_guide_in_process_inputs_ignore_the_switch() {
        for user in ["", "[ui_guide]\nenabled = false\n", "not = [toml"] {
            let inputs = GuiGuideInputs::read_for_in_process(DEFAULTS, user);
            assert!(!inputs.action_keys().is_empty(), "{user:?}");
            let snapshot = inputs.snapshot("/home", true, None, &GuiSurface::default());
            assert_eq!(snapshot.language, Language::English);
        }
        let slovak = GuiGuideInputs::read_for_in_process(DEFAULTS, "[i18n]\nlanguage = \"sk\"\n");
        let snapshot = slovak.snapshot("/home", true, None, &GuiSurface::default());
        assert_eq!(snapshot.language, Language::Slovak);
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
        let surface = GuiSurface::default();
        let snapshot = inputs.snapshot("/record?secret=HOSTILE", true, Some("orders"), &surface);
        assert_eq!(snapshot.page, PageKind::TableForm);
        assert_eq!(snapshot.current_table.as_ref().unwrap().as_str(), "orders");
        assert!(!serde_json::to_string(&snapshot).unwrap().contains("HOSTILE"));
        let elsewhere = inputs.snapshot("/home", true, Some("orders"), &surface);
        assert!(elsewhere.current_table.is_none());
    }

    /// The snapshot says what the frontend's dispatcher is doing, not a fixed resting state.
    #[test]
    fn ui_guide_snapshot_follows_the_keyboard_surface() {
        let inputs = GuiGuideInputs::read(DEFAULTS, "[ui_guide]\nenabled = true\n").unwrap();
        let of = |surface: GuiSurface| inputs.snapshot("/record", true, None, &surface);
        let surface = |modes: &[&str]| GuiSurface {
            modes: modes.iter().map(|mode| mode.to_string()).collect(),
            ..GuiSurface::default()
        };

        let resting = of(GuiSurface::default());
        assert_eq!(resting.mode, ModeKind::General);
        assert_eq!(resting.overlay, OverlayKind::None);
        assert!(!resting.active_keys.is_empty());

        let editing = of(surface(&["ins", "tauri", "general", "common", "global"]));
        assert_eq!(editing.mode, ModeKind::Insert);

        let palette = of(GuiSurface { typing: true, ..surface(&["palette", "command"]) });
        assert_eq!(palette.mode, ModeKind::Palette);
        assert_eq!(palette.overlay, OverlayKind::Palette);
        assert_eq!(palette.focus, FocusKind::Menu);

        let dialog = of(GuiSurface { dialog: true, ..GuiSurface::default() });
        assert_eq!(dialog.overlay, OverlayKind::Dialog);
        assert!(dialog.active_keys.is_empty());

        let list = of(GuiSurface { list: true, ..GuiSurface::default() });
        assert_eq!(list.overlay, OverlayKind::Picker);
        assert!(list.active_keys.is_empty());

        let filtered = of(GuiSurface {
            actions: Some(vec!["picker_toggle".into()]),
            ..GuiSurface::default()
        });
        assert_eq!(filtered.active_keys.len(), 1);
        assert!(matches!(
            filtered.active_keys[0].action,
            ui_guide::snapshot::ActiveAction::Action(ActionId::PickerToggle)
        ));
    }

    #[test]
    fn ui_guide_plain_keys_do_not_work_while_typing() {
        assert!(works_while_typing("ctrl+s"));
        assert!(works_while_typing("alt+x y"));
        assert!(works_while_typing("esc"));
        assert!(works_while_typing("f2"));
        assert!(!works_while_typing("j"));
        assert!(!works_while_typing("shift+j"));
        assert!(!works_while_typing("g s"));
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

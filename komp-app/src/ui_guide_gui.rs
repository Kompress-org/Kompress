//! What the UI guide may know about the GUI, built from the user's keymap and the route.
//! Paths are reduced to bounded page slugs here so query parameters and record IDs never
//! reach the guide.
use crate::gui_keymap::{self, Keymap, Step};
use std::str::FromStr;
use ui_guide::snapshot::{
    ActiveKey, ModeBinding, NavEntry, ScreenSection, TABLE_FORM_PAGE, UiGuideConfig, UiSnapshot,
    effective_keys, mode_kind,
};
use ui_guide::types::{
    ClientKind, FocusKind, ItemAvailability, Language, ModeKind, OverlayKind, is_slug,
};

const MAX_NAV_ITEMS: usize = 64;
const MAX_SCREEN_ITEMS: usize = 32;

/// One navigation entry as the frontend sidebar computes it.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct GuiNavItem {
    pub path: String,
    pub label: String,
    #[serde(default)]
    pub section: Option<String>,
    pub availability: ItemAvailability,
}

/// One tab or section on the current screen.
#[derive(Clone, Debug, serde::Deserialize)]
pub struct GuiScreenSection {
    pub id: String,
    pub label: String,
    #[serde(default)]
    pub active: bool,
    #[serde(default)]
    pub availability: Option<ItemAvailability>,
}

/// Curated, localized UI structure of the currently mounted page (never row data).
#[derive(Clone, Debug, Default, serde::Deserialize)]
pub struct GuiScreen {
    #[serde(default)]
    pub title: Option<String>,
    #[serde(default)]
    pub sections: Vec<GuiScreenSection>,
    #[serde(default)]
    pub actions: Vec<String>,
}

/// What the keyboard is doing now, as the frontend's dispatcher sees it.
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
    action: String,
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

    pub fn snapshot(
        &self,
        path: &str,
        logged_in: bool,
        table: Option<&str>,
        surface: &GuiSurface,
        navigation: &[GuiNavItem],
        screen: &GuiScreen,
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
            navigation: nav_entries(navigation, logged_in),
            screen_title: screen
                .title
                .as_deref()
                .map(sanitize_label)
                .filter(|value| !value.is_empty()),
            screen_sections: screen_sections(&screen.sections),
            screen_actions: screen_actions(&screen.actions),
            language: self.language,
        };
        snapshot.set_current_table(table);
        snapshot
    }
}

fn sanitize_label(text: &str) -> String {
    text.chars()
        .filter(|c| !c.is_control())
        .take(128)
        .collect::<String>()
        .trim()
        .to_string()
}

fn screen_sections(items: &[GuiScreenSection]) -> Vec<ScreenSection> {
    items
        .iter()
        .take(MAX_SCREEN_ITEMS)
        .filter_map(|item| {
            let id = sanitize_label(&item.id);
            let label = sanitize_label(&item.label);
            if id.is_empty() || label.is_empty() {
                return None;
            }
            Some(ScreenSection {
                id,
                label,
                active: item.active,
                availability: item.availability,
            })
        })
        .collect()
}

fn screen_actions(items: &[String]) -> Vec<String> {
    let mut actions = Vec::new();
    for item in items.iter().take(MAX_SCREEN_ITEMS) {
        let label = sanitize_label(item);
        if !label.is_empty() && !actions.iter().any(|existing| existing == &label) {
            actions.push(label);
        }
    }
    actions
}

fn nav_entries(items: &[GuiNavItem], logged_in: bool) -> Vec<NavEntry> {
    items
        .iter()
        .take(MAX_NAV_ITEMS)
        .filter_map(|item| {
            let label = sanitize_label(&item.label);
            if label.is_empty() {
                return None;
            }
            let section = item
                .section
                .as_deref()
                .map(sanitize_label)
                .filter(|value| !value.is_empty());
            Some(NavEntry {
                page: page_kind(&item.path, logged_in),
                label,
                section,
                availability: item.availability,
            })
        })
        .collect()
}

fn page_kind(path: &str, logged_in: bool) -> String {
    let path = path.split(['?', '#']).next().unwrap_or_default();
    if !logged_in {
        return match path {
            "/connections" => "connections".into(),
            "/register" => "register".into(),
            _ => "login".into(),
        };
    }
    if path == "/record" || path.starts_with("/record/") {
        return TABLE_FORM_PAGE.into();
    }
    if path == "/table-settings/data-entry" || path.starts_with("/table-settings/data-entry/") {
        return "data_entry_settings".into();
    }
    if path == "/diagnostics/keybindings" || path.starts_with("/diagnostics/keybindings/") {
        return "keybinding_diagnostics".into();
    }
    let first = path
        .trim_start_matches('/')
        .split('/')
        .next()
        .unwrap_or_default()
        .replace('-', "_");
    if is_slug(&first) {
        first
    } else {
        "home".into()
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

/// Only valid snake_case action identifiers pass into the guide snapshot.
fn key_rows(keymap: &Keymap) -> Vec<KeyRow> {
    let mut rows = Vec::new();
    for (mode, bindings) in &keymap.modes {
        for binding in bindings {
            if !is_slug(&binding.action) {
                continue;
            }
            rows.push(KeyRow {
                action: binding.action.clone(),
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
    ["ctrl+", "alt+", "meta+"]
        .iter()
        .any(|held| first.contains(held))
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
        .map(|row| row.action.replace('_', " "))
        .collect();
    let bindings: Vec<ModeBinding> = rows
        .iter()
        .zip(&descriptions)
        .filter(|(row, _)| {
            surface
                .actions
                .as_ref()
                .is_none_or(|actions| actions.iter().any(|name| name == &row.action))
        })
        .flat_map(|(row, description)| {
            row.keys.iter().map(move |key| ModeBinding {
                mode: &row.mode,
                key,
                action: &row.action,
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
    use ui_guide::snapshot::ActiveAction;

    const DEFAULTS: &str = include_str!("../../client-gui2/default_config.toml");

    #[test]
    fn ui_guide_paths_reduce_to_a_page() {
        assert_eq!(page_kind("/record", true), TABLE_FORM_PAGE);
        assert_eq!(page_kind("/record?id=7", true), TABLE_FORM_PAGE);
        assert_eq!(page_kind("/table-settings", true), "table_settings");
        assert_eq!(
            page_kind("/table-settings/data-entry", true),
            "data_entry_settings"
        );
        assert_eq!(
            page_kind("/diagnostics/keybindings", true),
            "keybinding_diagnostics"
        );
        assert_eq!(page_kind("/BAD-PATH", true), "home");
        assert_eq!(page_kind("/nothing", false), "login");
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
            let snapshot = inputs.snapshot(
                "/home",
                true,
                None,
                &GuiSurface::default(),
                &[],
                &GuiScreen::default(),
            );
            assert!(!snapshot.active_keys.is_empty(), "{user:?}");
            assert_eq!(snapshot.language, Language::English);
        }
        let slovak = GuiGuideInputs::read_for_in_process(DEFAULTS, "[i18n]\nlanguage = \"sk\"\n");
        let snapshot = slovak.snapshot(
            "/home",
            true,
            None,
            &GuiSurface::default(),
            &[],
            &GuiScreen::default(),
        );
        assert_eq!(snapshot.language, Language::Slovak);
    }

    #[test]
    fn ui_guide_keys_follow_the_users_config() {
        let keys = |user: &str| {
            let inputs =
                GuiGuideInputs::read(DEFAULTS, &format!("[ui_guide]\nenabled = true\n{user}"))
                    .unwrap();
            let surface = GuiSurface {
                modes: vec!["common".into()],
                ..GuiSurface::default()
            };
            inputs
                .snapshot("/record", true, None, &surface, &[], &GuiScreen::default())
                .active_keys
                .into_iter()
                .find(|entry| matches!(&entry.action, ActiveAction::Action(id) if id == "save"))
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
        let snapshot = inputs.snapshot(
            "/record?secret=HOSTILE",
            true,
            Some("orders"),
            &surface,
            &[],
            &GuiScreen::default(),
        );
        assert_eq!(snapshot.page, TABLE_FORM_PAGE);
        assert_eq!(snapshot.current_table.as_ref().unwrap().as_str(), "orders");
        assert!(!serde_json::to_string(&snapshot).unwrap().contains("HOSTILE"));
        let elsewhere = inputs.snapshot(
            "/home",
            true,
            Some("orders"),
            &surface,
            &[],
            &GuiScreen::default(),
        );
        assert!(elsewhere.current_table.is_none());
    }

    /// The snapshot says what the frontend's dispatcher is doing, not a fixed resting state.
    #[test]
    fn ui_guide_snapshot_follows_the_keyboard_surface() {
        let inputs = GuiGuideInputs::read(DEFAULTS, "[ui_guide]\nenabled = true\n").unwrap();
        let of = |surface: GuiSurface| {
            inputs.snapshot("/record", true, None, &surface, &[], &GuiScreen::default())
        };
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

        let palette = of(GuiSurface {
            typing: true,
            ..surface(&["palette", "command"])
        });
        assert_eq!(palette.mode, ModeKind::Palette);
        assert_eq!(palette.overlay, OverlayKind::Palette);
        assert_eq!(palette.focus, FocusKind::Menu);

        let dialog = of(GuiSurface {
            dialog: true,
            ..GuiSurface::default()
        });
        assert_eq!(dialog.overlay, OverlayKind::Dialog);
        assert!(dialog.active_keys.is_empty());

        let list = of(GuiSurface {
            list: true,
            ..GuiSurface::default()
        });
        assert_eq!(list.overlay, OverlayKind::Picker);
        assert!(list.active_keys.is_empty());

        let filtered = of(GuiSurface {
            actions: Some(vec!["picker_toggle".into()]),
            ..GuiSurface::default()
        });
        assert_eq!(filtered.active_keys.len(), 1);
        assert!(matches!(
            filtered.active_keys[0].action,
            ActiveAction::Action(ref id) if id == "picker_toggle"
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

    #[test]
    fn ui_guide_navigation_reduces_paths_and_preserves_availability() {
        use ui_guide::types::{AvailabilityActor, AvailabilityStep};
        let inputs = GuiGuideInputs::read(DEFAULTS, "[ui_guide]\nenabled = true\n").unwrap();
        let nav = vec![
            GuiNavItem {
                path: "/accounting?secret=HOSTILE".into(),
                label: "Účtovníctvo\n".into(),
                section: Some("Dáta".into()),
                availability: ItemAvailability::Ready,
            },
            GuiNavItem {
                path: "/einvoicing".into(),
                label: "E-fakturácia".into(),
                section: Some("Dáta".into()),
                availability: ItemAvailability::NeedsSetup {
                    step: AvailabilityStep::EnableModule,
                    by: AvailabilityActor::You,
                },
            },
            GuiNavItem {
                path: "/empty".into(),
                label: "   ".into(),
                section: None,
                availability: ItemAvailability::Ready,
            },
        ];
        let snapshot = inputs.snapshot(
            "/home",
            true,
            None,
            &GuiSurface::default(),
            &nav,
            &GuiScreen::default(),
        );
        assert_eq!(snapshot.navigation.len(), 2);
        assert_eq!(snapshot.navigation[0].page, "accounting");
        assert_eq!(snapshot.navigation[0].label, "Účtovníctvo");
        assert_eq!(snapshot.navigation[1].page, "einvoicing");
        assert!(!serde_json::to_string(&snapshot).unwrap().contains("HOSTILE"));
    }

    #[test]
    fn ui_guide_screen_context_flows_into_location_and_sanitizes() {
        let inputs = GuiGuideInputs::read(DEFAULTS, "[ui_guide]\nenabled = true\n").unwrap();
        let screen = GuiScreen {
            title: Some("  Accounting\n".into()),
            sections: vec![
                GuiScreenSection {
                    id: "periods".into(),
                    label: "Periods\t".into(),
                    active: true,
                    availability: Some(ItemAvailability::Ready),
                },
                GuiScreenSection {
                    id: "".into(),
                    label: "Dropped".into(),
                    active: false,
                    availability: None,
                },
            ],
            actions: vec!["Close".into(), "Close".into(), "  ".into()],
        };
        let snapshot = inputs.snapshot(
            "/accounting",
            true,
            None,
            &GuiSurface::default(),
            &[],
            &screen,
        );
        let location = snapshot.location();
        assert_eq!(location.title.as_deref(), Some("Accounting"));
        assert_eq!(location.sections.len(), 1);
        assert_eq!(location.sections[0].label, "Periods");
        assert!(location.sections[0].active);
        assert_eq!(location.actions, ["Close"]);
    }
}

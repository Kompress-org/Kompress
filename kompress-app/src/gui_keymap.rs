//! GUI command keymap resolution, independent of the terminal input engine.
use crate::keybindings::AppKeybindings;
use serde::{Deserialize, Serialize};
use crate::key_functions::{self, KeyFunction};
use std::collections::{BTreeMap, HashMap};
use std::str::FromStr;
use tui_pages::{BuiltinNavigationPreset, Key, KeyStroke, NavigationAction, parse_key_sequence};

#[derive(Debug, Clone, Copy, Deserialize, Serialize, PartialEq, Eq)]
#[serde(rename_all = "lowercase")]
pub enum Preset {
    Default,
    Vim,
    Helix,
    Emacs,
    Vscode,
}

impl FromStr for Preset {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        match value {
            "default" => Ok(Self::Default),
            "vim" => Ok(Self::Vim),
            "helix" => Ok(Self::Helix),
            "emacs" => Ok(Self::Emacs),
            "vscode" => Ok(Self::Vscode),
            _ => Err(format!("Invalid editor.keybinding_mode: {value:?}")),
        }
    }
}

impl Preset {
    fn source(self) -> &'static str {
        match self {
            Self::Default | Self::Vim => {
                include_str!("../../tui-canvas/src/keybindings/presets/vim.toml")
            }
            Self::Helix => include_str!("../../tui-canvas/src/keybindings/presets/helix.toml"),
            Self::Emacs => include_str!("../../tui-canvas/src/keybindings/presets/emacs.toml"),
            Self::Vscode => include_str!("../../tui-canvas/src/keybindings/presets/vscode.toml"),
        }
    }

    /// The tui-pages preset behind this mode.
    fn pages(self) -> BuiltinNavigationPreset {
        match self {
            Self::Default | Self::Vim => BuiltinNavigationPreset::Vim,
            Self::Helix => BuiltinNavigationPreset::Helix,
            Self::Emacs => BuiltinNavigationPreset::Emacs,
            Self::Vscode => BuiltinNavigationPreset::Vscode,
        }
    }

    fn table(self) -> &'static str {
        match self {
            Self::Default | Self::Vim => "vim",
            Self::Helix => "helix",
            Self::Emacs => "emacs",
            Self::Vscode => "vscode",
        }
    }
}

#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
pub struct Step {
    pub key: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

/// What the tui-canvas `[nor]` presets offer that means something on a record page.
/// Word and text motions stay out: the GUI's inputs do their own editing.
/// Left and right move between the record grid's columns.
const CANVAS_ACTIONS: &[&str] = &[
    "enter_edit_mode_before",
    "enter_edit_mode_after",
    "enter_edit_mode_line_start",
    "enter_edit_mode_line_end",
    "move_up",
    "move_down",
    "move_left",
    "move_right",
    "move_first_line",
    "move_last_line",
    "next_field",
    "prev_field",
];

/// The sections client-gui2 reads or activates. Keep in step with `KeymapMode` in `lib/keybindings.ts`.
const GUI_MODES: &[&str] = &[
    "carry",
    "carry_fields",
    "command",
    "common",
    "company_completion",
    "confirm",
    "form_search",
    "general",
    "global",
    "ins",
    "magnify",
    "nor",
    "palette",
    "picker",
    "tauri",
];

/// The sections whose list keys the GUI's lists and prompts read.
const LIST_MODES: &[&str] = &["picker", "palette", "command"];
const SELECT_MODES: &[&str] = &["picker", "palette", "command", "company_completion"];

/// How client-gui2 runs a function.
enum GuiSupport {
    /// Not implemented yet: binding it would do nothing.
    Missing,
    /// The GUI's lists, tabs and forms handle these keys natively, so they are not commands.
    Native,
    /// A `registerActions` handler, which runs when bound in any active section.
    Dispatched,
    /// Widgets read it with `actionIn` or `listAction`, from these sections only.
    Read(&'static [&'static str]),
}

fn gui_support(function: KeyFunction) -> GuiSupport {
    use GuiSupport::*;
    use KeyFunction as F;
    match function {
        F::Accounting
        | F::CloseBuffer
        | F::ClosePane
        | F::EnterCommandMode
        | F::Exit
        | F::FocusNextPane
        | F::FocusPrevPane
        | F::GoToDefinition
        | F::KeybindingsPicker
        | F::NextBuffer
        | F::NextEntry
        | F::PickerToggle
        | F::PickerToggleCurrent
        | F::PreviousBuffer
        | F::PreviousEntry
        | F::RecordPanel
        | F::Refresh
        | F::Revert
        | F::RevertAndPreviousEntry
        | F::Save
        | F::SaveAndNextEntry
        | F::SplitHorizontal
        | F::SplitVertical
        | F::ToggleGridView
        | F::ToggleFilter
        | F::ToggleSidebar => Dispatched,
        F::NavUp | F::NavDown | F::NavLeft | F::NavRight => Native,
        F::Select => Read(SELECT_MODES),
        F::MoveNext | F::MovePrevious | F::CommandAutocomplete | F::CommandAutocompletePrevious => {
            Read(LIST_MODES)
        }
        F::ConfirmYes | F::ConfirmNo => Read(&["confirm"]),
        F::CancelFormSearch => Read(&["form_search"]),
        F::EditField | F::Magnify => Read(&["tauri"]),
        F::MagnifyIn | F::MagnifyOut => Read(&["magnify"]),
        F::AccountingClose
        | F::AccountingPeriods
        | F::AccountingRefresh
        | F::AccountingReopen
        | F::SaveVersion
        | F::CarryDeleteRule
        | F::CarryNextAction
        | F::CarryPreviousAction
        | F::CarryRule
        | F::CarrySearch
        | F::CommandBackspace
        | F::DeleteEntry
        | F::FindFilePaletteToggle
        | F::ChooseRate
        | F::FocusNext
        | F::FocusPrev
        | F::ForceQuit
        | F::FormFilter
        | F::IntroTableBackspace
        | F::IntroTableDigit(_)
        | F::KeysSearch
        | F::KeysProblems
        | F::KeysConfig
        | F::KeysMode
        | F::KeysClear
        | F::KeysPress
        | F::Print
        | F::Quit
        | F::SaveAndQuit
        | F::ToggleBufferList => Missing,
    }
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KeybindingSource {
    Builtin,
    DefaultConfig,
    Preset,
    GuiPreset,
    User,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum KeybindingIssueKind {
    UnknownMode,
    UnknownAction,
    NotInGui,
    WrongSection,
    InvalidKey,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct KeybindingIssue {
    pub mode: String,
    pub action: Option<String>,
    pub kind: KeybindingIssueKind,
    pub works_in: Vec<String>,
    pub detail: Option<String>,
}

#[derive(Debug, Clone, Copy, Serialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UnavailableReason {
    Missing,
    Native,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct UnavailableKeybinding {
    pub action: String,
    pub reason: UnavailableReason,
}

/// Why a binding in a section would not do anything.
fn binding_problem(mode: &str, action: &str) -> Option<KeybindingIssue> {
    if CANVAS_ACTIONS.contains(&action) {
        return None;
    }
    let (kind, works_in) = match key_functions::find(action).map(|info| gui_support(info.function)) {
        None => (KeybindingIssueKind::UnknownAction, Vec::new()),
        Some(GuiSupport::Missing) => (KeybindingIssueKind::NotInGui, Vec::new()),
        Some(GuiSupport::Read(modes)) if !modes.contains(&mode) => {
            (KeybindingIssueKind::WrongSection, modes.iter().map(|mode| mode.to_string()).collect())
        }
        Some(GuiSupport::Native | GuiSupport::Dispatched | GuiSupport::Read(_)) => return None,
    };
    Some(KeybindingIssue {
        mode: mode.to_string(),
        action: Some(action.to_string()),
        kind,
        works_in,
        detail: None,
    })
}

/// Whether a resolved binding belongs in the keymap sent to the GUI.
fn is_gui_command(mode: &str, action: &str) -> bool {
    let native = key_functions::find(action)
        .is_some_and(|info| matches!(gui_support(info.function), GuiSupport::Native));
    !native && binding_problem(mode, action).is_none()
}

fn step(stroke: KeyStroke) -> Step {
    let KeyStroke {
        key,
        ctrl,
        alt,
        mut shift,
    } = stroke;
    let key = match key {
        Key::Char(' ') => "space".to_string(),
        // The browser reports these as the shifted character, without the modifier.
        Key::Char(c) if shift && !ctrl && !alt => {
            shift = false;
            c.to_uppercase().to_string()
        }
        Key::Char(c) => c.to_string(),
        Key::BackTab => {
            shift = true;
            "tab".to_string()
        }
        Key::F(number) => format!("f{number}"),
        Key::Enter => "enter".to_string(),
        Key::Tab => "tab".to_string(),
        Key::Esc => "esc".to_string(),
        Key::Backspace => "backspace".to_string(),
        Key::Up => "up".to_string(),
        Key::Down => "down".to_string(),
        Key::Left => "left".to_string(),
        Key::Right => "right".to_string(),
        Key::Home => "home".to_string(),
        Key::End => "end".to_string(),
        Key::PageUp => "pageup".to_string(),
        Key::PageDown => "pagedown".to_string(),
        Key::Delete => "delete".to_string(),
        Key::Insert => "insert".to_string(),
    };
    Step {
        key,
        ctrl,
        alt,
        shift,
        meta: false,
    }
}

pub fn stroke_from_step(step: &Step) -> Option<KeyStroke> {
    if step.meta {
        return None;
    }

    let key = match step.key.as_str() {
        "space" => Key::Char(' '),
        "enter" => Key::Enter,
        "tab" if step.shift => Key::BackTab,
        "tab" => Key::Tab,
        "esc" => Key::Esc,
        "backspace" => Key::Backspace,
        "up" => Key::Up,
        "down" => Key::Down,
        "left" => Key::Left,
        "right" => Key::Right,
        "home" => Key::Home,
        "end" => Key::End,
        "pageup" => Key::PageUp,
        "pagedown" => Key::PageDown,
        "delete" => Key::Delete,
        "insert" => Key::Insert,
        name => {
            let mut chars = name.chars();
            match (chars.next()?, chars.next()) {
                (character, None) => Key::Char(character),
                ('f', Some(_)) => Key::F(name[1..].parse().ok()?),
                _ => return None,
            }
        }
    };
    Some(KeyStroke {
        key,
        ctrl: step.ctrl,
        alt: step.alt,
        shift: step.shift && key != Key::BackTab,
    })
}

/// Parse a binding the way the TUI does, into the steps the browser reports.
pub fn parse_binding(binding: &str) -> Result<Vec<Step>, String> {
    let strokes = parse_key_sequence(binding).map_err(|error| error.to_string())?;
    Ok(strokes.into_iter().map(step).collect())
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Binding {
    pub action: String,
    pub sequences: Vec<Vec<Step>>,
    pub source: KeybindingSource,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Conflict {
    pub mode: String,
    pub key: String,
    pub first_action: String,
    pub second_action: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Keymap {
    pub preset: Preset,
    pub show_key_hints: bool,
    pub modes: BTreeMap<String, Vec<Binding>>,
    pub conflicts: Vec<Conflict>,
    pub issues: Vec<KeybindingIssue>,
    pub unavailable: Vec<UnavailableKeybinding>,
}

#[derive(Deserialize, Default)]
struct Config {
    #[serde(default)]
    editor: Editor,
    #[serde(default)]
    key_menu: KeyMenu,
    #[serde(default)]
    keybindings: AppKeybindings,
}
#[derive(Deserialize, Default)]
struct Editor {
    keybinding_mode: Option<Preset>,
}
#[derive(Deserialize, Default)]
struct KeyMenu {
    show_keybindings: Option<bool>,
}

fn parse(source: &str) -> Result<Config, String> {
    toml::from_str(source).map_err(|error| format!("Invalid keybindings TOML: {error}"))
}

fn add_actions(
    target: &mut BTreeMap<String, (Vec<Vec<Step>>, KeybindingSource)>,
    source: KeybindingSource,
    actions: &std::collections::HashMap<String, Vec<String>>,
) -> Result<(), String> {
    for (action, keys) in actions {
        let (sequences, _) = target.entry(action.clone()).or_insert_with(|| (Vec::new(), source));
        for key in keys {
            let sequence = parse_binding(key)?;
            if !sequences.contains(&sequence) {
                sequences.push(sequence);
            }
        }
    }
    Ok(())
}

type Modes = BTreeMap<String, BTreeMap<String, (Vec<Vec<Step>>, KeybindingSource)>>;

fn canonical<'a>(mode: &str, action: &'a str) -> &'a str {
    if CLIENT_PROMPT_SECTIONS.contains(&mode) {
        match action {
            "nav_down" => "move_next",
            "nav_up" => "move_previous",
            _ => action,
        }
    } else {
        action
    }
}

fn layer(target: &mut Modes, keybindings: &AppKeybindings, source: KeybindingSource) -> Result<(), String> {
    for (mode, bindings) in std::iter::once(("global", &keybindings.global))
        .chain(keybindings.modes.iter().map(|(mode, bindings)| (mode.as_str(), bindings)))
    {
        let mut actions = BTreeMap::new();
        for (action, keys) in bindings {
            add_actions(&mut actions, source, &[(canonical(mode, action).to_string(), keys.clone())].into_iter().collect())?;
        }
        target.entry(mode.to_string()).or_default().extend(actions);
    }
    Ok(())
}

/// The client's name for a tui-pages navigation action, where the client has that command.
fn client_action(action: NavigationAction) -> Option<&'static str> {
    use NavigationAction as N;
    match action {
        N::NextBuffer => Some("next_buffer"),
        N::PrevBuffer => Some("previous_buffer"),
        N::CloseBuffer => Some("close_buffer"),
        N::NextPane => Some("focus_next_pane"),
        N::PrevPane => Some("focus_prev_pane"),
        N::ClosePane => Some("close_pane"),
        N::SplitVertical => Some("split_vertical"),
        N::SplitHorizontal => Some("split_horizontal"),
        N::LeaveSection => Some("exit"),
        N::FocusUp
        | N::FocusDown
        | N::FocusLeft
        | N::FocusRight
        | N::FocusNext
        | N::FocusPrev
        | N::Activate
        | N::Quit => None,
    }
}

fn layer_preset_section(target: &mut Modes, preset: BuiltinNavigationPreset, section: &str) -> Result<(), String> {
    let preset = preset
        .preset()
        .map_err(|error| format!("Invalid navigation preset: {error}"))?;
    let mut actions = BTreeMap::new();
    for binding in preset.section(section).into_iter().flat_map(|section| &section.bindings) {
        if let Some(action) = client_action(binding.action) {
            let keys = [(action.to_string(), binding.keys.clone())].into_iter().collect();
            add_actions(&mut actions, KeybindingSource::Preset, &keys)?;
        }
    }
    for (action, sequences) in actions {
        let mode = if action == "exit" { "general" } else { "global" };
        target.entry(mode.to_string()).or_default().insert(action, sequences);
    }
    Ok(())
}

/// The client's names for the prompt actions, in the sections where it lets users remap them.
const CLIENT_PROMPT_SECTIONS: &[&str] = &["command", "palette", "picker"];
fn layer_prompt(target: &mut Modes, preset: BuiltinNavigationPreset) -> Result<(), String> {
    let document: toml::Value =
        toml::from_str(preset.toml()).map_err(|e| format!("Invalid bundled preset: {e}"))?;
    let keys: HashMap<String, Vec<String>> = document
        .get("prompt")
        .cloned()
        .ok_or_else(|| format!("Preset {preset} has no [prompt] section"))?
        .try_into()
        .map_err(|e| format!("Invalid prompt keys: {e}"))?;
    let mut actions = BTreeMap::new();
    for (action, keys) in keys {
        let action = match action.as_str() {
            "completion_next" => "command_autocomplete",
            "completion_previous" => "command_autocomplete_previous",
            _ => &action,
        };
        add_actions(&mut actions, KeybindingSource::Preset, &[(action.to_string(), keys)].into_iter().collect())?;
    }
    for mode in CLIENT_PROMPT_SECTIONS {
        target.entry(mode.to_string()).or_default().extend(actions.clone());
    }
    Ok(())
}

fn gui_preset_keys() -> Result<HashMap<String, AppKeybindings>, String> {
    toml::from_str(include_str!("gui_preset_keys.toml"))
        .map_err(|error| format!("Invalid gui_preset_keys.toml: {error}"))
}

/// Resolve the client's keys, then the preset's, then the user's on top of them.
pub fn resolve(client_defaults: &str, user: &str) -> Result<Keymap, String> {
    let defaults = parse(client_defaults)?;
    let user = parse(user)?;
    let preset = user.editor.keybinding_mode.unwrap_or(Preset::Default);
    let preset_doc: toml::Value =
        toml::from_str(preset.source()).map_err(|e| format!("Invalid bundled preset: {e}"))?;
    let mut modes = Modes::new();
    let actions = modes.entry("nor".into()).or_default();
    for action in CANVAS_ACTIONS {
        let Some(keys) = preset_doc["nor"].get(action) else {
            continue;
        };
        let keys: Vec<String> = keys
            .clone()
            .try_into()
            .map_err(|e| format!("Invalid preset action: {e}"))?;
        add_actions(actions, KeybindingSource::Preset, &[(action.to_string(), keys)].into_iter().collect())?;
    }
    let shared = crate::builtin_keys::load()?;
    let mut base = AppKeybindings::default();
    for (mode, actions) in shared {
        // The intro page's numeric table selector exists only in the terminal client.
        if mode != crate::builtin_keys::INTRO {
            base.modes.insert(mode, actions.into_iter().collect());
        }
    }
    layer(&mut modes, &base, KeybindingSource::Builtin)?;
    layer(&mut modes, &defaults.keybindings, KeybindingSource::DefaultConfig)?;
    layer_preset_section(&mut modes, preset.pages(), "general")?;
    layer_preset_section(&mut modes, preset.pages(), "navigation")?;
    layer_prompt(&mut modes, preset.pages())?;
    let gui_keys = gui_preset_keys()?;
    if let Some(keys) = gui_keys.get(preset.table()) {
        layer(&mut modes, keys, KeybindingSource::GuiPreset)?;
    }
    let mut issues = Vec::new();
    for (mode, bindings) in std::iter::once(("global", &user.keybindings.global))
        .chain(user.keybindings.modes.iter().map(|(mode, bindings)| (mode.as_str(), bindings)))
    {
        if !GUI_MODES.contains(&mode) {
            issues.push(KeybindingIssue {
                mode: mode.to_string(),
                action: None,
                kind: KeybindingIssueKind::UnknownMode,
                works_in: Vec::new(),
                detail: None,
            });
            continue;
        }
        let mut actions = BTreeMap::new();
        for (name, keys) in bindings {
            let action = canonical(mode, name);
            if let Some(problem) = binding_problem(mode, action) {
                issues.push(problem);
                continue;
            }
            let mut chosen = BTreeMap::new();
            match add_actions(&mut chosen, KeybindingSource::User, &[(action.to_string(), keys.clone())].into_iter().collect()) {
                Ok(()) => {
                    for (action, (sequences, source)) in chosen {
                        let (merged, _) = actions.entry(action).or_insert_with(|| (Vec::new(), source));
                        for sequence in sequences {
                            if !merged.contains(&sequence) {
                                merged.push(sequence);
                            }
                        }
                    }
                },
                Err(error) => issues.push(KeybindingIssue {
                    mode: mode.to_string(),
                    action: Some(action.to_string()),
                    kind: KeybindingIssueKind::InvalidKey,
                    works_in: Vec::new(),
                    detail: Some(error),
                }),
            }
        }
        modes.entry(mode.to_string()).or_default().extend(actions);
    }
    let modes: BTreeMap<String, Vec<Binding>> = modes.into_iter().map(|(mode, actions)| {
        let bindings = actions.into_iter()
            .filter(|(action, _)| is_gui_command(&mode, action))
            .map(|(action, (sequences, source))| Binding { action, sequences, source }).collect();
        (mode, bindings)
    }).collect();
    let mut conflicts = Vec::new();
    for (mode, bindings) in &modes {
        for (index, first) in bindings.iter().enumerate() {
            for second in &bindings[index + 1..] {
                for a in &first.sequences {
                    for b in &second.sequences {
                        if a.starts_with(b) || b.starts_with(a) {
                            let prefix = if a.len() <= b.len() { a } else { b };
                            let key = prefix
                                .iter()
                                .map(|step| {
                                    let mut parts = Vec::new();
                                    if step.ctrl {
                                        parts.push("ctrl");
                                    }
                                    if step.alt {
                                        parts.push("alt");
                                    }
                                    if step.shift {
                                        parts.push("shift");
                                    }
                                    if step.meta {
                                        parts.push("meta");
                                    }
                                    parts.push(&step.key);
                                    parts.join("+")
                                })
                                .collect::<Vec<_>>()
                                .join(" ");
                            let conflict = Conflict {
                                mode: mode.clone(),
                                key,
                                first_action: first.action.clone(),
                                second_action: second.action.clone(),
                            };
                            if !conflicts.contains(&conflict) {
                                conflicts.push(conflict);
                            }
                        }
                    }
                }
            }
        }
    }
    let unavailable = key_functions::FUNCTIONS.iter().filter_map(|info| {
        let reason = match gui_support(info.function) {
            GuiSupport::Missing => UnavailableReason::Missing,
            GuiSupport::Native => UnavailableReason::Native,
            GuiSupport::Dispatched | GuiSupport::Read(_) => return None,
        };
        Some((info.name.to_string(), reason))
    }).collect::<BTreeMap<_, _>>().into_iter()
        .map(|(action, reason)| UnavailableKeybinding { action, reason }).collect();
    Ok(Keymap {
        preset,
        show_key_hints: user.key_menu.show_keybindings.unwrap_or(true),
        modes,
        issues,
        unavailable,
        conflicts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const DEFAULTS: &str = include_str!("../../client-gui2/default_config.toml");

    #[test]
    fn browser_steps_round_trip_all_key_variants() {
        for binding in [
            "g", "G", "ctrl+shift+g", "alt+é", "space", "shift+space", "enter", "tab",
            "shift+tab", "esc", "backspace", "up", "down", "left", "right", "home", "end",
            "pageup", "pagedown", "delete", "insert", "f1", "shift+f12",
        ] {
            let original = tui_pages::parse_key_stroke(binding).unwrap();
            let browser = step(original);
            let restored = stroke_from_step(&browser).unwrap();
            if matches!(original.key, Key::Char('g')) && original.shift && !original.ctrl {
                assert_eq!(restored.key, Key::Char('G'));
                assert!(!restored.shift);
            } else {
                assert_eq!(restored, original);
            }
            assert_eq!(step(restored), browser);
            assert_eq!(stroke_from_step(&Step { meta: true, ..browser }), None);
        }
    }

    fn sequences(map: &Keymap, action: &str) -> Vec<Vec<Step>> {
        ["global", "general", "nor", "tauri", "common"].into_iter()
            .flat_map(|mode| map.modes.get(mode).into_iter().flatten())
            .find(|b| b.action == action)
            .unwrap()
            .sequences
            .clone()
    }
    fn mode(preset: &str) -> String {
        format!("[editor]\nkeybinding_mode = \"{preset}\"\n")
    }
    #[test]
    fn shared_defaults_preserve_overlay_keys_and_have_no_copies() {
        for preset in ["default", "vim", "helix", "emacs", "vscode"] {
            let map = resolve(DEFAULTS, &mode(preset)).unwrap();
            let next: &[&str] = if preset == "vscode" { &["down"] } else { &["ctrl+n", "down"] };
            let exit: &[&str] = match preset {
                "vscode" => &["esc"],
                "emacs" => &["esc", "ctrl+g"],
                _ => &["esc", "ctrl+c"],
            };
            for (mode, action, keys) in [
                ("picker", "move_next", next),
                ("picker", "select", &["enter"][..]),
                ("picker", "exit", exit),
                ("palette", "command_autocomplete", &["tab"][..]),
                ("company_completion", "select", &["enter", "tab"][..]),
            ] {
                let binding = map.modes[mode].iter().find(|binding| binding.action == action).unwrap();
                let expected: Vec<_> = keys.iter().map(|key| parse_binding(key).unwrap()).collect();
                assert_eq!(binding.sequences, expected, "{preset} {mode}.{action}");
            }
            for (mode, actions) in crate::builtin_keys::load().unwrap() {
                if mode == crate::builtin_keys::INTRO { continue; }
                for action in actions.keys() {
                    let user = format!("{}\n[keybindings.{mode}]\n{action} = [\"ctrl+z\"]\n", self::mode(preset));
                    let problem = binding_problem(&mode, canonical(&mode, &action));
                    assert_eq!(resolve(DEFAULTS, &user).unwrap().issues, Vec::from_iter(problem), "{mode}.{action}");
                }
            }
        }
        let defaults = parse(DEFAULTS).unwrap();
        for (mode, actions) in crate::builtin_keys::load().unwrap() {
            let gui = if mode == "global" { Some(&defaults.keybindings.global) } else { defaults.keybindings.modes.get(&mode) };
            for (action, keys) in actions {
                if let Some(copies) = gui.and_then(|gui| gui.get(&action)) {
                    let normalized = |keys: &[String]| keys.iter().map(|key| parse_binding(key).unwrap()).collect::<Vec<_>>();
                    assert_ne!(normalized(&keys), normalized(copies), "duplicate {mode}.{action}");
                }
            }
        }
    }

    #[test]
    fn a_function_needs_no_default_key_to_be_bound() {
        let map = resolve("", "[keybindings.confirm]\nconfirm_yes = ['ctrl+t']\n").unwrap();
        assert!(map.issues.is_empty(), "{:?}", map.issues);
        assert_eq!(map.modes["confirm"][0].action, "confirm_yes");
        assert_eq!(map.modes["confirm"][0].sequences, vec![parse_binding("ctrl+t").unwrap()]);
    }

    #[test]
    fn bindings_that_would_do_nothing_are_reported_and_left_out() {
        let map = resolve(
            DEFAULTS,
            "[keybindings.ins]\nconfirm_yes = ['ctrl+t']\n[keybindings.carry]\ncarry_rule = ['ctrl+r']\n",
        )
        .unwrap();
        let mut issues = map.issues.clone();
        issues.sort_by(|a, b| a.mode.cmp(&b.mode));
        assert_eq!(issues, [
            binding_problem("carry", "carry_rule").unwrap(),
            binding_problem("ins", "confirm_yes").unwrap(),
        ]);
        for bindings in map.modes.values() {
            assert!(bindings.iter().all(|binding| binding.action != "carry_rule"));
        }
        assert!(map.modes["ins"].iter().all(|binding| binding.action != "confirm_yes"));
    }

    #[test]
    fn exit_comes_from_the_preset() {
        let exit = |preset: &str| {
            resolve(DEFAULTS, &format!("[editor]\nkeybinding_mode = \"{preset}\"\n")).unwrap().modes["general"]
                .iter().find(|binding| binding.action == "exit").unwrap().sequences.clone()
        };
        let keys = |keys: &[&str]| keys.iter().map(|key| parse_binding(key).unwrap()).collect::<Vec<_>>();
        assert_eq!(exit("helix"), keys(&["esc"]));
        assert_eq!(exit("emacs"), keys(&["esc", "ctrl+g"]));
    }

    #[test]
    fn company_completion_select_can_be_remapped() {
        let map = resolve(DEFAULTS, "[keybindings.company_completion]\nselect = ['ctrl+y']\n").unwrap();
        assert!(map.issues.is_empty(), "{:?}", map.issues);
        let keys = |action: &str| map.modes["company_completion"].iter().find(|binding| binding.action == action).unwrap().sequences.clone();
        assert_eq!(keys("select"), vec![parse_binding("ctrl+y").unwrap()]);
    }

    #[test]
    fn every_bundled_key_names_a_known_function_and_section() {
        let known = |mode: &str, action: &str| {
            let action = canonical(mode, action);
            assert!(
                CANVAS_ACTIONS.contains(&action) || key_functions::find(action).is_some(),
                "{mode}.{action}"
            );
        };
        let shipped = parse(DEFAULTS).unwrap().keybindings;
        for keybindings in std::iter::once(&shipped).chain(gui_preset_keys().unwrap().values()) {
            for action in keybindings.global.keys() {
                known("global", action);
            }
            for (mode, actions) in &keybindings.modes {
                assert!(GUI_MODES.contains(&mode.as_str()), "{mode}");
                for action in actions.keys() {
                    known(mode, action);
                }
            }
        }
        for (mode, actions) in crate::builtin_keys::load().unwrap() {
            for action in actions.keys() {
                known(&mode, action);
            }
        }
    }

    /// TS refers to functions by string, so this holds `gui_support` to what the frontend contains.
    #[test]
    fn gui_support_matches_the_frontend_sources() {
        fn sources(dir: &std::path::Path, found: &mut Vec<String>) {
            for entry in std::fs::read_dir(dir).unwrap() {
                let path = entry.unwrap().path();
                let name = path.to_string_lossy().to_string();
                if path.is_dir() {
                    sources(&path, found);
                } else if (name.ends_with(".ts") || name.ends_with(".tsx")) && !name.contains(".test.") {
                    found.push(std::fs::read_to_string(path).unwrap());
                }
            }
        }
        let mut files = Vec::new();
        sources(&std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../client-gui2/src"), &mut files);
        let code = files.join("\n");
        // Labels exist for functions the GUI does not run yet.
        let code: String = code.lines().filter(|line| !line.contains("tr(\"keybindings-action")).collect::<Vec<_>>().join("\n");
        let mentioned = |name: &str| {
            let is_word = |c: char| c.is_ascii_alphanumeric() || c == '_' || c == '-';
            code.match_indices(name).any(|(start, _)| {
                !code[..start].chars().next_back().is_some_and(is_word)
                    && !code[start + name.len()..].chars().next().is_some_and(is_word)
            })
        };
        for info in key_functions::FUNCTIONS {
            match gui_support(info.function) {
                GuiSupport::Dispatched | GuiSupport::Read(_) => {
                    assert!(mentioned(info.name), "{} has no handler in client-gui2", info.name);
                }
                // Plain words and section names appear for unrelated reasons.
                GuiSupport::Missing if info.name.contains('_') && !GUI_MODES.contains(&info.name) => {
                    assert!(!mentioned(info.name), "{} is handled in client-gui2, so it is not Missing", info.name);
                }
                GuiSupport::Missing | GuiSupport::Native => {}
            }
        }
    }

    #[test]
    fn shipped_keymap_has_no_conflicts_in_any_preset() {
        for preset in ["default", "vim", "helix", "emacs", "vscode"] {
            let map = resolve(DEFAULTS, &mode(preset)).unwrap();
            assert_eq!(map.conflicts, Vec::new(), "{preset}");
            assert!(map.modes["general"].iter().all(|b| !b.action.starts_with("nav_")));
        }
    }
    // The record page registers these, so each must be reachable from its mode stack.
    #[test]
    fn record_page_actions_are_bound_in_its_modes() {
        let actions = [
            ("nor", "enter_edit_mode_before"),
            ("nor", "move_up"),
            ("nor", "move_down"),
            ("nor", "move_left"),
            ("nor", "move_right"),
            ("nor", "toggle_grid_view"),
            ("nor", "go_to_definition"),
            ("nor", "previous_entry"),
            ("nor", "next_entry"),
            ("nor", "save_and_next_entry"),
            ("nor", "revert_and_previous_entry"),
            ("nor", "refresh"),
            ("nor", "record_panel"),
            ("nor", "split_vertical"),
            ("nor", "split_horizontal"),
            ("nor", "focus_next_pane"),
            ("nor", "focus_prev_pane"),
            ("nor", "close_pane"),
            ("nor", "exit"),
            ("nor", "revert"),
            ("nor", "save"),
            ("nor", "picker_toggle"),
            ("nor", "picker_toggle_current"),
            ("nor", "enter_command_mode"),
            ("ins", "exit"),
            ("ins", "save"),
        ];
        for preset in ["default", "vim", "helix", "emacs", "vscode"] {
            let map = resolve(DEFAULTS, &mode(preset)).unwrap();
            for (first, action) in actions {
                let bound = [first, "tauri", "general", "common", "global"]
                    .into_iter()
                    .flat_map(|mode| map.modes.get(mode).into_iter().flatten())
                    .any(|binding| binding.action == action);
                assert!(bound, "{preset}: {action} from {first}");
            }
        }
    }
    #[test]
    fn record_page_widget_keys_follow_config() {
        for preset in ["default", "vim", "helix", "emacs", "vscode"] {
            let map = resolve(DEFAULTS, &mode(preset)).unwrap();
            for (mode, action) in [
                ("ins", "next_field"),
                ("ins", "prev_field"),
                ("tauri", "edit_field"),
                ("confirm", "confirm_yes"),
                ("confirm", "confirm_no"),
                ("general", "exit"),
            ] {
                assert!(map.modes[mode].iter().any(|binding| binding.action == action && !binding.sequences.is_empty()), "{preset}: {mode}.{action}");
            }
            let user = format!("{}\n[keybindings.ins]\nnext_field = [\"ctrl+j\"]\n", mode(preset));
            let map = resolve(DEFAULTS, &user).unwrap();
            let binding = map.modes["ins"].iter().find(|binding| binding.action == "next_field").unwrap();
            assert_eq!(binding.sequences, vec![parse_binding("ctrl+j").unwrap()], "{preset}");
        }
    }
    #[test]
    fn shipped_keys_parse() {
        let client = parse(DEFAULTS).unwrap().keybindings;
        let overlays = gui_preset_keys().unwrap();
        for bindings in overlays.values().chain([&client]) {
            for keys in bindings
                .global
                .values()
                .chain(bindings.modes.values().flat_map(|m| m.values()))
            {
                for key in keys {
                    parse_binding(key).unwrap();
                }
            }
        }
    }
    #[test]
    fn preset_keys_only_name_client_commands() {
        let known = |action: &str| CANVAS_ACTIONS.contains(&action) || key_functions::find(action).is_some();
        for (table, bindings) in gui_preset_keys().unwrap() {
            for action in bindings
                .global
                .keys()
                .chain(bindings.modes.values().flat_map(|m| m.keys()))
            {
                assert!(known(action), "{table}.{action}");
            }
        }
    }
    #[test]
    fn helix_is_exactly_the_client() {
        let config = parse(DEFAULTS).unwrap().keybindings;
        let map = resolve(DEFAULTS, &mode("helix")).unwrap();
        for (action, keys) in config.global.iter().filter(|(action, _)| is_gui_command("global", action)) {
            let keys: Vec<_> = keys.iter().map(|k| parse_binding(k).unwrap()).collect();
            assert_eq!(sequences(&map, action), keys, "{action}");
        }
        for (action, keys) in [
            ("next_buffer", &["space+b+n", "g+n"][..]),
            ("previous_buffer", &["space+b+p", "g+p"][..]),
            ("close_buffer", &["space+b+d"][..]),
            ("split_vertical", &["space+w+v"][..]),
            ("split_horizontal", &["space+w+s"][..]),
            ("focus_next_pane", &["space+w+n"][..]),
            ("focus_prev_pane", &["space+w+p"][..]),
            ("close_pane", &["space+w+d"][..]),
        ] {
            let keys: Vec<_> = keys.iter().map(|key| parse_binding(key).unwrap()).collect();
            assert_eq!(sequences(&map, action), keys, "{action}");
        }
    }
    #[test]
    fn pane_shortcuts_respect_remaps_and_keep_save_separate() {
        let map = resolve(DEFAULTS, "[keybindings]\nsplit_vertical=['alt+1']\nclose_pane=[]").unwrap();
        assert!(map.issues.is_empty());
        assert_eq!(sequences(&map, "split_vertical"), vec![parse_binding("alt+1").unwrap()]);
        assert!(sequences(&map, "close_pane").is_empty());
        for preset in ["helix", "vim", "default", "emacs", "vscode"] {
            let map = resolve(DEFAULTS, &mode(preset)).unwrap();
            let save = sequences(&map, "save");
            for action in ["split_vertical", "split_horizontal", "close_pane", "focus_next_pane", "focus_prev_pane"] {
                let keys = sequences(&map, action);
                assert!(!keys.is_empty(), "{preset} {action}");
                assert!(!keys.iter().any(|key| save.contains(key)), "{preset} {action}");
            }
        }
    }
    #[test]
    fn keys_follow_the_preset() {
        let key = |preset: &str, action: &str| sequences(&resolve(DEFAULTS, &mode(preset)).unwrap(), action);
        for (preset, action, keys) in [
            ("vscode", "picker_toggle", "ctrl+f"),
            ("helix", "picker_toggle", "space+f"),
            ("emacs", "picker_toggle", "ctrl+x ctrl+f"),
            // These come from the tui-pages presets.
            ("vscode", "next_buffer", "ctrl+pagedown"),
            ("vim", "next_buffer", "]"),
            ("helix", "close_buffer", "space+b+d"),
            // These come from the tui-canvas presets.
            ("vim", "move_first_line", "g+g"),
            ("vim", "move_last_line", "shift+g"),
            ("vim", "enter_edit_mode_line_end", "shift+a"),
            ("vscode", "move_first_line", "ctrl+home"),
            ("vscode", "enter_edit_mode_after", "a"),
            ("emacs", "prev_field", "shift+tab"),
            // This comes from the tui-pages preset's [general].
            ("vscode", "exit", "esc"),
        ] {
            assert_eq!(key(preset, action), vec![parse_binding(keys).unwrap()], "{preset} {action}");
        }
    }
    #[test]
    fn leaving_and_text_motions() {
        let map = |preset: &str| resolve(DEFAULTS, &mode(preset)).unwrap();
        assert_eq!(
            sequences(&map("emacs"), "exit"),
            vec![parse_binding("esc").unwrap(), parse_binding("ctrl+g").unwrap()]
        );
        for preset in ["vim", "helix", "emacs", "vscode"] {
            let map = map(preset);
            assert!(!map.modes.values().flatten().any(|b| b.action.starts_with("move_word")), "{preset}");
            assert!(!map.modes.values().flatten().any(|b| b.action == "delete_selection"), "{preset}");
        }
        // Emacs has no such keys in its preset, so there is nothing to bind.
        assert!(!map("emacs").modes["nor"].iter().any(|b| b.action == "move_first_line"));
    }
    // Dropdowns and the palette read these directly; an unbound one silently stops working.
    #[test]
    fn list_widgets_have_their_keys_in_every_preset() {
        for preset in ["default", "vim", "helix", "emacs", "vscode"] {
            let map = resolve(DEFAULTS, &mode(preset)).unwrap();
            for (mode, action) in [
                ("picker", "move_next"),
                ("picker", "move_previous"),
                ("picker", "select"),
                ("picker", "command_autocomplete"),
                ("picker", "exit"),
                ("palette", "move_next"),
                ("palette", "move_previous"),
                ("palette", "select"),
                ("carry_fields", "move_down"),
                ("carry_fields", "move_up"),
            ] {
                assert!(map.modes[mode].iter().any(|b| b.action == action && !b.sequences.is_empty()), "{preset}: {mode} {action}");
            }
        }
    }
    #[test]
    fn prompt_keys_remap_like_the_client() {
        let keys = |user: &str, action: &str| {
            resolve(DEFAULTS, user)
                .unwrap()
                .modes.remove("command").unwrap()
                .into_iter()
                .find(|binding| binding.action == action)
                .unwrap()
                .sequences
        };
        let one = |key: &str| parse_binding(key).unwrap();
        let user = format!(
            "{}\n[keybindings.command]\nmove_next = [\"ctrl+j\"]\ncommand_autocomplete = [\"ctrl+y\"]\n[keybindings.picker]\nnav_up = [\"ctrl+k\"]\n",
            mode("vscode")
        );
        assert_eq!(keys(&user, "move_next"), vec![one("ctrl+j")]);
        assert_eq!(keys(&user, "command_autocomplete"), vec![one("ctrl+y")]);
        assert_eq!(resolve(DEFAULTS, &user).unwrap().modes["picker"].iter().find(|b| b.action == "move_previous").unwrap().sequences, vec![one("ctrl+k")]);
        assert_eq!(keys(&user, "select"), vec![one("enter")]);
    }
    #[test]
    fn prompt_keys_come_from_the_preset() {
        let keys = |preset: &str, action: &str| {
            resolve(DEFAULTS, &mode(preset))
                .unwrap()
                .modes.remove("command").unwrap()
                .into_iter()
                .find(|binding| binding.action == action)
                .unwrap()
                .sequences
        };
        let one = |key: &str| parse_binding(key).unwrap();
        for preset in ["default", "vim", "helix", "emacs", "vscode"] {
            let mut actions: Vec<_> = resolve(DEFAULTS, &mode(preset))
                .unwrap()
                .modes.remove("command").unwrap()
                .into_iter()
                .filter(|binding| binding.action != "command_backspace")
                .map(|binding| binding.action)
                .collect();
            actions.sort();
            assert_eq!(
                actions,
                [
                    "command_autocomplete",
                    "command_autocomplete_previous",
                    "exit",
                    "move_next",
                    "move_previous",
                    "select"
                ],
                "{preset}"
            );
        }
        assert_eq!(keys("vscode", "move_next"), vec![one("down")]);
        assert!(keys("helix", "move_next").contains(&one("ctrl+n")));
        assert!(keys("emacs", "exit").contains(&one("ctrl+g")));
        assert!(!keys("vscode", "exit").contains(&one("ctrl+c")));
    }
    #[test]
    fn user_keys_replace_the_preset_per_action() {
        let user = format!(
            "{}[keybindings]\npicker_toggle = ['ctrl+o']\nnext_buffer = []\n",
            mode("vscode")
        );
        let map = resolve(DEFAULTS, &user).unwrap();
        assert_eq!(
            sequences(&map, "picker_toggle"),
            vec![parse_binding("ctrl+o").unwrap()]
        );
        assert!(sequences(&map, "next_buffer").is_empty());
        assert_eq!(
            sequences(&map, "toggle_sidebar"),
            vec![parse_binding("ctrl+b").unwrap()]
        );
    }
    #[test]
    fn copied_defaults_are_explicit_choices() {
        let seeded = DEFAULTS.replace("keybinding_mode = \"helix\"", "keybinding_mode = \"vscode\"");
        let map = resolve(DEFAULTS, &seeded).unwrap();
        assert_eq!(sequences(&map, "picker_toggle"), vec![parse_binding("space+f").unwrap()]);
    }
    #[test]
    fn canonical_steps() {
        for (text, keys) in [
            ("space+b+p", vec!["space", "b", "p"]),
            ("ctrl+shift+s", vec!["s"]),
            ("g+d", vec!["g", "d"]),
            ("Shift+Tab", vec!["tab"]),
            ("shift+g", vec!["G"]),
            ("G", vec!["G"]),
            (":", vec![":"]),
            ("space+?", vec!["space", "?"]),
            ("ctrl+;", vec![";"]),
            ("Up", vec!["up"]),
            ("esc", vec!["esc"]),
        ] {
            assert_eq!(
                parse_binding(text)
                    .unwrap()
                    .iter()
                    .map(|s| s.key.as_str())
                    .collect::<Vec<_>>(),
                keys
            );
        }
        assert!(parse_binding("Shift+Tab").unwrap()[0].shift);
        let modified = &parse_binding("ctrl+shift+s").unwrap()[0];
        assert!(modified.ctrl && modified.shift && !modified.alt && !modified.meta);
        for text in ["shift+g", "G", ":", "space+?"] {
            assert!(parse_binding(text).unwrap().iter().all(|s| !s.shift));
        }
        assert!(parse_binding("ctrl+;").unwrap()[0].ctrl);
        assert!(parse_binding("meta+k").unwrap()[0].alt);
        for (alias, canonical) in [
            ("escape", "esc"),
            ("return", "enter"),
            ("bs", "backspace"),
            ("page_up", "pageup"),
            ("control+s", "ctrl+s"),
            ("backtab", "shift+tab"),
        ] {
            assert_eq!(
                parse_binding(alias).unwrap(),
                parse_binding(canonical).unwrap()
            );
        }
    }
    #[test]
    fn modes_remap_normalize_and_report_issues() {
        let user = "[keybindings.picker]\nnav_down=['ctrl+j']\nselect=[]\nunknown=['q']\nexit=['notakey']\n[keybindings.ignored]\nselect=['q']";
        let map = resolve(DEFAULTS, user).unwrap();
        assert_eq!(map.issues.len(), 3);
        let binding = |mode: &str, action: &str| map.modes[mode].iter().find(|b| b.action == action).unwrap().sequences.clone();
        assert_eq!(binding("picker", "move_next"), vec![parse_binding("ctrl+j").unwrap()]);
        assert_eq!(binding("command", "move_next"), vec![parse_binding("ctrl+n").unwrap(), parse_binding("down").unwrap()]);
        assert!(binding("picker", "select").is_empty());
        for preset in ["default", "vim", "helix", "emacs", "vscode"] {
            assert!(!sequences(&resolve(DEFAULTS, &mode(preset)).unwrap(), "next_field").is_empty());
        }
        let map = resolve("[keybindings.one]\na=['x']\n[keybindings.two]\nb=['x']", "").unwrap();
        assert!(map.conflicts.is_empty());
    }
    #[test]
    fn issues_have_typed_context() {
        let map = resolve(DEFAULTS, "[keybindings.ins]\nconfirm_yes=['q']\ntoggle_buffer_list=['q']\nunknown=['q']\nsave=['notakey']\n[keybindings.unknown]\nsave=['q']").unwrap();
        assert_eq!(map.issues.len(), 5);
        for (mode, action, kind, works_in, detail) in [
            ("ins", Some("confirm_yes"), KeybindingIssueKind::WrongSection, vec!["confirm".to_string()], None),
            ("ins", Some("toggle_buffer_list"), KeybindingIssueKind::NotInGui, vec![], None),
            ("ins", Some("unknown"), KeybindingIssueKind::UnknownAction, vec![], None),
            ("ins", Some("save"), KeybindingIssueKind::InvalidKey, vec![], Some(parse_binding("notakey").unwrap_err())),
            ("unknown", None, KeybindingIssueKind::UnknownMode, vec![], None),
        ] {
            assert!(map.issues.contains(&KeybindingIssue {
                mode: mode.to_string(),
                action: action.map(str::to_string),
                kind,
                works_in,
                detail,
            }));
        }
    }
    #[test]
    fn binding_sources_follow_the_winning_layer() {
        let helix = resolve(DEFAULTS, &mode("helix")).unwrap();
        for (mode, action, source) in [
            ("global", "next_buffer", KeybindingSource::Preset),
            ("tauri", "refresh", KeybindingSource::DefaultConfig),
            ("company_completion", "select", KeybindingSource::Builtin),
            ("nor", "move_down", KeybindingSource::Preset),
            ("general", "exit", KeybindingSource::Preset),
            ("command", "select", KeybindingSource::Preset),
        ] {
            assert_eq!(helix.modes[mode].iter().find(|binding| binding.action == action).unwrap().source, source, "{mode}.{action}");
        }
        let vscode = resolve(DEFAULTS, &mode("vscode")).unwrap();
        assert_eq!(vscode.modes.values().flatten().find(|binding| binding.action == "picker_toggle").unwrap().source, KeybindingSource::GuiPreset);
        let user = resolve(DEFAULTS, "[keybindings]\nnext_buffer=[]\n[keybindings.company_completion]\nselect=['ctrl+y']").unwrap();
        assert_eq!(user.modes["global"].iter().find(|binding| binding.action == "next_buffer").unwrap().source, KeybindingSource::User);
        assert_eq!(user.modes["company_completion"].iter().find(|binding| binding.action == "select").unwrap().source, KeybindingSource::User);
    }
    #[test]
    fn report_serializes_the_json_contract() {
        for (source, name) in [
            (KeybindingSource::Builtin, "builtin"),
            (KeybindingSource::DefaultConfig, "default_config"),
            (KeybindingSource::Preset, "preset"),
            (KeybindingSource::GuiPreset, "gui_preset"),
            (KeybindingSource::User, "user"),
        ] {
            assert_eq!(serde_json::to_value(source).unwrap(), name);
        }
        for (kind, name) in [
            (KeybindingIssueKind::UnknownMode, "unknown_mode"),
            (KeybindingIssueKind::UnknownAction, "unknown_action"),
            (KeybindingIssueKind::NotInGui, "not_in_gui"),
            (KeybindingIssueKind::WrongSection, "wrong_section"),
            (KeybindingIssueKind::InvalidKey, "invalid_key"),
        ] {
            assert_eq!(serde_json::to_value(kind).unwrap(), name);
        }
        let map = resolve(DEFAULTS, "[keybindings.unknown]\nsave=['q']").unwrap();
        let json = serde_json::to_value(&map).unwrap();
        assert_eq!(json["issues"], serde_json::json!([{
            "mode": "unknown", "action": null, "kind": "unknown_mode", "works_in": [], "detail": null
        }]));
        assert!(json["unavailable"].as_array().unwrap().contains(&serde_json::json!({ "action": "toggle_buffer_list", "reason": "missing" })));
        assert!(json["unavailable"].as_array().unwrap().contains(&serde_json::json!({ "action": "nav_down", "reason": "native" })));
        let binding = json["modes"]["company_completion"].as_array().unwrap().iter().find(|binding| binding["action"] == "select").unwrap();
        assert_eq!(binding["source"], "builtin");
        assert_eq!(binding.as_object().unwrap().len(), 3);
    }
    #[test]
    fn unavailable_functions_are_sorted_and_unique() {
        let map = resolve(DEFAULTS, "").unwrap();
        assert!(map.unavailable.contains(&UnavailableKeybinding { action: "toggle_buffer_list".to_string(), reason: UnavailableReason::Missing }));
        assert!(map.unavailable.contains(&UnavailableKeybinding { action: "nav_down".to_string(), reason: UnavailableReason::Native }));
        assert!(!map.unavailable.iter().any(|binding| binding.action == "save"));
        assert!(map.unavailable.windows(2).all(|pair| pair[0].action < pair[1].action));
    }
    #[test]
    fn presets_and_errors() {
        assert_ne!(
            sequences(&resolve(DEFAULTS, "").unwrap(), "move_down"),
            sequences(&resolve(DEFAULTS, &mode("emacs")).unwrap(), "move_down")
        );
        assert_eq!(Preset::Default.source(), Preset::Vim.source());
        assert_eq!(
            resolve(DEFAULTS, "").unwrap().modes,
            resolve(DEFAULTS, &mode("vim")).unwrap().modes
        );
        assert!(resolve(DEFAULTS, "[editor]\nkeybinding_mode='unknown'").is_err());
        assert_eq!(resolve(DEFAULTS, "[keybindings]\nsave=['ctrl+shft+x']").unwrap().issues.len(), 1);
        assert_eq!(resolve(DEFAULTS, "[keybindings]\nsave=['notakey']").unwrap().issues.len(), 1);
    }
    #[test]
    fn identical_and_prefix_conflicts() {
        let map = resolve("[keybindings]\nrefresh=['g']\nsave=['g+d']\ntoggle_grid_view=['g']", "").unwrap();
        for pair in [("refresh", "save"), ("refresh", "toggle_grid_view"), ("save", "toggle_grid_view")] {
            assert!(
                map.conflicts
                    .iter()
                    .any(|c| c.first_action == pair.0 && c.second_action == pair.1)
            );
        }
    }
}

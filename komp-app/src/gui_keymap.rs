//! GUI command keymap resolution, independent of the terminal input engine.
use crate::keybindings::AppKeybindings;
use serde::{Deserialize, Serialize};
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

    /// Helix is what `client/default_config.toml` is written for, so it needs no preset here.
    fn navigation(self) -> Option<BuiltinNavigationPreset> {
        match self {
            Self::Default | Self::Vim => Some(BuiltinNavigationPreset::Vim),
            Self::Helix => None,
            Self::Emacs => Some(BuiltinNavigationPreset::Emacs),
            Self::Vscode => Some(BuiltinNavigationPreset::Vscode),
        }
    }

    /// Unlike navigation, helix reads its prompt keys from the preset too: the client does the same.
    fn prompt(self) -> BuiltinNavigationPreset {
        match self {
            Self::Default | Self::Vim => BuiltinNavigationPreset::Vim,
            Self::Helix => BuiltinNavigationPreset::Helix,
            Self::Emacs => BuiltinNavigationPreset::Emacs,
            Self::Vscode => BuiltinNavigationPreset::Vscode,
        }
    }

    fn table(self) -> Option<&'static str> {
        match self {
            Self::Default | Self::Vim => Some("vim"),
            Self::Helix => None,
            Self::Emacs => Some("emacs"),
            Self::Vscode => Some("vscode"),
        }
    }
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Step {
    pub key: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

/// What the tui-canvas `[nor]` presets offer that means something on a record page.
/// Word and text motions stay out: the GUI's inputs do their own editing.
const CANVAS_ACTIONS: &[&str] = &[
    "enter_edit_mode_before",
    "enter_edit_mode_after",
    "enter_edit_mode_line_start",
    "enter_edit_mode_line_end",
    "move_up",
    "move_down",
    "move_first_line",
    "move_last_line",
    "next_field",
    "prev_field",
];

/// The GUI's lists, tabs and forms handle these keys natively, so they are not commands.
const WIDGET_ACTIONS: &[&str] = &[
    "nav_up",
    "nav_down",
    "nav_left",
    "nav_right",
    "move_next",
    "move_previous",
    "select",
];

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

/// tui-canvas writes `G` for shift+g and `gg` for g then g, which the binding parser reads
/// differently or not at all.
fn canvas_key(key: &str) -> String {
    let letters = !key.is_empty() && key.chars().all(|c| c.is_ascii_alphabetic());
    if letters && key.len() == 1 && key.chars().all(|c| c.is_ascii_uppercase()) {
        format!("shift+{key}")
    } else if letters && parse_key_sequence(key).is_err() {
        key.chars().map(String::from).collect::<Vec<_>>().join(" ")
    } else {
        key.to_string()
    }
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
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Conflict {
    pub key: String,
    pub first_action: String,
    pub second_action: String,
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Keymap {
    pub preset: Preset,
    pub show_key_hints: bool,
    pub bindings: Vec<Binding>,
    /// Keys for moving inside a list with a text input, like the command palette.
    pub prompt: Vec<Binding>,
    pub conflicts: Vec<Conflict>,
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
    target: &mut BTreeMap<String, Vec<Vec<Step>>>,
    actions: &std::collections::HashMap<String, Vec<String>>,
) -> Result<(), String> {
    for (action, keys) in actions {
        let sequences = target.entry(action.clone()).or_default();
        for key in keys {
            let sequence = parse_binding(key).map_err(|error| format!("{action}: {error}"))?;
            if !sequences.contains(&sequence) {
                sequences.push(sequence);
            }
        }
    }
    Ok(())
}

fn layer(
    target: &mut BTreeMap<String, Vec<Vec<Step>>>,
    keybindings: &AppKeybindings,
) -> Result<(), String> {
    let mut actions = BTreeMap::new();
    add_actions(&mut actions, &keybindings.global)?;
    for section in ["global", "general", "common", "nor", "tauri"] {
        if let Some(bindings) = keybindings.modes.get(section) {
            add_actions(&mut actions, bindings)?;
        }
    }
    target.extend(actions);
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

fn layer_navigation(
    target: &mut BTreeMap<String, Vec<Vec<Step>>>,
    preset: BuiltinNavigationPreset,
) -> Result<(), String> {
    let preset = preset
        .preset()
        .map_err(|error| format!("Invalid navigation preset: {error}"))?;
    let mut actions = BTreeMap::new();
    let sections = preset
        .sections()
        .iter()
        .filter(|section| matches!(section.name.as_str(), "general" | "navigation"));
    for binding in sections.flat_map(|section| &section.bindings) {
        if let Some(action) = client_action(binding.action) {
            let keys = [(action.to_string(), binding.keys.clone())].into_iter().collect();
            add_actions(&mut actions, &keys)?;
        }
    }
    target.extend(actions);
    Ok(())
}

/// The client's names for the prompt actions, in the sections where it lets users remap them.
const CLIENT_PROMPT_SECTIONS: &[&str] = &["command", "palette", "picker"];
const CLIENT_PROMPT_ACTIONS: &[(&str, &str)] = &[
    ("move_next", "move_next"),
    ("nav_down", "move_next"),
    ("move_previous", "move_previous"),
    ("nav_up", "move_previous"),
    ("command_autocomplete", "completion_next"),
    ("command_autocomplete_previous", "completion_previous"),
    ("select", "select"),
    ("exit", "exit"),
];

fn prompt_bindings(
    preset: BuiltinNavigationPreset,
    client: &AppKeybindings,
    user: &AppKeybindings,
) -> Result<Vec<Binding>, String> {
    let document: toml::Value =
        toml::from_str(preset.toml()).map_err(|e| format!("Invalid bundled preset: {e}"))?;
    let keys: HashMap<String, Vec<String>> = document
        .get("prompt")
        .cloned()
        .ok_or_else(|| format!("Preset {preset} has no [prompt] section"))?
        .try_into()
        .map_err(|e| format!("Invalid prompt keys: {e}"))?;
    let mut actions = BTreeMap::new();
    add_actions(&mut actions, &keys)?;
    let mut chosen = BTreeMap::new();
    for section in CLIENT_PROMPT_SECTIONS {
        let Some(bindings) = user.modes.get(*section) else {
            continue;
        };
        let shipped = client.modes.get(*section);
        for (name, action) in CLIENT_PROMPT_ACTIONS {
            let Some(keys) = bindings.get(*name) else {
                continue;
            };
            // A copy of the client's keys is not a choice, same as in `resolve`.
            if shipped.and_then(|section| section.get(*name)) != Some(keys) {
                add_actions(
                    &mut chosen,
                    &[(action.to_string(), keys.clone())].into_iter().collect(),
                )?;
            }
        }
    }
    actions.extend(chosen);
    Ok(actions
        .into_iter()
        .map(|(action, sequences)| Binding { action, sequences })
        .collect())
}

fn gui_preset_keys() -> Result<HashMap<String, AppKeybindings>, String> {
    toml::from_str(include_str!("gui_preset_keys.toml"))
        .map_err(|error| format!("Invalid gui_preset_keys.toml: {error}"))
}

/// Resolve the client's keys, then the preset's, then the user's on top of them.
pub fn resolve(client_defaults: &str, user: &str) -> Result<Keymap, String> {
    let defaults = parse(client_defaults)?;
    let user = parse(user)?;
    let preset = user.editor.keybinding_mode.unwrap_or(Preset::Vscode);
    let preset_doc: toml::Value =
        toml::from_str(preset.source()).map_err(|e| format!("Invalid bundled preset: {e}"))?;
    let mut actions = BTreeMap::new();
    for action in CANVAS_ACTIONS {
        let Some(keys) = preset_doc["nor"].get(action) else {
            continue;
        };
        let keys: Vec<String> = keys
            .clone()
            .try_into()
            .map_err(|e| format!("Invalid preset action: {e}"))?;
        let keys = keys.iter().map(|key| canvas_key(key)).collect();
        add_actions(
            &mut actions,
            &[(action.to_string(), keys)].into_iter().collect(),
        )?;
    }
    let mut gui_keys = gui_preset_keys()?;
    let mut client = BTreeMap::new();
    layer(&mut client, &defaults.keybindings)?;
    actions.extend(client.clone());
    if let Some(navigation) = preset.navigation() {
        layer_navigation(&mut actions, navigation)?;
    }
    if let Some(keys) = preset.table().and_then(|table| gui_keys.remove(table)) {
        layer(&mut actions, &keys)?;
    }
    // config.toml starts as a copy of the client's keys. Those are not choices,
    // so they must not pin the helix keys under another preset.
    let mut chosen = BTreeMap::new();
    layer(&mut chosen, &user.keybindings)?;
    chosen.retain(|action, keys| client.get(action) != Some(keys));
    actions.extend(chosen);
    let bindings: Vec<_> = actions
        .into_iter()
        .filter(|(action, _)| !WIDGET_ACTIONS.contains(&action.as_str()))
        .map(|(action, sequences)| Binding { action, sequences })
        .collect();
    let mut conflicts = Vec::new();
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
    Ok(Keymap {
        preset,
        show_key_hints: user.key_menu.show_keybindings.unwrap_or(true),
        bindings,
        prompt: prompt_bindings(preset.prompt(), &defaults.keybindings, &user.keybindings)?,
        conflicts,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    const CLIENT: &str = include_str!("../../client/default_config.toml");
    fn sequences(map: &Keymap, action: &str) -> Vec<Vec<Step>> {
        map.bindings
            .iter()
            .find(|b| b.action == action)
            .unwrap()
            .sequences
            .clone()
    }
    fn mode(preset: &str) -> String {
        format!("[editor]\nkeybinding_mode = \"{preset}\"\n")
    }
    #[test]
    fn shipped_keymap_has_no_conflicts_in_any_preset() {
        for preset in ["default", "vim", "helix", "emacs", "vscode"] {
            let map = resolve(CLIENT, &mode(preset)).unwrap();
            assert_eq!(map.conflicts, Vec::new(), "{preset}");
            assert!(map.bindings.iter().all(|b| b.action != "nav_down"));
        }
    }
    #[test]
    fn shipped_keys_parse() {
        let client = parse(CLIENT).unwrap().keybindings;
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
        let client = resolve(CLIENT, &mode("helix")).unwrap();
        let known = |action: &str| client.bindings.iter().any(|b| b.action == action);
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
        let config = parse(CLIENT).unwrap().keybindings;
        let map = resolve(CLIENT, &mode("helix")).unwrap();
        for (action, keys) in &config.global {
            let keys: Vec<_> = keys.iter().map(|k| parse_binding(k).unwrap()).collect();
            assert_eq!(sequences(&map, action), keys, "{action}");
        }
    }
    #[test]
    fn keys_follow_the_preset() {
        let key = |preset: &str, action: &str| sequences(&resolve(CLIENT, &mode(preset)).unwrap(), action);
        for (preset, action, keys) in [
            ("vscode", "picker_toggle", "ctrl+f"),
            ("helix", "picker_toggle", "space+f"),
            ("emacs", "picker_toggle", "ctrl+x ctrl+f"),
            // These come from the tui-pages presets.
            ("vscode", "next_buffer", "ctrl+pagedown"),
            ("vim", "next_buffer", "]"),
            ("emacs", "focus_next_pane", "ctrl+x o"),
            ("helix", "next_buffer", "space+b+n"),
            // These come from the tui-canvas presets.
            ("vim", "move_first_line", "g g"),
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
        let map = |preset: &str| resolve(CLIENT, &mode(preset)).unwrap();
        assert_eq!(
            sequences(&map("emacs"), "exit"),
            vec![parse_binding("esc").unwrap(), parse_binding("ctrl+g").unwrap()]
        );
        for preset in ["vim", "helix", "emacs", "vscode"] {
            let map = map(preset);
            assert!(!map.bindings.iter().any(|b| b.action.starts_with("move_word")), "{preset}");
            assert!(!map.bindings.iter().any(|b| b.action == "delete_selection"), "{preset}");
        }
        // Emacs has no such keys in its preset, so there is nothing to bind.
        assert!(!map("emacs").bindings.iter().any(|b| b.action == "move_first_line"));
    }
    #[test]
    fn prompt_keys_remap_like_the_client() {
        let keys = |user: &str, action: &str| {
            resolve(CLIENT, user)
                .unwrap()
                .prompt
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
        assert_eq!(keys(&user, "completion_next"), vec![one("ctrl+y")]);
        assert_eq!(keys(&user, "move_previous"), vec![one("ctrl+k")]);
        assert_eq!(keys(&user, "select"), vec![one("enter")]);
        // The client's own picker keys, copied into config.toml, don't replace the preset's.
        let copied = format!(
            "{}\n[keybindings.picker]\nnav_down = [\"Down\", \"ctrl+n\"]\n",
            mode("vscode")
        );
        assert_eq!(keys(&copied, "move_next"), vec![one("down")]);
    }
    #[test]
    fn prompt_keys_come_from_the_preset() {
        let keys = |preset: &str, action: &str| {
            resolve(CLIENT, &mode(preset))
                .unwrap()
                .prompt
                .into_iter()
                .find(|binding| binding.action == action)
                .unwrap()
                .sequences
        };
        let one = |key: &str| parse_binding(key).unwrap();
        for preset in ["default", "vim", "helix", "emacs", "vscode"] {
            let mut actions: Vec<_> = resolve(CLIENT, &mode(preset))
                .unwrap()
                .prompt
                .into_iter()
                .map(|binding| binding.action)
                .collect();
            actions.sort();
            assert_eq!(
                actions,
                [
                    "completion_next",
                    "completion_previous",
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
        let map = resolve(CLIENT, &user).unwrap();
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
    fn a_seeded_copy_of_the_client_keys_does_not_pin_them() {
        let seeded = CLIENT.replace("keybinding_mode = \"helix\"", "keybinding_mode = \"vscode\"");
        let map = resolve(CLIENT, &seeded).unwrap();
        assert_eq!(map.preset, Preset::Vscode);
        assert_eq!(
            sequences(&map, "picker_toggle"),
            vec![parse_binding("ctrl+f").unwrap()]
        );
        let edited = seeded.replace("picker_toggle = [\"space+f\"]", "picker_toggle = [\"ctrl+o\"]");
        assert_eq!(
            sequences(&resolve(CLIENT, &edited).unwrap(), "picker_toggle"),
            vec![parse_binding("ctrl+o").unwrap()]
        );
    }
    #[test]
    fn canonical_steps() {
        for (text, keys) in [
            ("space+b+p", vec!["space", "b", "p"]),
            ("ctrl+shift+s", vec!["s"]),
            ("g+d", vec!["g", "d"]),
            ("Shift+Tab", vec!["tab"]),
            ("shift+g", vec!["G"]),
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
        for text in ["shift+g", ":", "space+?"] {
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
    fn layers_union_unbind_and_filter() {
        let defaults = "[keybindings.tauri]\nnew_entry=['x']\n[editor]\nkeybinding_mode='emacs'";
        let user = "[keybindings]\nnew_entry=['z']\n[keybindings.common]\nnew_entry=['z','y']\n[keybindings.tauri]\nrefresh=[]\n[keybindings.ignored]\nignored_action=['q']\n[key_menu]\nshow_keybindings=false";
        let map = resolve(defaults, user).unwrap();
        assert_eq!(
            sequences(&map, "new_entry"),
            vec![parse_binding("z").unwrap(), parse_binding("y").unwrap()]
        );
        assert!(sequences(&map, "refresh").is_empty());
        assert!(!map.bindings.iter().any(|b| b.action.contains("ignored")));
        assert!(!map.show_key_hints);
        assert_eq!(resolve(defaults, "").unwrap().preset, Preset::Vscode);
    }
    #[test]
    fn presets_and_errors() {
        assert_ne!(
            sequences(&resolve(CLIENT, "").unwrap(), "move_down"),
            sequences(&resolve(CLIENT, &mode("emacs")).unwrap(), "move_down")
        );
        assert_eq!(Preset::Default.source(), Preset::Vim.source());
        assert_eq!(
            resolve(CLIENT, "").unwrap().bindings,
            resolve(CLIENT, &mode("vscode")).unwrap().bindings
        );
        assert!(resolve(CLIENT, "[editor]\nkeybinding_mode='unknown'").is_err());
        assert!(resolve(CLIENT, "[keybindings]\nsave=['ctrl+shft+x']").is_err());
        assert!(resolve(CLIENT, "[keybindings]\nsave=['notakey']").is_err());
    }
    #[test]
    fn identical_and_prefix_conflicts() {
        let map = resolve("", "[keybindings]\na=['g']\nb=['g+d']\nc=['g']").unwrap();
        for pair in [("a", "b"), ("a", "c"), ("b", "c")] {
            assert!(
                map.conflicts
                    .iter()
                    .any(|c| c.first_action == pair.0 && c.second_action == pair.1)
            );
        }
    }
}

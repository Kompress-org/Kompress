//! GUI command keymap resolution, independent of the terminal input engine.
use serde::{Deserialize, Serialize};
use std::collections::BTreeMap;
use std::str::FromStr;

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
}

#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct Step {
    pub key: String,
    pub ctrl: bool,
    pub alt: bool,
    pub shift: bool,
    pub meta: bool,
}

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

fn modifier(value: &str) -> bool {
    matches!(
        value.to_ascii_lowercase().as_str(),
        "ctrl" | "control" | "c" | "alt" | "m" | "shift" | "s" | "meta" | "cmd" | "super"
    )
}

fn chord(token: &str) -> Result<Step, String> {
    let mut step = Step {
        key: String::new(),
        ctrl: false,
        alt: false,
        shift: false,
        meta: false,
    };
    let mut key = token;
    while let Some((prefix, rest)) = key.split_once('+') {
        match prefix.to_ascii_lowercase().as_str() {
            "ctrl" | "control" | "c" => step.ctrl = true,
            "alt" | "m" => step.alt = true,
            "shift" | "s" => step.shift = true,
            "meta" | "cmd" | "super" => step.meta = true,
            _ => break,
        }
        key = rest;
    }
    // Same aliases as the TUI's parser, so a config valid there is valid here.
    let lower = match key.to_ascii_lowercase().as_str() {
        "return" => "enter".to_string(),
        "escape" => "esc".to_string(),
        "bs" => "backspace".to_string(),
        "del" => "delete".to_string(),
        "ins" => "insert".to_string(),
        "page_up" => "pageup".to_string(),
        "page_down" => "pagedown".to_string(),
        "backtab" => {
            step.shift = true;
            "tab".to_string()
        }
        other => other.to_string(),
    };
    let named = matches!(
        lower.as_str(),
        "esc"
            | "up"
            | "down"
            | "left"
            | "right"
            | "tab"
            | "enter"
            | "space"
            | "backspace"
            | "delete"
            | "insert"
            | "home"
            | "end"
            | "pageup"
            | "pagedown"
    ) || lower.len() > 1
        && lower
            .strip_prefix('f')
            .is_some_and(|number| number.parse::<u8>().is_ok());
    if named {
        step.key = lower;
    } else if key.chars().count() == 1 {
        if step.ctrl || step.alt || step.meta {
            step.key = lower;
        } else {
            step.key = if step.shift {
                key.to_uppercase()
            } else {
                key.to_string()
            };
            step.shift = false;
        }
    } else {
        return Err(format!("Invalid key binding token {token:?}"));
    }
    Ok(step)
}

/// Parse plus-separated sequences, modifier chords, and compact character sequences.
pub fn parse_binding(binding: &str) -> Result<Vec<Step>, String> {
    let mut steps = Vec::new();
    for token in binding.split_whitespace() {
        let parts: Vec<_> = token.split('+').collect();
        if parts.len() > 1 {
            if parts[..parts.len() - 1].iter().all(|part| modifier(part)) {
                steps.push(chord(token)?);
            } else {
                for part in parts {
                    steps.push(chord(part)?);
                }
            }
        } else if let Ok(step) = chord(token) {
            steps.push(step);
        } else if token.chars().all(|c| c.is_ascii_alphabetic()) && token.chars().count() == 2 {
            for c in token.chars() {
                steps.push(chord(&c.to_string())?);
            }
        } else {
            return Err(format!("Invalid key binding {binding:?}"));
        }
    }
    if steps.is_empty() {
        return Err("Empty key binding".into());
    }
    Ok(steps)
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
    pub conflicts: Vec<Conflict>,
}

#[derive(Deserialize, Default)]
struct Config {
    #[serde(default)]
    editor: Editor,
    #[serde(default)]
    key_menu: KeyMenu,
    #[serde(default)]
    keybindings: crate::keybindings::AppKeybindings,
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

fn layer(target: &mut BTreeMap<String, Vec<Vec<Step>>>, config: &Config) -> Result<(), String> {
    let mut actions = BTreeMap::new();
    add_actions(&mut actions, &config.keybindings.global)?;
    for section in ["global", "general", "common", "nor", "tauri"] {
        if let Some(bindings) = config.keybindings.modes.get(section) {
            add_actions(&mut actions, bindings)?;
        }
    }
    target.extend(actions);
    Ok(())
}

/// Resolve preset, bundled client, and user layers in that order.
pub fn resolve(client_defaults: &str, user: &str) -> Result<Keymap, String> {
    let defaults = parse(client_defaults)?;
    let user = parse(user)?;
    let preset = user.editor.keybinding_mode.unwrap_or(Preset::Vscode);
    let preset_doc: toml::Value =
        toml::from_str(preset.source()).map_err(|e| format!("Invalid bundled preset: {e}"))?;
    let mut actions = BTreeMap::new();
    for action in ["enter_edit_mode_before", "move_up", "move_down"] {
        let keys: Vec<String> = preset_doc["nor"][action]
            .clone()
            .try_into()
            .map_err(|e| format!("Invalid preset action: {e}"))?;
        add_actions(
            &mut actions,
            &[(action.to_string(), keys)].into_iter().collect(),
        )?;
    }
    layer(&mut actions, &defaults)?;
    layer(&mut actions, &user)?;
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
        show_key_hints: user
            .key_menu
            .show_keybindings
            .or(defaults.key_menu.show_keybindings)
            .unwrap_or(true),
        bindings,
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
    #[test]
    fn shipped_keymap_has_no_conflicts_in_any_preset() {
        for preset in ["default", "vim", "helix", "emacs", "vscode"] {
            let user = format!("[editor]\nkeybinding_mode = \"{preset}\"\n");
            let map = resolve(CLIENT, &user).unwrap();
            assert_eq!(map.conflicts, Vec::new(), "{preset}");
            assert!(map.bindings.iter().all(|b| b.action != "nav_down"));
        }
    }
    #[test]
    fn shipped_keys_parse() {
        let config = parse(CLIENT).unwrap();
        for keys in config
            .keybindings
            .global
            .values()
            .chain(config.keybindings.modes.values().flat_map(|m| m.values()))
        {
            for key in keys {
                parse_binding(key).unwrap();
            }
        }
    }
    #[test]
    fn canonical_steps() {
        for (text, keys) in [
            ("space+b+p", vec!["space", "b", "p"]),
            ("ctrl+shift+s", vec!["s"]),
            ("g+d", vec!["g", "d"]),
            ("Shift+Tab", vec!["tab"]),
            ("G", vec!["G"]),
            (":", vec![":"]),
            ("space+?", vec!["space", "?"]),
            ("ctrl+;", vec![";"]),
            ("Up", vec!["up"]),
            ("esc", vec!["esc"]),
            ("gg", vec!["g", "g"]),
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
        assert_eq!(
            parse_binding("G").unwrap(),
            parse_binding("shift+g").unwrap()
        );
        assert!(parse_binding("Shift+Tab").unwrap()[0].shift);
        let modified = &parse_binding("ctrl+shift+s").unwrap()[0];
        assert!(modified.ctrl && modified.shift && !modified.alt && !modified.meta);
        for text in ["G", ":", "space+?"] {
            assert!(parse_binding(text).unwrap().iter().all(|s| !s.shift));
        }
        assert!(parse_binding("ctrl+;").unwrap()[0].ctrl);
        assert!(parse_binding("meta+k").unwrap()[0].meta);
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
        let user = "[keybindings]\nnew_entry=['z']\n[keybindings.common]\nnew_entry=['z','y']\n[keybindings.tauri]\nrefresh=[]\n[keybindings.picker]\nignored=['x']\n[keybindings.ins]\nalso_ignored=['x']\n[key_menu]\nshow_keybindings=false";
        let map = resolve(defaults, user).unwrap();
        assert_eq!(
            sequences(&map, "new_entry"),
            vec![parse_binding("z").unwrap(), parse_binding("y").unwrap()]
        );
        assert!(sequences(&map, "refresh").is_empty());
        assert!(!map.bindings.iter().any(|b| b.action.contains("ignored")));
        assert!(!map.show_key_hints);
        assert_eq!(resolve(defaults, "").unwrap().preset, Preset::Vscode);
        assert_eq!(
            sequences(&resolve(defaults, "").unwrap(), "new_entry"),
            vec![parse_binding("x").unwrap()]
        );
        assert_eq!(
            sequences(&resolve(CLIENT, "").unwrap(), "new_entry"),
            vec![parse_binding("n").unwrap()]
        );
    }
    #[test]
    fn presets_and_errors() {
        assert_ne!(
            sequences(&resolve(CLIENT, "").unwrap(), "move_down"),
            sequences(
                &resolve("", "[editor]\nkeybinding_mode='emacs'").unwrap(),
                "move_down"
            )
        );
        assert_eq!(Preset::Default.source(), Preset::Vim.source());
        assert_eq!(
            resolve("", "").unwrap().bindings,
            resolve("", "[editor]\nkeybinding_mode='vscode'")
                .unwrap()
                .bindings
        );
        assert!(resolve("", "[editor]\nkeybinding_mode='unknown'").is_err());
        assert!(resolve("", "[keybindings]\nsave=['ctrl+shft+x']").is_err());
        assert!(resolve("", "[keybindings]\nsave=['notakey']").is_err());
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

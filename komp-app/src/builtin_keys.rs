//! Plain application bindings shared by the terminal and GUI frontends.
use std::collections::BTreeMap;

pub const COMPANY_COMPLETION: &str = "company_completion";
pub const COMPANY_COMPLETION_END: &str = "company_completion_end";
pub const FORM_SEARCH: &str = "form_search";
pub const INTRO: &str = "intro";
pub const GLOBAL: &str = "global";
pub const GENERAL: &str = "general";
pub const COMMAND: &str = "command";
pub const PALETTE: &str = "palette";
pub const PICKER: &str = "picker";
pub const CARRY: &str = "carry";

pub type BuiltinKeys = BTreeMap<String, BTreeMap<String, Vec<String>>>;

pub fn load() -> Result<BuiltinKeys, String> {
    let modes: BuiltinKeys = toml::from_str(include_str!("builtin_keys.toml"))
        .map_err(|error| format!("Invalid bundled built-in keys: {error}"))?;
    for (mode, actions) in &modes {
        for (action, keys) in actions {
            for key in keys {
                tui_pages::parse_key_sequence(key)
                    .map_err(|error| format!("Invalid built-in {mode}.{action}: {error}"))?;
            }
        }
    }
    Ok(modes)
}

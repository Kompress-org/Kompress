// src/client/config.rs
use serde::Deserialize;
use std::collections::HashMap;
use crossterm::event::{KeyCode, KeyModifiers};

#[derive(Debug, Deserialize)]
pub struct Config {
    pub keybindings: HashMap<String, Vec<String>>,
}

impl Config {
    pub fn load() -> Result<Self, Box<dyn std::error::Error>> {
        let config_str = std::fs::read_to_string("config.toml")?;
        let config: Config = toml::from_str(&config_str)?;
        Ok(config)
    }

    pub fn get_action_for_key(&self, key: KeyCode, modifiers: KeyModifiers) -> Option<&str> {
        for (action, bindings) in &self.keybindings {
            for binding in bindings {
                if Self::matches_keybinding(binding, key, modifiers) {
                    return Some(action);
                }
            }
        }
        None
    }

    fn matches_keybinding(binding: &str, key: KeyCode, modifiers: KeyModifiers) -> bool {
        let parts: Vec<&str> = binding.split('+').collect();
        let mut expected_modifiers = KeyModifiers::empty();
        let mut expected_key = None;

        for part in parts {
            match part.to_lowercase().as_str() {
                "ctrl" => expected_modifiers |= KeyModifiers::CONTROL,
                "shift" => expected_modifiers |= KeyModifiers::SHIFT,
                "alt" => expected_modifiers |= KeyModifiers::ALT,
                _ => {
                    expected_key = match part.to_lowercase().as_str() {
                        "s" => Some(KeyCode::Char('s')),
                        "q" => Some(KeyCode::Char('q')),
                        "w" => Some(KeyCode::Char('w')),
                        ":" => Some(KeyCode::Char(':')),
                        _ => None,
                    };
                }
            }
        }

        modifiers == expected_modifiers && Some(key) == expected_key
    }
}

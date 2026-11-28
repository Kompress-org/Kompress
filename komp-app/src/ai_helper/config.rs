//! Which AI provider the in-app helper talks to. API keys never live here: see `secrets`.
use serde::{Deserialize, Serialize};
use std::fmt;
use std::str::FromStr;

#[derive(Copy, Clone, Debug, Default, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum AiProviderKind {
    #[default]
    OpenAi,
    Anthropic,
    Gemini,
    OpenRouter,
    Ollama,
    LmStudio,
    CustomOpenAi,
}

impl AiProviderKind {
    pub const ALL: [Self; 7] = [
        Self::OpenAi,
        Self::Anthropic,
        Self::Gemini,
        Self::OpenRouter,
        Self::Ollama,
        Self::LmStudio,
        Self::CustomOpenAi,
    ];

    /// Same spelling as serde uses.
    pub const fn as_str(&self) -> &'static str {
        match self {
            Self::OpenAi => "open_ai",
            Self::Anthropic => "anthropic",
            Self::Gemini => "gemini",
            Self::OpenRouter => "open_router",
            Self::Ollama => "ollama",
            Self::LmStudio => "lm_studio",
            Self::CustomOpenAi => "custom_open_ai",
        }
    }
}

impl fmt::Display for AiProviderKind {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.as_str())
    }
}

impl FromStr for AiProviderKind {
    type Err = String;

    fn from_str(value: &str) -> Result<Self, Self::Err> {
        Self::ALL
            .into_iter()
            .find(|kind| kind.as_str() == value)
            .ok_or_else(|| "Unknown AI provider".to_string())
    }
}

/// How requests to a provider are shaped on the wire.
#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum WireProtocol {
    OpenAiCompatible,
    AnthropicMessages,
    GeminiNative,
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AiProviderPreset {
    pub kind: AiProviderKind,
    pub label: &'static str,
    pub wire_protocol: WireProtocol,
    pub default_base_url: &'static str,
    pub default_model: &'static str,
    pub requires_api_key: bool,
    pub supports_model_listing: bool,
}

pub fn presets() -> Vec<AiProviderPreset> {
    AiProviderKind::ALL.into_iter().map(preset_for).collect()
}

pub fn preset_for(kind: AiProviderKind) -> AiProviderPreset {
    let preset = |label, wire_protocol, default_base_url, default_model, requires_api_key| {
        AiProviderPreset {
            kind,
            label,
            wire_protocol,
            default_base_url,
            default_model,
            requires_api_key,
            supports_model_listing: true,
        }
    };
    match kind {
        AiProviderKind::OpenAi => preset(
            "OpenAI",
            WireProtocol::OpenAiCompatible,
            "https://api.openai.com/v1",
            "gpt-4o-mini",
            true,
        ),
        AiProviderKind::Anthropic => preset(
            "Anthropic (Claude)",
            WireProtocol::AnthropicMessages,
            "https://api.anthropic.com/v1",
            "claude-sonnet-4-5",
            true,
        ),
        AiProviderKind::Gemini => preset(
            "Google Gemini",
            WireProtocol::GeminiNative,
            "https://generativelanguage.googleapis.com/v1beta",
            "gemini-2.5-flash",
            true,
        ),
        AiProviderKind::OpenRouter => preset(
            "OpenRouter",
            WireProtocol::OpenAiCompatible,
            "https://openrouter.ai/api/v1",
            "openai/gpt-4o-mini",
            true,
        ),
        AiProviderKind::Ollama => preset(
            "Ollama (Local)",
            WireProtocol::OpenAiCompatible,
            "http://localhost:11434/v1",
            "llama3.2",
            false,
        ),
        AiProviderKind::LmStudio => preset(
            "LM Studio (Local)",
            WireProtocol::OpenAiCompatible,
            "http://localhost:1234/v1",
            "local-model",
            false,
        ),
        AiProviderKind::CustomOpenAi => preset(
            "Custom (OpenAI-compatible)",
            WireProtocol::OpenAiCompatible,
            "",
            "",
            false,
        ),
    }
}

fn default_max_tool_rounds() -> u8 {
    6
}

#[derive(Serialize, Deserialize, Clone, Debug, PartialEq, Eq)]
pub struct AiHelperConfig {
    #[serde(default)]
    pub enabled: bool,
    #[serde(default)]
    pub provider: AiProviderKind,
    #[serde(default)]
    pub base_url: String,
    #[serde(default)]
    pub model: String,
    #[serde(default)]
    pub include_admin_tools: bool,
    #[serde(default = "default_max_tool_rounds")]
    pub max_tool_rounds: u8,
}

impl Default for AiHelperConfig {
    fn default() -> Self {
        Self {
            enabled: false,
            provider: AiProviderKind::default(),
            base_url: String::new(),
            model: String::new(),
            include_admin_tools: false,
            max_tool_rounds: default_max_tool_rounds(),
        }
    }
}

#[derive(Deserialize)]
struct Settings {
    #[serde(default)]
    ai_helper: Option<AiHelperConfig>,
}

impl AiHelperConfig {
    pub fn preset(&self) -> AiProviderPreset {
        preset_for(self.provider)
    }

    pub fn effective_base_url(&self) -> String {
        let base_url = self.base_url.trim();
        let base_url = if base_url.is_empty() {
            self.preset().default_base_url
        } else {
            base_url
        };
        base_url.trim_end_matches('/').to_string()
    }

    pub fn effective_model(&self) -> String {
        let model = self.model.trim();
        if model.is_empty() {
            self.preset().default_model.to_string()
        } else {
            model.to_string()
        }
    }

    pub fn clamped_max_tool_rounds(&self) -> usize {
        usize::from(self.max_tool_rounds.clamp(1, 10))
    }

    pub fn validate(&self) -> Result<(), String> {
        self.validate_base_url()?;
        let model = self.effective_model();
        if model.is_empty() {
            return Err("Set a model.".to_string());
        }
        if model.chars().any(char::is_control) {
            return Err("The model name contains control characters.".to_string());
        }
        Ok(())
    }

    pub fn validate_base_url(&self) -> Result<(), String> {
        let base_url = self.effective_base_url();
        if base_url.is_empty() {
            return Err("Set the provider's base URL.".to_string());
        }
        let url = url::Url::parse(&base_url)
            .map_err(|_| "The base URL is not a valid URL.".to_string())?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err("The base URL must start with http:// or https://.".to_string());
        }
        if url.host_str().is_none_or(str::is_empty) {
            return Err("The base URL has no host.".to_string());
        }
        Ok(())
    }

    /// The `[ai_helper]` table of a `config.toml`. Missing or unreadable means off.
    pub fn from_toml(contents: &str) -> Self {
        toml::from_str::<Settings>(contents)
            .ok()
            .and_then(|settings| settings.ai_helper)
            .unwrap_or_default()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_kind_has_its_own_preset() {
        let presets = presets();
        assert_eq!(presets.len(), AiProviderKind::ALL.len());
        for (preset, kind) in presets.iter().zip(AiProviderKind::ALL) {
            assert_eq!(preset.kind, kind);
        }
        let anthropic = preset_for(AiProviderKind::Anthropic);
        assert_eq!(anthropic.wire_protocol, WireProtocol::AnthropicMessages);
        assert!(anthropic.requires_api_key);
        let gemini = preset_for(AiProviderKind::Gemini);
        assert_eq!(gemini.wire_protocol, WireProtocol::GeminiNative);
        assert!(!preset_for(AiProviderKind::Ollama).requires_api_key);
        assert!(!preset_for(AiProviderKind::LmStudio).requires_api_key);
        assert_eq!(
            preset_for(AiProviderKind::CustomOpenAi).default_base_url,
            ""
        );
    }

    #[test]
    fn kind_text_round_trips_like_serde() {
        for kind in AiProviderKind::ALL {
            assert_eq!(kind.as_str().parse::<AiProviderKind>(), Ok(kind));
            let json = serde_json::to_string(&kind).unwrap();
            assert_eq!(json, format!("\"{}\"", kind.as_str()));
        }
        assert!("openai-ish".parse::<AiProviderKind>().is_err());
    }

    #[test]
    fn effective_values_fall_back_to_the_preset() {
        let mut config = AiHelperConfig {
            provider: AiProviderKind::Ollama,
            ..AiHelperConfig::default()
        };
        assert_eq!(config.effective_base_url(), "http://localhost:11434/v1");
        assert_eq!(config.effective_model(), "llama3.2");
        config.base_url = "  https://proxy.example/v1//  ".into();
        config.model = "  qwen3  ".into();
        assert_eq!(config.effective_base_url(), "https://proxy.example/v1");
        assert_eq!(config.effective_model(), "qwen3");
    }

    #[test]
    fn validation_checks_url_and_model() {
        let ok = AiHelperConfig::default();
        assert!(ok.validate().is_ok());
        let with = |base_url: &str, model: &str| AiHelperConfig {
            provider: AiProviderKind::CustomOpenAi,
            base_url: base_url.into(),
            model: model.into(),
            ..AiHelperConfig::default()
        };
        assert!(with("", "m").validate().is_err());
        assert!(with("ftp://host/v1", "m").validate().is_err());
        assert!(with("not a url", "m").validate().is_err());
        assert!(with("http://localhost:8080/v1", "").validate().is_err());
        assert!(
            with("http://localhost:8080/v1", "")
                .validate_base_url()
                .is_ok()
        );
        assert!(
            with("http://localhost:8080/v1", "a\u{7}b")
                .validate()
                .is_err()
        );
        assert!(with("http://localhost:8080/v1", "m").validate().is_ok());
    }

    #[test]
    fn tool_rounds_are_clamped() {
        let rounds = |max_tool_rounds| {
            AiHelperConfig {
                max_tool_rounds,
                ..AiHelperConfig::default()
            }
            .clamped_max_tool_rounds()
        };
        assert_eq!(AiHelperConfig::default().max_tool_rounds, 6);
        assert_eq!(rounds(0), 1);
        assert_eq!(rounds(6), 6);
        assert_eq!(rounds(200), 10);
    }

    #[test]
    fn toml_reads_the_ai_helper_table() {
        assert_eq!(AiHelperConfig::from_toml(""), AiHelperConfig::default());
        assert_eq!(
            AiHelperConfig::from_toml("not = [toml"),
            AiHelperConfig::default()
        );
        let config = AiHelperConfig::from_toml(
            "[ui_guide]\nenabled = true\n\n[ai_helper]\nenabled = true\nprovider = \"anthropic\"\nmodel = \"claude-x\"\n",
        );
        assert!(config.enabled);
        assert_eq!(config.provider, AiProviderKind::Anthropic);
        assert_eq!(config.model, "claude-x");
        assert_eq!(config.max_tool_rounds, 6);
        assert!(!config.include_admin_tools);
        assert_eq!(
            AiHelperConfig::from_toml("[ai_helper]\nprovider = \"nope\"\n"),
            AiHelperConfig::default()
        );
    }
}

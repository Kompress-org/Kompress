//! The in-app AI helper: a chat that calls the UI guide's tools in this process,
//! through `ui_guide::GuideHost`. It opens no socket and shares nothing with MCP.
pub mod agent;
pub mod config;
pub mod providers;
pub mod secrets;

pub use agent::{
    ChatMessage, ChatRole, ChatStreamEvent, ToolTrace, TurnOutput, TurnRequest, run_turn,
};
pub use config::{
    AiHelperConfig, AiProviderKind, AiProviderPreset, WireProtocol, preset_for, presets,
};
pub use providers::{ConnectionTestResult, ModelInfo, list_models, test_connection};
pub use secrets::{delete_api_key, get_api_key, has_api_key, set_api_key};

//! Product-specific application code shared by the kompress frontends.
//!
//! This crate deliberately has no dependency on Ratatui, Crossterm, Tauri, or
//! a browser UI. Frontends own presentation and platform storage; this crate
//! owns client behavior that must not drift between them.

pub mod ai_helper;
pub mod analytics;
pub mod availability;
pub mod auth;
pub mod builtin_keys;
pub mod connection_management;
pub mod csv;
pub mod date_words;
pub mod field_behaviour;
pub mod field_info;
pub mod grpc;
pub mod key_functions;
pub mod gui_keymap;
pub mod import_export;
pub mod interactions;
pub mod keybindings;
pub mod keyring_store;
pub mod logic;
pub mod navigation;
pub mod picker_query;
pub mod scripts;
mod search;
pub mod session;
pub mod short_date;
pub mod transport;
pub mod typst;
pub mod ui_guide;
pub mod ui_guide_gui;
pub mod value;

pub mod ssh_auth;
pub mod ssh_tunnel;
pub mod two_factor;

// src/server/handlers.rs
pub mod adresar_service;
pub mod uctovnictvo_service;
pub mod table_structure_service;

pub use adresar_service::AdresarService;
pub use uctovnictvo_service::UctovnictvoService;
pub use table_structure_service::TableStructureHandler;

// src/uctovnictvo/handlers.rs

pub mod post_uctovnictvo;
pub mod get_uctovnictvo; // Add this line

pub use post_uctovnictvo::post_uctovnictvo;
pub use get_uctovnictvo::get_uctovnictvo; // Add this line

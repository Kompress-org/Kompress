// src/adresar/handlers.rs

pub mod post_adresar;
pub mod get_adresar;
pub mod put_adresar;
pub mod delete_adresar;

pub use post_adresar::post_adresar;
pub use get_adresar::get_adresar;
pub use put_adresar::put_adresar;
pub use delete_adresar::delete_adresar;

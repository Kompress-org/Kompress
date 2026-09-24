//! Connection management shared by desktop and terminal clients.
pub mod credentials;
pub mod model;
pub mod runtime;
pub mod store;
mod trusted_device;

pub use model::{Connection, ConnectionState, Environment, Registry, Startup};
pub use runtime::{ManagedSession, SessionView};
pub use store::Store;

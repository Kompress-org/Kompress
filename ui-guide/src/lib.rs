//! Read-only, payload-free UI guidance contracts. Default features use no runtime.
pub mod catalog;
#[cfg(feature = "host")]
pub mod host;
#[cfg(feature = "mcp")]
pub mod mcp;
pub mod protocol;
pub mod snapshot;
#[cfg(feature = "schemas")]
pub mod tools;
pub mod types;

use std::{future::Future, pin::Pin};
pub type GuideFuture<'a> = Pin<
    Box<dyn Future<Output = Result<protocol::GuideResponse, protocol::GuideError>> + Send + 'a>,
>;
/// Implement in the logged-in client. Resolve action IDs to configured keys here;
/// forward server requests using the client's session and current profile only.
/// Never return raw RPC errors, diagnostics, page state, or row data.
pub trait GuideHost: Send + Sync + 'static {
    fn handle(&self, request: protocol::GuideRequest) -> GuideFuture<'_>;
}

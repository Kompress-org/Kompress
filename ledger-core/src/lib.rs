//! Double-entry posting rules, proven with Verus.
//!
//! Each module keeps the code the server runs in its own file, with a contract
//! above each function. Two submodules exist only for Verus and are left out of
//! normal builds: `spec` says what the contract words mean, `proofs` holds the
//! proofs.
//!
//! - `money`: what this crate assumes about rusty-money and rust_decimal.
//!   Nothing in it is proven; Verus takes it on trust.
//! - `posting`: journal lines, totals and balance.
//! - `conversion`: converting lines into another currency.
//!
//! `cargo verus verify -p ledger-core`, run inside `nix develop .#verus`,
//! checks every proof.

pub mod conversion;
pub mod money;
pub mod posting;

pub use money::Money;
pub use posting::{Line, PostingError, Side, SumError, Totals};

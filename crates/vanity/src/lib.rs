//! Vanity Stellar addresses.
//!
//! - [`layout`]: the strkey bits of `G…` and `C…` addresses, and patterns.
//! - [`words`]: which addresses look like words.
//! - [`grind`]: the matcher and kernel interfaces, verification, threads.
//! - [`g_ref`]: the reference `G` kernel (walked scalars).
//! - [`contract`]: contract ids and the salt kernel.
//! - [`key`]: a walked scalar that signs exactly one handover.
//! - [`random`]: the one source of randomness, which refuses a broken generator.
//! - [`site`]: the compiled config: prices, words, feed, sale, seller, networks.
//! - [`pricing`], [`quote`]: what an address or a placement costs.
//! - [`amount`], [`vat`], [`rate`], [`receipt`]: the money of a sale, shared by the page and the books.
//! - [`xdr`]: raw XDR, for exactly the shapes the module writes and reads, so the browser build has no `stellar-xdr`.
//! - [`sale`]: the sale transactions, checked byte for byte in its tests against the same transactions built with `stellar-xdr`.
//! - [`escrow`], [`gate`]: a sealed `C` salt, released once its payment succeeds.
//! - [`engine`]: a worker's grinder: its finds behind handles, and their sales.

pub mod amount;
pub mod contract;
pub mod engine;
pub mod escrow;
pub mod g_ref;
pub mod gate;
pub mod grind;
#[cfg(test)]
mod handover;
pub mod key;
pub mod layout;
pub mod pricing;
pub mod quote;
pub mod random;
pub mod rate;
pub mod receipt;
pub mod sale;
pub mod site;
pub mod vat;
pub mod words;
pub mod xdr;

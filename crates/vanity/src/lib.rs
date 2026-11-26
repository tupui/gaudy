//! Vanity Stellar addresses.
//!
//! - [`layout`]: the strkey bits of `G…` and `C…` addresses, and patterns.
//! - [`words`]: which addresses look like words.
//! - [`grind`]: the matcher and kernel interfaces, verification, threads.
//! - [`g_ref`]: the reference `G` kernel (walked scalars).
//! - [`contract`]: contract ids and the salt kernel.
//! - [`key`]: a walked scalar that signs exactly one handover.
//! - [`handover`]: the transactions a buyer signs.

pub mod contract;
pub mod g_ref;
pub mod grind;
pub mod handover;
pub mod key;
pub mod layout;
pub mod words;

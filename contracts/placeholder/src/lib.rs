#![no_std]
//! What stands at a vanity `C` address Gaudy sold, until its buyer upgrades it.
//!
//! The NFT contract deploys it right after the payment lands, so the address
//! exists at once: it can hold its token and carry a name. It does one thing:
//! `upgrade`, which only the payer can sign. An upgrade runs no constructor,
//! so the buyer's own code must initialise itself behind a signer it knows.

use soroban_sdk::{Address, BytesN, ContractExecutable, Env, contract, contractimpl, contracttype};

#[contracttype]
enum Key {
    Admin,
}

/// How long the instance lives before it must be extended or restored: a
/// year, or the network's longest if that is less.
const TTL_DAYS: u32 = 365;
const DAY: u32 = 17_280;

#[contract]
pub struct Placeholder;

#[contractimpl]
impl Placeholder {
    /// `admin` is the payer.
    pub fn __constructor(e: Env, admin: Address) {
        let instance = e.storage().instance();
        instance.set(&Key::Admin, &admin);
        let ttl = (TTL_DAYS * DAY).min(e.storage().max_ttl());
        instance.extend_ttl(ttl, ttl);
    }

    /// The payer, the only one who can upgrade.
    pub fn admin(e: Env) -> Address {
        e.storage().instance().get(&Key::Admin).expect("set by the constructor")
    }

    /// Replaces the code with `wasm_hash`, already uploaded. No constructor runs.
    pub fn upgrade(e: Env, wasm_hash: BytesN<32>) {
        Self::admin(e.clone()).require_auth();
        e.deployer()
            .update_current_contract(ContractExecutable::Wasm(wasm_hash));
    }
}

//! An upgrade of the NFT contract in place: its id, its tokens, the words they
//! carry and what is left of the supply stay.
//!
//! The NFT contract fixes the art's manifest at its first mint, and the
//! placeholder when it is made, so its own code cannot change them. An upgrade
//! that does goes through this one: the admin upgrades the contract to it,
//! then calls `migrate`, which sets both and moves on to the new code
//! (`scripts/campaign-deploy.ts <network> upgrade`).
#![no_std]

use soroban_sdk::{Address, BytesN, ContractExecutable, Env, contract, contractimpl, contracttype};

/// The keys it touches of the NFT contract's own (`nft`, `DataKey`).
#[contracttype]
enum DataKey {
    Admin,
    Placeholder,
    Manifest,
}

#[contract]
pub struct Migrate;

#[contractimpl]
impl Migrate {
    /// The admin's: new sales deploy `placeholder` and draw from `manifest`,
    /// and the contract runs `code` from the next call on.
    pub fn migrate(e: Env, placeholder: BytesN<32>, manifest: BytesN<32>, code: BytesN<32>) {
        let instance = e.storage().instance();
        let admin: Address = instance.get(&DataKey::Admin).expect("the NFT contract's admin");
        admin.require_auth();
        instance.set(&DataKey::Placeholder, &placeholder);
        instance.set(&DataKey::Manifest, &manifest);
        e.deployer().update_current_contract(ContractExecutable::Wasm(code));
    }
}

//! A correction of one token, in place. Until January 2027 a word typed with
//! the address's own first letter (`GANDALF`, on `GANDALF…`) was minted and
//! named without it (`ANDALF`). The NFT contract never changes a token, so
//! its admin upgrades it to this, calls `correct`, and it is back on its own
//! code (`scripts/correct-word.ts`).
#![no_std]

use soroban_sdk::{
    Address, BytesN, ContractExecutable, Env, String, contract, contractclient, contractimpl, contracttype,
};

/// The keys it reads of the NFT contract's own (`nft`, `DataKey` and `TokenKey`).
#[contracttype]
enum DataKey {
    Admin,
    Registry,
    Prefix,
}

#[contracttype]
enum TokenKey {
    Token(u32),
    Word(String),
}

/// `nft`'s own.
#[contracttype]
pub struct Token {
    pub owner: Address,
    pub word: String,
    pub crew: u32,
    pub level: u32,
    pub tier: u32,
    pub nonce: BytesN<32>,
    pub seed: BytesN<32>,
    pub cid: String,
    pub named: bool,
}

#[contractclient(name = "RegistryClient")]
pub trait Registry {
    fn rename_contract(env: Env, old_name: String, new_name: String);
    fn rename_account(env: Env, old_name: String, new_name: String);
}

/// A strkey's length, and the longest registry name.
const ADDRESS: usize = 56;
const MAX_NAME: usize = 64;
/// A token's entries live a year (`nft`, `TOKEN_TTL`).
const TOKEN_TTL: u32 = 365 * 17_280;

#[contract]
pub struct Correct;

#[contractimpl]
impl Correct {
    /// The admin's: token `token_id` carries its word with the address's first
    /// letter before it, and `cid`, the metadata that says so. A named token's
    /// name follows, which an account must have consented to. The contract
    /// runs `code` from the next call on.
    pub fn correct(e: Env, token_id: u32, cid: String, code: BytesN<32>) {
        let instance = e.storage().instance();
        let admin: Address = instance.get(&DataKey::Admin).expect("the NFT contract's admin");
        admin.require_auth();
        let storage = e.storage().persistent();
        let key = TokenKey::Token(token_id);
        let mut token: Token = storage.get(&key).expect("a token");

        // the address's start, as long as the word and the letter it lost
        let len = token.word.len() as usize + 1;
        let mut address = [0u8; ADDRESS];
        token.owner.to_string().copy_into_slice(&mut address);
        let mut old = [0u8; ADDRESS];
        token.word.copy_into_slice(&mut old[..len - 1]);
        assert!(
            address[1..len] == old[..len - 1],
            "the word is not right after the first letter"
        );
        let word = String::from_bytes(&e, &address[..len]);
        assert!(!storage.has(&TokenKey::Word(word.clone())), "the word is taken");

        if token.named {
            let registry: Address = instance.get(&DataKey::Registry).expect("a registry");
            let registry = RegistryClient::new(&e, &registry);
            let prefix: String = instance.get(&DataKey::Prefix).expect("a prefix");
            let (from, to) = (name(&e, &prefix, &address[1..len]), name(&e, &prefix, &address[..len]));
            if address[0] == b'C' {
                registry.rename_contract(&from, &to);
            } else {
                registry.rename_account(&from, &to);
            }
        }
        storage.remove(&TokenKey::Word(token.word));
        let word_key = TokenKey::Word(word.clone());
        storage.set(&word_key, &token_id);
        let ttl = TOKEN_TTL.min(e.storage().max_ttl());
        storage.extend_ttl(&word_key, ttl, ttl);
        token.word = word;
        token.cid = cid;
        storage.set(&key, &token);
        e.deployer().update_current_contract(ContractExecutable::Wasm(code));
    }
}

/// `<prefix><word>`, lowercased, as `nft` names it.
fn name(e: &Env, prefix: &String, word: &[u8]) -> String {
    let p = prefix.len() as usize;
    let mut buf = [0u8; MAX_NAME];
    prefix.copy_into_slice(&mut buf[..p]);
    buf[p..p + word.len()].copy_from_slice(word);
    buf[p..p + word.len()].make_ascii_lowercase();
    String::from_bytes(e, &buf[..p + word.len()])
}

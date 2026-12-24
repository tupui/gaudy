#![no_std]
//! GAUDY's NFT: one token on each address Gaudy sells during a campaign.
//!
//! The token is bound to its address: SEP-50 (v0.2.0) in full, but every
//! function that would move a token refuses. Only an operator, Gaudy's
//! server, mints, once it has seen the payment on chain. A token carries what
//! the work earned (the word, its level and tier) and the luck the buyer saw
//! before paying (the hash of the session's nonce, and its seed), and the IPFS content id
//! of its metadata, pinned before the mint: `token_uri` is that id behind the
//! base the admin sets, a gateway's `https://…/ipfs/` while wallets read only
//! https, `ipfs://` once they read it.
//!
//! The contract also stands behind every vanity `C` address of the campaign:
//! they are ground for it as deployer, and `deploy` puts the placeholder
//! there for the payer. With a registry set, a mint names the address
//! `<prefix><word>`, a `C` among the registry's contracts and a `G` among its
//! accounts; a name the registry refuses, taken or invalid, leaves the token
//! unnamed.

use soroban_sdk::{
    Address, BytesN, ContractExecutable, Env, Executable, String, Vec, contract, contractclient, contracterror,
    contractevent, contractimpl, contracttype, panic_with_error,
};

#[cfg(test)]
mod test;

/// Ledgers in a day, at 5 s each.
const DAY: u32 = 17_280;
/// The instance is extended to this by the first call that finds it below
/// the threshold.
const TTL_EXTEND_TO: u32 = 90 * DAY;
const TTL_THRESHOLD: u32 = TTL_EXTEND_TO - DAY;
/// A token's entries live a year, or the network's longest if that is less.
const TOKEN_TTL: u32 = 365 * DAY;
/// The longest registry name.
const MAX_NAME: usize = 64;
/// The longest base of `token_uri`.
const MAX_BASE: u32 = 64;
/// A content id: CIDv1 in base32, `b` and its lowercase letters and digits.
const MAX_CID: u32 = 100;
const ALWAYS_SET: &str = "written by the constructor";

#[contracterror]
#[derive(Copy, Clone, Debug, Eq, PartialEq, PartialOrd, Ord)]
#[repr(u32)]
pub enum Error {
    /// A token stays on its address.
    Bound = 1,
    Paused = 2,
    NotOperator = 3,
    SoldOut = 4,
    /// The address already holds a token.
    AddressTaken = 5,
    /// The word already carries a token.
    WordTaken = 6,
    NoSuchToken = 7,
    /// No account or contract stands at the address.
    NoAccount = 8,
    /// The word is not in the address.
    WordNotInAddress = 9,
    /// A word is 1 to 56 strkey characters: A–Z and 2–7.
    BadWord = 10,
    /// The art can change only before the first mint.
    ManifestFrozen = 11,
    /// Nothing mints before the art's manifest is set.
    NoManifest = 12,
    /// A content id is CIDv1 in base32: `b`, then a–z and 2–7.
    BadCid = 13,
    /// The placeholder would not land at the claimed address.
    WrongAddress = 14,
    /// The base is `ipfs://` or `https://…/`, at most 64 bytes.
    BadUri = 15,
    BadLevel = 16,
    BadTier = 17,
    /// The token's address already carries its name.
    Named = 18,
    /// No registry is set.
    NoRegistry = 19,
}

#[contracttype]
#[derive(Clone)]
enum DataKey {
    Admin,
    Operators,
    Paused,
    Max,
    Next,
    Name,
    Symbol,
    Placeholder,
    Manifest,
    Registry,
    Prefix,
    UriBase,
}

#[contracttype]
#[derive(Clone)]
enum TokenKey {
    Token(u32),
    Owner(Address),
    Word(String),
}

/// What a token holds. `crew` is 0 on a `G` account, 1 on a `C` contract;
/// `level` 0 (Clean) to 4 (Molten); `tier` 0 plain, 1 cool, 2 legendary.
#[contracttype]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Token {
    pub owner: Address,
    pub word: String,
    pub crew: u32,
    pub level: u32,
    pub tier: u32,
    pub nonce: BytesN<32>,
    pub seed: BytesN<32>,
    /// The IPFS content id of the token's metadata.
    pub cid: String,
    /// Whether the mint registered the address's name.
    pub named: bool,
}

/// SEP-50: a token is minted.
#[contractevent(topics = ["mint"], data_format = "single-value")]
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Mint {
    #[topic]
    pub to: Address,
    pub token_id: u32,
}

/// What the contract asks the registry, which names contracts and accounts
/// apart. A contract's name takes only its owner's authorization, an account's
/// the account's consent too.
#[contractclient(name = "RegistryClient")]
pub trait Registry {
    fn fetch_contract_id(env: Env, contract_name: String) -> Address;
    fn register_contract(env: Env, contract_name: String, contract_address: Address, owner: Address);
    fn fetch_account_id(env: Env, account_name: String) -> Address;
    fn register_account(env: Env, account_name: String, account_address: Address, owner: Address);
}

/// The crew of `C` contracts; `G` accounts are 0.
const CONTRACTS: u32 = 1;

#[contract]
pub struct GaudyNft;

#[contractimpl]
impl GaudyNft {
    /// `max` tokens at most. `placeholder` is the hash of the placeholder's
    /// uploaded Wasm. `registry` names the addresses, `prefix` heading each
    /// name; without a registry, nothing is named. `uri_base` heads every
    /// `token_uri`.
    #[allow(clippy::too_many_arguments)]
    pub fn __constructor(
        e: Env,
        admin: Address,
        operators: Vec<Address>,
        max: u32,
        name: String,
        symbol: String,
        placeholder: BytesN<32>,
        registry: Option<Address>,
        prefix: String,
        uri_base: String,
    ) {
        check_base(&e, &uri_base);
        let instance = e.storage().instance();
        instance.set(&DataKey::UriBase, &uri_base);
        instance.set(&DataKey::Admin, &admin);
        instance.set(&DataKey::Operators, &operators);
        instance.set(&DataKey::Max, &max);
        instance.set(&DataKey::Next, &0u32);
        instance.set(&DataKey::Name, &name);
        instance.set(&DataKey::Symbol, &symbol);
        instance.set(&DataKey::Placeholder, &placeholder);
        set_registry(&e, registry, prefix);
    }

    // ── SEP-50 ──────────────────────────────────────────────────────────────

    pub fn balance(e: Env, owner: Address) -> u32 {
        e.storage().persistent().has(&TokenKey::Owner(owner)) as u32
    }

    pub fn owner_of(e: Env, token_id: u32) -> Address {
        token(&e, token_id).owner
    }

    pub fn transfer(e: Env, _from: Address, _to: Address, _token_id: u32) {
        panic_with_error!(e, Error::Bound)
    }

    pub fn transfer_from(e: Env, _spender: Address, _from: Address, _to: Address, _token_id: u32) {
        panic_with_error!(e, Error::Bound)
    }

    pub fn approve(e: Env, _approver: Address, _approved: Address, _token_id: u32, _live_until_ledger: u32) {
        panic_with_error!(e, Error::Bound)
    }

    pub fn approve_for_all(e: Env, _owner: Address, _operator: Address, _live_until_ledger: u32) {
        panic_with_error!(e, Error::Bound)
    }

    pub fn get_approved(e: Env, token_id: u32) -> Option<Address> {
        token(&e, token_id);
        None
    }

    pub fn is_approved_for_all(_e: Env, _owner: Address, _operator: Address) -> bool {
        false
    }

    pub fn name(e: Env) -> String {
        e.storage().instance().get(&DataKey::Name).expect(ALWAYS_SET)
    }

    pub fn symbol(e: Env) -> String {
        e.storage().instance().get(&DataKey::Symbol).expect(ALWAYS_SET)
    }

    /// The token's metadata: the base the admin set, then its content id.
    pub fn token_uri(e: Env, token_id: u32) -> String {
        let cid = token(&e, token_id).cid;
        let base: String = e.storage().instance().get(&DataKey::UriBase).expect(ALWAYS_SET);
        let (b, c) = (base.len() as usize, cid.len() as usize);
        let mut buf = [0u8; (MAX_BASE + MAX_CID) as usize];
        base.copy_into_slice(&mut buf[..b]);
        cid.copy_into_slice(&mut buf[b..b + c]);
        String::from_bytes(&e, &buf[..b + c])
    }

    // ── the campaign ────────────────────────────────────────────────────────

    /// Mints the next token onto `to`, an account or contract that exists,
    /// for `word`, which must stand in its address. With a registry set, it
    /// also registers the address's name, as its owner: a `G` account must
    /// have preauthorized that name for this contract. A refused name leaves
    /// the token unnamed. `cid` is the content id of the token's metadata,
    /// pinned before. Returns the token id.
    #[allow(clippy::too_many_arguments)]
    pub fn mint(
        e: Env,
        operator: Address,
        to: Address,
        word: String,
        level: u32,
        tier: u32,
        nonce: BytesN<32>,
        seed: BytesN<32>,
        cid: String,
    ) -> u32 {
        require_operator(&e, &operator);
        let instance = e.storage().instance();
        if !instance.has(&DataKey::Manifest) {
            panic_with_error!(e, Error::NoManifest)
        }
        let next: u32 = instance.get(&DataKey::Next).expect(ALWAYS_SET);
        let max: u32 = instance.get(&DataKey::Max).expect(ALWAYS_SET);
        if next >= max {
            panic_with_error!(e, Error::SoldOut)
        }
        if level > 4 {
            panic_with_error!(e, Error::BadLevel)
        }
        if tier > 2 {
            panic_with_error!(e, Error::BadTier)
        }
        check_cid(&e, &cid);
        let crew = crew(&e, &to, &word);
        let storage = e.storage().persistent();
        let owner_key = TokenKey::Owner(to.clone());
        let word_key = TokenKey::Word(word.clone());
        if storage.has(&owner_key) {
            panic_with_error!(e, Error::AddressTaken)
        }
        if storage.has(&word_key) {
            panic_with_error!(e, Error::WordTaken)
        }

        let named = match (registry(&e), name_of(&e, &word)) {
            (Some(registry), Some(name)) => {
                let registry = RegistryClient::new(&e, &registry);
                let owner = e.current_contract_address();
                // A taken name is left alone: trying it would consume an
                // account's consent before failing, and the rollback costs
                // more than the simulation counts.
                if crew == CONTRACTS {
                    registry.try_fetch_contract_id(&name).is_err()
                        && matches!(registry.try_register_contract(&name, &to, &owner), Ok(Ok(())))
                } else {
                    registry.try_fetch_account_id(&name).is_err()
                        && matches!(registry.try_register_account(&name, &to, &owner), Ok(Ok(())))
                }
            }
            _ => false,
        };

        let token_id = next;
        instance.set(&DataKey::Next, &(next + 1));
        let ttl = TOKEN_TTL.min(e.storage().max_ttl());
        let token_key = TokenKey::Token(token_id);
        storage.set(
            &token_key,
            &Token {
                owner: to.clone(),
                word,
                crew,
                level,
                tier,
                nonce,
                seed,
                cid,
                named,
            },
        );
        storage.set(&owner_key, &token_id);
        storage.set(&word_key, &token_id);
        for key in [token_key, owner_key, word_key] {
            storage.extend_ttl(&key, ttl, ttl);
        }
        Mint { to, token_id }.publish(&e);
        token_id
    }

    /// Registers the name of a token minted without it, once it can be: an
    /// account's consent that lapsed or came late, a name that was taken and
    /// is free again. Unlike a mint, it fails with the registry's refusal.
    pub fn register_name(e: Env, operator: Address, token_id: u32) {
        require_operator(&e, &operator);
        let mut token = token(&e, token_id);
        if token.named {
            panic_with_error!(e, Error::Named)
        }
        let registry = registry(&e).unwrap_or_else(|| panic_with_error!(e, Error::NoRegistry));
        let name = name_of(&e, &token.word).unwrap_or_else(|| panic_with_error!(e, Error::BadWord));
        let registry = RegistryClient::new(&e, &registry);
        let owner = e.current_contract_address();
        if token.crew == CONTRACTS {
            registry.register_contract(&name, &token.owner, &owner);
        } else {
            registry.register_account(&name, &token.owner, &owner);
        }
        token.named = true;
        e.storage().persistent().set(&TokenKey::Token(token_id), &token);
    }

    /// Puts the placeholder at `(this contract, salt)` for `admin`, the payer,
    /// and checks it is `expected`, the address sold. Runs with or without a
    /// mint: a sale whose word is taken still gets its address.
    pub fn deploy(e: Env, operator: Address, salt: BytesN<32>, admin: Address, expected: Address) -> Address {
        require_operator(&e, &operator);
        let deployer = e.deployer().with_current_contract(salt);
        if deployer.deployed_address() != expected {
            panic_with_error!(e, Error::WrongAddress)
        }
        let hash: BytesN<32> = e.storage().instance().get(&DataKey::Placeholder).expect(ALWAYS_SET);
        deployer.deploy_contract(ContractExecutable::Wasm(hash), (admin,))
    }

    // ── reads ───────────────────────────────────────────────────────────────

    /// The next token id: how many were minted.
    pub fn next(e: Env) -> u32 {
        e.storage().instance().get(&DataKey::Next).expect(ALWAYS_SET)
    }

    /// The most tokens there will be.
    pub fn max(e: Env) -> u32 {
        e.storage().instance().get(&DataKey::Max).expect(ALWAYS_SET)
    }

    pub fn token(e: Env, token_id: u32) -> Token {
        token(&e, token_id)
    }

    /// The token on `owner`, if any.
    pub fn token_of(e: Env, owner: Address) -> Option<u32> {
        e.storage().persistent().get(&TokenKey::Owner(owner))
    }

    /// The token carrying `word`, if any.
    pub fn token_of_word(e: Env, word: String) -> Option<u32> {
        e.storage().persistent().get(&TokenKey::Word(word))
    }

    /// The hash of the art's manifest, frozen at the first mint.
    pub fn manifest(e: Env) -> Option<BytesN<32>> {
        e.storage().instance().get(&DataKey::Manifest)
    }

    pub fn registry(e: Env) -> Option<Address> {
        registry(&e)
    }

    pub fn prefix(e: Env) -> String {
        e.storage().instance().get(&DataKey::Prefix).expect(ALWAYS_SET)
    }

    pub fn paused(e: Env) -> bool {
        paused(&e)
    }

    /// What every `token_uri` starts with.
    pub fn uri_base(e: Env) -> String {
        e.storage().instance().get(&DataKey::UriBase).expect(ALWAYS_SET)
    }

    // ── the admin ───────────────────────────────────────────────────────────

    pub fn admin(e: Env) -> Address {
        admin(&e)
    }

    pub fn operators(e: Env) -> Vec<Address> {
        e.storage().instance().get(&DataKey::Operators).expect(ALWAYS_SET)
    }

    /// Hands the contract to `admin`, who signs too: no admin is set by mistake.
    pub fn set_admin(e: Env, admin: Address) {
        require_admin(&e);
        admin.require_auth();
        e.storage().instance().set(&DataKey::Admin, &admin);
    }

    /// Moves every token's metadata behind another base: another gateway, or
    /// `ipfs://` once wallets read it. The content ids do not change.
    pub fn set_uri_base(e: Env, uri_base: String) {
        require_admin(&e);
        check_base(&e, &uri_base);
        e.storage().instance().set(&DataKey::UriBase, &uri_base);
    }

    pub fn set_operators(e: Env, operators: Vec<Address>) {
        require_admin(&e);
        e.storage().instance().set(&DataKey::Operators, &operators);
    }

    pub fn pause(e: Env, paused: bool) {
        require_admin(&e);
        e.storage().instance().set(&DataKey::Paused, &paused);
    }

    /// Sets the hash of the art's manifest. Once a token is minted, only an
    /// upgrade of the contract changes it.
    pub fn set_manifest(e: Env, hash: BytesN<32>) {
        require_admin(&e);
        if Self::next(e.clone()) > 0 {
            panic_with_error!(e, Error::ManifestFrozen)
        }
        e.storage().instance().set(&DataKey::Manifest, &hash);
    }

    /// Moves the names to another registry, a gated subregistry say.
    pub fn set_registry(e: Env, registry: Option<Address>, prefix: String) {
        require_admin(&e);
        set_registry(&e, registry, prefix);
    }

    pub fn upgrade(e: Env, wasm_hash: BytesN<32>) {
        require_admin(&e);
        e.deployer()
            .update_current_contract(ContractExecutable::Wasm(wasm_hash));
    }
}

fn extend(e: &Env) {
    e.storage().instance().extend_ttl(TTL_THRESHOLD, TTL_EXTEND_TO);
}

fn admin(e: &Env) -> Address {
    e.storage().instance().get(&DataKey::Admin).expect(ALWAYS_SET)
}

fn require_admin(e: &Env) {
    admin(e).require_auth();
    extend(e);
}

fn paused(e: &Env) -> bool {
    e.storage().instance().get(&DataKey::Paused).unwrap_or(false)
}

/// The operator's auth, that it is one, and that the contract runs.
fn require_operator(e: &Env, operator: &Address) {
    operator.require_auth();
    let operators: Vec<Address> = e.storage().instance().get(&DataKey::Operators).expect(ALWAYS_SET);
    if !operators.contains(operator) {
        panic_with_error!(e, Error::NotOperator)
    }
    if paused(e) {
        panic_with_error!(e, Error::Paused)
    }
    extend(e);
}

fn registry(e: &Env) -> Option<Address> {
    e.storage().instance().get(&DataKey::Registry)
}

fn set_registry(e: &Env, registry: Option<Address>, prefix: String) {
    let instance = e.storage().instance();
    match registry {
        Some(registry) => instance.set(&DataKey::Registry, &registry),
        None => instance.remove(&DataKey::Registry),
    }
    instance.set(&DataKey::Prefix, &prefix);
}

fn token(e: &Env, token_id: u32) -> Token {
    e.storage()
        .persistent()
        .get(&TokenKey::Token(token_id))
        .unwrap_or_else(|| panic_with_error!(e, Error::NoSuchToken))
}

/// `ipfs://`, or an https URL ending in `/`, at most [`MAX_BASE`] bytes.
fn check_base(e: &Env, base: &String) {
    let len = base.len();
    if len > MAX_BASE {
        panic_with_error!(e, Error::BadUri)
    }
    let mut buf = [0u8; MAX_BASE as usize];
    let b = &mut buf[..len as usize];
    base.copy_into_slice(b);
    let https = b.starts_with(b"https://") && b.len() > 9 && b.ends_with(b"/");
    if !(b == b"ipfs://" || https) || b.iter().any(|c| !c.is_ascii_graphic()) {
        panic_with_error!(e, Error::BadUri)
    }
}

/// CIDv1 in base32: `b`, then lowercase letters and 2–7, at most [`MAX_CID`].
fn check_cid(e: &Env, cid: &String) {
    let len = cid.len();
    if !(10..=MAX_CID).contains(&len) {
        panic_with_error!(e, Error::BadCid)
    }
    let mut buf = [0u8; MAX_CID as usize];
    let c = &mut buf[..len as usize];
    cid.copy_into_slice(c);
    if c[0] != b'b'
        || !c[1..]
            .iter()
            .all(|x| x.is_ascii_lowercase() || (b'2'..=b'7').contains(x))
    {
        panic_with_error!(e, Error::BadCid)
    }
}

/// The crew of `to`, 0 for a `G` account and [`CONTRACTS`] for a `C`, once it
/// is checked that `to` exists and that `word` stands in its address.
fn crew(e: &Env, to: &Address, word: &String) -> u32 {
    match to.executable() {
        Some(Executable::Account | Executable::Wasm(_)) => {}
        _ => panic_with_error!(e, Error::NoAccount),
    }
    let len = word.len() as usize;
    if len == 0 || len > 56 {
        panic_with_error!(e, Error::BadWord)
    }
    let mut w = [0u8; 56];
    word.copy_into_slice(&mut w[..len]);
    let w = &w[..len];
    if !w.iter().all(|c| c.is_ascii_uppercase() || (b'2'..=b'7').contains(c)) {
        panic_with_error!(e, Error::BadWord)
    }
    let mut a = [0u8; 56];
    to.to_string().copy_into_slice(&mut a);
    if !a.windows(len).any(|s| s == w) {
        panic_with_error!(e, Error::WordNotInAddress)
    }
    if a[0] == b'C' { CONTRACTS } else { 0 }
}

/// `<prefix><word>`, the word lowercased, or none past 64 bytes. The registry
/// judges the rest: a letter first, no keyword.
fn name_of(e: &Env, word: &String) -> Option<String> {
    let prefix: String = e.storage().instance().get(&DataKey::Prefix).expect(ALWAYS_SET);
    let (p, w) = (prefix.len() as usize, word.len() as usize);
    if p + w > MAX_NAME {
        return None;
    }
    let mut buf = [0u8; MAX_NAME];
    prefix.copy_into_slice(&mut buf[..p]);
    word.copy_into_slice(&mut buf[p..p + w]);
    buf[p..p + w].make_ascii_lowercase();
    Some(String::from_bytes(e, &buf[..p + w]))
}

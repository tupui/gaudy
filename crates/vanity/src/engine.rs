//! A worker's grinder: one kernel, its target, and the finds it may sell.
//!
//! The page runs one engine per Web Worker. Outside the engine a find is a
//! handle: its key or salt never leaves. A sale is built from the engine's own
//! data (the find's price, the compiled payee and network), so the page can
//! assert the price it showed but never set it.
//!
//! - `G`: the vanity key signs exactly the transaction the engine built, whose
//!   first operation pays the price. The signature is worth nothing without
//!   that payment, so it can be handed out before the wallet signs.
//! - `C`: the salt is sealed into an escrow with the payment transaction, and
//!   [`crate::gate::release`] opens it once that payment succeeds.

use std::collections::VecDeque;

use thiserror::Error;

use crate::gate;
use crate::grind::{Found, Hit, Secret, Target, Walker, verify};
use crate::key::KeyError;
use crate::layout::{Kind, Pattern, PatternError};
use crate::sale::{self, Built, SaleError, Terms};
use crate::site::{self, NETWORK};

/// The most finds an engine keeps. The page forgets the finds it drops; this
/// only bounds memory if it doesn't.
pub const KEEP: usize = 1024;

/// The most finds one [`Engine::grind`] reports. A hunt of a letter or two
/// matches a large share of all keys; the rest of a call's hits are dropped
/// unverified, secrets included.
pub const FINDS_PER_CALL: usize = 16;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum EngineError {
    #[error("the find is gone")]
    Gone,
    #[error("the price is {actual} stroops, not {shown}")]
    Price { shown: i64, actual: i64 },
    #[error("not a find of that kind")]
    WrongKind,
    #[error("not for sale")]
    Denied,
    #[error("the find is not that address")]
    Mismatch,
    #[error(transparent)]
    Pattern(#[from] PatternError),
    #[error(transparent)]
    Sale(#[from] SaleError),
    #[error("the vanity key failed to sign: {0}")]
    Key(#[from] KeyError),
}

/// What a buyer puts into their new account on top of the price: 3 base
/// reserves (the account and the wallet as its signer) plus the margin, for
/// the account's own fees.
pub fn funding(base_reserve: i64) -> i64 {
    3 * base_reserve + site::SALE.starting_balance_margin
}

/// A find, as the page sees it.
pub struct Find {
    pub handle: u32,
    pub address: String,
    pub found: Found,
}

/// Who buys, from which state of their account, and when.
pub struct Buyer {
    pub wallet: [u8; 32],
    /// The wallet's current sequence number.
    pub seq: i64,
    /// Unix seconds; the sale is valid for the configured seconds after.
    pub now: u64,
}

/// A `G` sale for the wallet to sign.
pub struct AccountOffer {
    pub built: Built,
    /// The vanity key's signature over `built.hash`.
    pub vanity_signature: [u8; 64],
    pub vanity: [u8; 32],
    pub price: i64,
    /// What the wallet puts into its new account, on top of the price.
    pub funding: i64,
    pub max_time: u64,
}

/// A `C` sale: the payment for the wallet to sign, and the sealed salt.
pub struct ContractOffer {
    pub built: Built,
    pub escrow: Vec<u8>,
    pub price: i64,
    pub max_time: u64,
}

pub struct Engine {
    kind: Kind,
    walker: Box<dyn Walker>,
    target: Target,
    kept: VecDeque<(u32, Hit)>,
    next: u32,
}

impl Engine {
    pub fn new(kind: Kind, walker: Box<dyn Walker>, target: Target) -> Self {
        Self {
            kind,
            walker,
            target,
            kept: VecDeque::new(),
            next: 0,
        }
    }

    /// Replaces the hunts, `(id, prefix, suffix)` each. A pattern holding a
    /// denied word refuses the whole set, and the hunts stay as they were.
    pub fn set_hunts(&mut self, hunts: &[(u64, &str, &str)]) -> Result<(), EngineError> {
        let mut patterns = Vec::with_capacity(hunts.len());
        for &(id, prefix, suffix) in hunts {
            if site::denied(prefix) || site::denied(suffix) {
                return Err(EngineError::Denied);
            }
            patterns.push((id, Pattern::new(self.kind, prefix, suffix)?));
        }
        self.target.hunts = patterns;
        Ok(())
    }

    /// Runs `batches` batches. Returns the candidates tried and up to
    /// [`FINDS_PER_CALL`] finds that passed [`verify`], each under a new handle.
    pub fn grind(&mut self, batches: u32) -> (u64, Vec<Find>) {
        let mut tried = 0;
        let mut hits = Vec::new();
        for _ in 0..batches {
            tried += self.walker.batch(&self.target, &mut hits);
        }
        (tried, self.keep(hits))
    }

    pub fn kind(&self) -> Kind {
        self.kind
    }

    /// What the engine looks for.
    pub fn target(&self) -> &Target {
        &self.target
    }

    /// Keeps `hits` of its target, its own walker's or the GPU's, as finds:
    /// up to [`FINDS_PER_CALL`] that pass [`verify`], each under a new handle.
    pub fn keep(&mut self, hits: Vec<Hit>) -> Vec<Find> {
        let mut finds = Vec::new();
        for hit in hits {
            if finds.len() == FINDS_PER_CALL {
                break;
            }
            if !verify(&hit, &self.target) {
                continue;
            }
            let handle = self.next;
            self.next = self.next.wrapping_add(1);
            finds.push(Find {
                handle,
                address: hit.address.clone(),
                found: hit.found.clone(),
            });
            self.kept.push_back((handle, hit));
            if self.kept.len() > KEEP {
                self.kept.pop_front();
            }
        }
        finds
    }

    /// Drops a find and its secret.
    pub fn forget(&mut self, handle: u32) {
        self.kept.retain(|(h, _)| *h != handle);
    }

    /// The find behind `handle`, which must be `address`: a stale handle
    /// never sells another find.
    fn hit(&self, handle: u32, address: &str) -> Result<&Hit, EngineError> {
        let hit = self
            .kept
            .iter()
            .find(|(h, _)| *h == handle)
            .map(|(_, hit)| hit)
            .ok_or(EngineError::Gone)?;
        if hit.address != address {
            return Err(EngineError::Mismatch);
        }
        Ok(hit)
    }

    /// The terms of a find's sale to `buyer`, at its own price, which has to
    /// be the one the page showed. [`verify`] checked that the payload is
    /// what the find's secret makes.
    fn terms(hit: &Hit, buyer: &Buyer, shown: i64) -> Result<Terms, EngineError> {
        let price = hit.found.price;
        if price != shown {
            return Err(EngineError::Price { shown, actual: price });
        }
        Ok(Terms {
            wallet: buyer.wallet,
            wallet_seq: buyer.seq,
            payee: NETWORK.pay_to,
            item: hit.payload,
            price,
            fee_per_op: site::SALE.fee_per_op,
            max_time: buyer.now + site::SALE.valid_secs,
        })
    }

    /// The `G` sale of a find to `buyer`. `shown_price` is what the page
    /// showed; another price refuses the sale.
    pub fn sell_account(
        &self,
        handle: u32,
        address: &str,
        buyer: &Buyer,
        base_reserve: i64,
        shown_price: i64,
    ) -> Result<AccountOffer, EngineError> {
        let hit = self.hit(handle, address)?;
        let Secret::Scalar(key) = &*hit.secret else {
            return Err(EngineError::WrongKind);
        };
        let terms = Self::terms(hit, buyer, shown_price)?;
        let funding = funding(base_reserve);
        let built = sale::account(&NETWORK.id, &terms, funding, base_reserve)?;
        let vanity_signature = key.sign(&built.hash)?;
        Ok(AccountOffer {
            built,
            vanity_signature,
            vanity: key.public(),
            price: terms.price,
            funding,
            max_time: terms.max_time,
        })
    }

    /// The `C` sale of a find to `buyer`: the payment and the sealed salt.
    pub fn sell_contract(
        &self,
        handle: u32,
        address: &str,
        buyer: &Buyer,
        shown_price: i64,
    ) -> Result<ContractOffer, EngineError> {
        let hit = self.hit(handle, address)?;
        let Secret::Salt {
            salt,
            deployer,
            network_id,
        } = &*hit.secret
        else {
            return Err(EngineError::WrongKind);
        };
        if *network_id != NETWORK.id {
            return Err(EngineError::WrongKind);
        }
        let terms = Self::terms(hit, buyer, shown_price)?;
        let built = sale::payment(&NETWORK.id, &terms)?;
        let escrow = gate::seal_contract(&site::ESCROW_KEY, salt, deployer, network_id, &built, &buyer.wallet);
        Ok(ContractOffer {
            built,
            escrow,
            price: terms.price,
            max_time: terms.max_time,
        })
    }
}

/// The envelope to submit for a `G` sale: the offer's transaction carrying
/// the wallet's signature, checked, and the vanity key's.
pub fn finalize_account(
    tx: &[u8],
    wallet: &[u8; 32],
    signed_envelope: &[u8],
    vanity: &[u8; 32],
    vanity_signature: &[u8; 64],
) -> Result<Vec<u8>, EngineError> {
    let built = Built::new(&NETWORK.id, tx.to_vec());
    let wallet_signature = sale::wallet_signature(&built, wallet, signed_envelope)?;
    Ok(sale::envelope(
        &built,
        &[(wallet, &wallet_signature), (vanity, vanity_signature)],
    ))
}

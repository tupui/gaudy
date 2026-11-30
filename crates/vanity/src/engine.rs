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
use crate::sale::{self, AccountSale, Built, PaymentSale, SaleError};
use crate::site::{self, Network};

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
    #[error("this build has no PAY_TO")]
    NoPayee,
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
    Key(String),
}

impl From<KeyError> for EngineError {
    fn from(e: KeyError) -> Self {
        EngineError::Key(e.to_string())
    }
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
    pub kind: Kind,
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
    network: &'static Network,
    kept: VecDeque<(u32, Hit)>,
    next: u32,
    hits: Vec<Hit>,
}

impl Engine {
    /// An engine on this build's network ([`site::NETWORK`]).
    pub fn new(kind: Kind, walker: Box<dyn Walker>, target: Target) -> Self {
        Self::on(&site::NETWORK, kind, walker, target)
    }

    pub fn on(network: &'static Network, kind: Kind, walker: Box<dyn Walker>, target: Target) -> Self {
        Self {
            kind,
            walker,
            target,
            network,
            kept: VecDeque::new(),
            next: 0,
            hits: Vec::new(),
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
        for _ in 0..batches {
            tried += self.walker.batch(&self.target, &mut self.hits);
        }
        let hits = std::mem::take(&mut self.hits);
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
                kind: hit.kind,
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

    fn checked_price(hit: &Hit, shown: i64) -> Result<i64, EngineError> {
        let actual = hit.found.price;
        if actual != shown {
            return Err(EngineError::Price { shown, actual });
        }
        Ok(actual)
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
        let price = Self::checked_price(hit, shown_price)?;
        let funding = funding(base_reserve);
        let max_time = buyer.now + site::SALE.valid_secs;
        let built = sale::account(
            &self.network.id,
            &AccountSale {
                wallet: buyer.wallet,
                wallet_seq: buyer.seq,
                payee: self.network.pay_to.ok_or(EngineError::NoPayee)?,
                vanity: key.public(),
                price,
                starting_balance: funding,
                base_reserve,
                fee_per_op: site::SALE.fee_per_op,
                max_time,
            },
        )?;
        let vanity_signature = key.sign(&built.hash)?;
        Ok(AccountOffer {
            built,
            vanity_signature,
            vanity: key.public(),
            price,
            funding,
            max_time,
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
        if *network_id != self.network.id {
            return Err(EngineError::WrongKind);
        }
        let price = Self::checked_price(hit, shown_price)?;
        let max_time = buyer.now + site::SALE.valid_secs;
        let built = sale::payment(
            &self.network.id,
            &PaymentSale {
                wallet: buyer.wallet,
                wallet_seq: buyer.seq,
                payee: self.network.pay_to.ok_or(EngineError::NoPayee)?,
                item: hit.payload,
                price,
                fee_per_op: site::SALE.fee_per_op,
                max_time,
            },
        )?;
        let escrow = gate::seal_contract(&site::ESCROW_KEY, salt, deployer, network_id, &built, &buyer.wallet);
        Ok(ContractOffer {
            built,
            escrow,
            price,
            max_time,
        })
    }
}

/// The envelope to submit for a `G` sale: the offer's transaction carrying
/// the wallet's signature, checked, and the vanity key's.
pub fn finalize_account(
    network: &Network,
    tx: &[u8],
    wallet: &[u8; 32],
    signed_envelope: &[u8],
    vanity: &[u8; 32],
    vanity_signature: &[u8; 64],
) -> Result<Vec<u8>, EngineError> {
    let built = Built {
        tx: tx.to_vec(),
        hash: sale::tx_hash(&network.id, tx),
    };
    let wallet_signature = sale::wallet_signature(&built, wallet, signed_envelope)?;
    Ok(sale::envelope(
        &built,
        &[
            (sale::hint(wallet), wallet_signature),
            (sale::hint(vanity), *vanity_signature),
        ],
    )?)
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::{Signer, SigningKey};
    use stellar_xdr::{Limits, MuxedAccount, OperationBody, ReadXdr, Transaction, Uint256};

    use super::*;
    use crate::contract::{Deployer, SaltWalker, contract_id_xdr};
    use crate::g_ref::RefWalker;
    use crate::site::TESTNET;

    const WALLET_SEED: [u8; 32] = [7; 32];

    fn first_find(engine: &mut Engine) -> Find {
        loop {
            if let Some(find) = engine.grind(1).1.into_iter().next() {
                return find;
            }
        }
    }

    /// A `G` find sells for its own price to `PAY_TO`, and the envelope the
    /// engine finalizes carries both signatures over that transaction.
    #[test]
    fn an_account_sells_at_its_price_to_pay_to() {
        let wallet = SigningKey::from_bytes(&WALLET_SEED);
        let public = wallet.verifying_key().to_bytes();
        let buyer = Buyer {
            wallet: public,
            seq: 41,
            now: 1_000,
        };
        let mut engine = Engine::on(
            &TESTNET,
            Kind::Account,
            Box::new(RefWalker::new(256)),
            Target::default(),
        );
        engine.set_hunts(&[(1, "GA", "")]).unwrap();
        assert_eq!(engine.set_hunts(&[(2, "G?ELON", "")]), Err(EngineError::Denied));
        let find = first_find(&mut engine);
        let price = find.found.price;
        assert_eq!(
            engine
                .sell_account(find.handle, &find.address, &buyer, 5_000_000, price + 1)
                .err(),
            Some(EngineError::Price {
                shown: price + 1,
                actual: price
            })
        );
        let offer = engine
            .sell_account(find.handle, &find.address, &buyer, 5_000_000, price)
            .unwrap();
        let tx = Transaction::from_xdr(&offer.built.tx, Limits::none()).unwrap();
        let OperationBody::Payment(payment) = &tx.operations[0].body else {
            panic!("the first operation pays")
        };
        assert_eq!(payment.amount, price);
        assert_eq!(
            payment.destination,
            MuxedAccount::Ed25519(Uint256(TESTNET.pay_to.unwrap()))
        );
        assert_eq!(offer.funding, funding(5_000_000));
        assert_eq!(
            engine
                .sell_account(find.handle, "GOTHER", &buyer, 5_000_000, price)
                .err(),
            Some(EngineError::Mismatch)
        );

        let mut signed = sale::unsigned_envelope(&offer.built);
        signed.truncate(signed.len() - 4);
        signed.extend_from_slice(&1u32.to_be_bytes());
        signed.extend_from_slice(&sale::hint(&public));
        signed.extend_from_slice(&64u32.to_be_bytes());
        signed.extend_from_slice(&wallet.sign(&offer.built.hash).to_bytes());
        let envelope = finalize_account(
            &TESTNET,
            &offer.built.tx,
            &public,
            &signed,
            &offer.vanity,
            &offer.vanity_signature,
        )
        .unwrap();
        assert!(envelope.len() > signed.len());
        engine.forget(find.handle);
        assert_eq!(
            engine
                .sell_account(find.handle, &find.address, &buyer, 5_000_000, price)
                .err(),
            Some(EngineError::Gone)
        );
    }

    /// A `C` find sells as a payment to `PAY_TO` naming the contract, and its
    /// escrow holds the salt of that contract.
    #[test]
    fn a_contract_sells_with_its_escrow() {
        let wallet = SigningKey::from_bytes(&WALLET_SEED).verifying_key().to_bytes();
        let deployer = Deployer::Account(wallet);
        let walker = SaltWalker::new(TESTNET.id, deployer, 256);
        let target = Target {
            scope: Some((deployer, TESTNET.id)),
            ..Default::default()
        };
        let mut engine = Engine::on(&TESTNET, Kind::Contract, Box::new(walker), target);
        engine.set_hunts(&[(1, "CA", "")]).unwrap();
        let find = first_find(&mut engine);
        let offer = engine
            .sell_contract(
                find.handle,
                &find.address,
                &Buyer {
                    wallet,
                    seq: 9,
                    now: 1_000,
                },
                find.found.price,
            )
            .unwrap();
        assert_eq!(
            sale::memo(&offer.built.tx),
            Some(crate::layout::decode(&find.address).unwrap().1)
        );
        let Secret::Salt { salt, .. } = &*engine.hit(find.handle, &find.address).unwrap().secret else {
            unreachable!()
        };
        assert_eq!(
            contract_id_xdr(&TESTNET.id, &deployer, salt),
            crate::layout::decode(&find.address).unwrap().1
        );
        assert!(
            !offer.escrow.windows(32).any(|w| w == salt),
            "the escrow never shows the salt"
        );
    }
}

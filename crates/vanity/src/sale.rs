//! The sale transactions, as raw XDR.
//!
//! - A `G` sale, its source the wallet: `Payment(wallet → payee, price)`,
//!   `CreateAccount(vanity, starting balance)`, then `SetOptions` with the
//!   vanity account as source, adding the wallet as signer of weight 1,
//!   setting the master weight to 0 and the three thresholds to 1.
//! - A `C` sale: one `Payment(wallet → payee, price)`.
//!
//! Both carry a hash memo, the 32 bytes of the address bought, and expire at
//! `max_time`. The wallet signs the unsigned envelope first;
//! [`wallet_signature`] accepts its envelope only if it is exactly the one
//! built, with the wallet's one signature.

use ed25519_dalek::{Signature, VerifyingKey};
use sha2::{Digest, Sha256};
use thiserror::Error;

use crate::xdr::{
    ASSET_TYPE_NATIVE, ENVELOPE_TYPE_TX, KEY_TYPE_ED25519, MEMO_HASH, OP_CREATE_ACCOUNT, OP_PAYMENT, OP_SET_OPTIONS,
    PRECOND_TIME, Reader, Writer,
};

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum SaleError {
    #[error("refused deal: {0}")]
    Deal(&'static str),
    #[error("not a transaction envelope")]
    Malformed,
    #[error("the signed transaction is not the one offered")]
    Tampered,
    #[error("no valid wallet signature")]
    BadSignature,
}

/// The network's minimum fee per operation, in stroops.
const MIN_FEE: u32 = 100;

/// What every sale says. Amounts are in stroops.
#[derive(Clone, Copy)]
pub struct Terms {
    pub wallet: [u8; 32],
    /// The wallet's current sequence number; the sale uses the next one.
    pub wallet_seq: i64,
    /// Receives the price.
    pub payee: [u8; 32],
    /// What is bought, and the memo: an account's key, or a contract id.
    pub item: [u8; 32],
    pub price: i64,
    pub fee_per_op: u32,
    /// Unix time after which the network refuses the transaction.
    pub max_time: u64,
}

/// A sale transaction and what every signer signs.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Built {
    /// The `Transaction` XDR.
    pub tx: Vec<u8>,
    /// `sha256(network_id ‖ ENVELOPE_TYPE_TX ‖ tx)`.
    pub hash: [u8; 32],
}

impl Built {
    pub fn new(network_id: &[u8; 32], tx: Vec<u8>) -> Self {
        let hash = Sha256::new()
            .chain_update(network_id)
            .chain_update(ENVELOPE_TYPE_TX.to_be_bytes())
            .chain_update(&tx)
            .finalize()
            .into();
        Self { tx, hash }
    }
}

impl Terms {
    /// The transaction of `ops` operations: the payment of the price, then
    /// those `write_rest` writes.
    fn build(&self, network_id: &[u8; 32], ops: u32, write_rest: impl FnOnce(&mut Writer)) -> Result<Built, SaleError> {
        let key = VerifyingKey::from_bytes(&self.wallet).map_err(|_| SaleError::Deal("wallet is not a valid key"))?;
        if key.is_weak() {
            return Err(SaleError::Deal("wallet is a weak key"));
        }
        // A wallet paying itself would get the item for free.
        if self.wallet == self.payee {
            return Err(SaleError::Deal("wallet and payee must differ"));
        }
        if self.price <= 0 {
            return Err(SaleError::Deal("price"));
        }
        // 0 means "no upper bound" on Stellar: an offer must always expire.
        if self.max_time == 0 {
            return Err(SaleError::Deal("an offer needs an expiry"));
        }
        let seq = self.wallet_seq.checked_add(1);
        let seq = seq.ok_or(SaleError::Deal("wallet sequence number is exhausted"))?;
        let fee = self.fee_per_op.checked_mul(ops).filter(|_| self.fee_per_op >= MIN_FEE);
        let fee = fee.ok_or(SaleError::Deal("fee"))?;

        let mut w = Writer::new();
        w.u32(KEY_TYPE_ED25519)
            .fixed(&self.wallet)
            .u32(fee)
            .i64(seq)
            .u32(PRECOND_TIME)
            .u64(0)
            .u64(self.max_time)
            .u32(MEMO_HASH)
            .fixed(&self.item)
            .u32(ops)
            .u32(0) // no operation source: the wallet
            .u32(OP_PAYMENT)
            .u32(KEY_TYPE_ED25519)
            .fixed(&self.payee)
            .u32(ASSET_TYPE_NATIVE)
            .i64(self.price);
        write_rest(&mut w);
        w.u32(0); // ext v0
        Ok(Built::new(network_id, w.into_bytes()))
    }
}

/// A `G` sale of the account `terms.item`. The wallet puts `starting_balance`
/// into it: at least 3 of the network's base reserves, from the latest
/// ledger, for the account and the wallet as its signer.
pub fn account(
    network_id: &[u8; 32],
    terms: &Terms,
    starting_balance: i64,
    base_reserve: i64,
) -> Result<Built, SaleError> {
    let vanity = &terms.item;
    if *vanity == terms.wallet || *vanity == terms.payee {
        return Err(SaleError::Deal("the account is neither the wallet nor the payee"));
    }
    if base_reserve <= 0 || base_reserve.checked_mul(3).is_none_or(|least| starting_balance < least) {
        return Err(SaleError::Deal("starting balance below 3 base reserves"));
    }
    terms.build(network_id, 3, |w| {
        w.u32(0) // no operation source: the wallet
            .u32(OP_CREATE_ACCOUNT)
            .u32(KEY_TYPE_ED25519)
            .fixed(vanity)
            .i64(starting_balance);
        w.u32(1) // the vanity account is the source
            .u32(KEY_TYPE_ED25519)
            .fixed(vanity)
            .u32(OP_SET_OPTIONS)
            .u32(0) // inflationDest
            .u32(0) // clearFlags
            .u32(0) // setFlags
            .u32(1)
            .u32(0) // masterWeight 0
            // Thresholds of 1. At 0 the network already refuses the master key,
            // but a SEP-10 login that sums weights would accept it: 0 meets 0.
            .u32(1)
            .u32(1) // lowThreshold 1
            .u32(1)
            .u32(1) // medThreshold 1
            .u32(1)
            .u32(1) // highThreshold 1
            .u32(0) // homeDomain
            .u32(1) // signer: the wallet, weight 1
            .u32(KEY_TYPE_ED25519)
            .fixed(&terms.wallet)
            .u32(1);
    })
}

/// A `C` sale of the contract id `terms.item`: the payment alone.
pub fn payment(network_id: &[u8; 32], terms: &Terms) -> Result<Built, SaleError> {
    terms.build(network_id, 1, |_| {})
}

/// The signature hint of a key: its last 4 bytes.
fn hint(public: &[u8; 32]) -> &[u8] {
    &public[28..]
}

/// The wallet's signature from the envelope it signed.
///
/// Accepts only `ENVELOPE_TYPE_TX`, exactly `built.tx`, and exactly one
/// signature, with the wallet's hint, that verifies strictly over
/// `built.hash`. The wallet must be the transaction's source. Exactly one:
/// Stellar refuses unused signatures (`txBAD_AUTH_EXTRA`).
pub fn wallet_signature(built: &Built, wallet: &[u8; 32], signed_envelope: &[u8]) -> Result<[u8; 64], SaleError> {
    let malformed = |_| SaleError::Malformed;
    let mut r = Reader::new(signed_envelope);
    if r.u32().map_err(malformed)? != ENVELOPE_TYPE_TX {
        return Err(SaleError::Tampered);
    }
    // Any difference from the transaction is tampering; an end before its
    // last byte is a cut envelope.
    let after_type = signed_envelope.get(4..).unwrap_or_default();
    if after_type.iter().zip(&built.tx).any(|(a, b)| a != b) {
        return Err(SaleError::Tampered);
    }
    r.fixed(built.tx.len()).map_err(malformed)?;
    if r.u32().map_err(malformed)? != 1 {
        return Err(SaleError::BadSignature);
    }
    let signed_hint: [u8; 4] = r.array().map_err(malformed)?;
    let signature = r.var(64).map_err(malformed)?;
    r.finish().map_err(malformed)?;

    let source = built.tx.get(4..36).ok_or(SaleError::BadSignature)?;
    if source != wallet || signed_hint != hint(wallet) {
        return Err(SaleError::BadSignature);
    }
    let signature: [u8; 64] = signature.try_into().map_err(|_| SaleError::BadSignature)?;
    VerifyingKey::from_bytes(wallet)
        .and_then(|key| key.verify_strict(&built.hash, &Signature::from_bytes(&signature)))
        .map_err(|_| SaleError::BadSignature)?;
    Ok(signature)
}

/// The envelope of the transaction with each key's signature, the wallet's
/// first: without any, what the wallet signs.
pub fn envelope(built: &Built, signatures: &[(&[u8; 32], &[u8; 64])]) -> Vec<u8> {
    let mut w = Writer::with_capacity(built.tx.len() + 8 + 72 * signatures.len());
    w.u32(ENVELOPE_TYPE_TX)
        .fixed(&built.tx)
        .u32(u32::try_from(signatures.len()).expect("a signature or two"));
    for (key, signature) in signatures {
        w.fixed(hint(key)).var(*signature);
    }
    w.into_bytes()
}

/// The hash memo of a transaction [`Terms::build`] wrote: the address it
/// pays for.
pub(crate) fn memo(tx: &[u8]) -> Option<[u8; 32]> {
    let mut r = Reader::new(tx);
    let source = r.u32().ok()?;
    r.array::<32>().ok()?;
    r.u32().ok()?; // fee
    r.i64().ok()?; // seqNum
    let cond = r.u32().ok()?;
    r.u64().ok()?; // minTime
    r.u64().ok()?; // maxTime
    let memo = r.u32().ok()?;
    let hash = r.array().ok()?;
    (source == KEY_TYPE_ED25519 && cond == PRECOND_TIME && memo == MEMO_HASH).then_some(hash)
}

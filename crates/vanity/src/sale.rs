//! The sale transactions as raw XDR, for the browser module.
//!
//! The byte-level twin of the test-only `handover` module, which builds the
//! same shapes, memo, time bounds and guards with `stellar-xdr`. The tests
//! hold both to identical bytes and hashes.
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
    ASSET_TYPE_NATIVE, ENVELOPE_TYPE_TX, KEY_TYPE_ED25519, MAX_SIGNATURES, MEMO_HASH, OP_CREATE_ACCOUNT, OP_PAYMENT,
    OP_SET_OPTIONS, PRECOND_TIME, Reader, Writer,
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
pub const MIN_FEE: u32 = 100;

/// A `G` sale. Amounts are in stroops.
pub struct AccountSale {
    pub wallet: [u8; 32],
    /// The wallet's current sequence number; the sale uses the next one.
    pub wallet_seq: i64,
    /// Receives the price.
    pub payee: [u8; 32],
    pub vanity: [u8; 32],
    /// Our fee.
    pub price: i64,
    /// Paid by the wallet into its new account: at least `3 × base_reserve`,
    /// the account plus the buyer's signer.
    pub starting_balance: i64,
    /// The network's base reserve, from the latest ledger header.
    pub base_reserve: i64,
    pub fee_per_op: u32,
    /// Unix time after which the network refuses the transaction.
    pub max_time: u64,
}

/// A `C` sale. Amounts are in stroops.
pub struct PaymentSale {
    pub wallet: [u8; 32],
    pub wallet_seq: i64,
    /// Receives the price.
    pub payee: [u8; 32],
    /// The contract id bought, written in the memo.
    pub item: [u8; 32],
    pub price: i64,
    pub fee_per_op: u32,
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

/// The signature hint of a key: its last 4 bytes.
pub fn hint(public: &[u8; 32]) -> [u8; 4] {
    let [.., a, b, c, d] = *public;
    [a, b, c, d]
}

/// `sha256(network_id ‖ ENVELOPE_TYPE_TX ‖ tx)`, the signature payload's hash.
pub fn tx_hash(network_id: &[u8; 32], tx: &[u8]) -> [u8; 32] {
    Sha256::new()
        .chain_update(network_id)
        .chain_update(ENVELOPE_TYPE_TX.to_be_bytes())
        .chain_update(tx)
        .finalize()
        .into()
}

/// What both sales share: the wallet as source, its next sequence number,
/// the fee, the expiry and the memo.
struct Common<'a> {
    wallet: &'a [u8; 32],
    seq: i64,
    fee_per_op: u32,
    max_time: u64,
    memo: &'a [u8; 32],
}

impl Common<'_> {
    fn check(&self) -> Result<(), SaleError> {
        let key = VerifyingKey::from_bytes(self.wallet).map_err(|_| SaleError::Deal("wallet is not a valid key"))?;
        if key.is_weak() {
            return Err(SaleError::Deal("wallet is a weak key"));
        }
        if self.seq.checked_add(1).is_none() {
            return Err(SaleError::Deal("wallet sequence number is exhausted"));
        }
        if self.fee_per_op < MIN_FEE {
            return Err(SaleError::Deal("fee below the network minimum"));
        }
        // 0 means "no upper bound" on Stellar: an offer must always expire.
        if self.max_time == 0 {
            return Err(SaleError::Deal("an offer needs an expiry"));
        }
        Ok(())
    }

    /// The transaction around `ops` operations, which `write_ops` writes,
    /// once [`Common::check`] has passed.
    fn build(&self, network_id: &[u8; 32], ops: u32, write_ops: impl FnOnce(&mut Writer)) -> Built {
        let mut w = Writer::new();
        w.u32(KEY_TYPE_ED25519)
            .fixed(self.wallet)
            .u32(self.fee_per_op.saturating_mul(ops))
            .i64(self.seq.saturating_add(1))
            .u32(PRECOND_TIME)
            .u64(0)
            .u64(self.max_time)
            .u32(MEMO_HASH)
            .fixed(self.memo)
            .u32(ops);
        write_ops(&mut w);
        w.u32(0); // ext v0
        let tx = w.into_bytes();
        Built {
            hash: tx_hash(network_id, &tx),
            tx,
        }
    }
}

/// A native payment from the transaction's source.
fn payment_op(w: &mut Writer, payee: &[u8; 32], amount: i64) {
    w.u32(0) // no operation source
        .u32(OP_PAYMENT)
        .u32(KEY_TYPE_ED25519)
        .fixed(payee)
        .u32(ASSET_TYPE_NATIVE)
        .i64(amount);
}

pub fn account(network_id: &[u8; 32], sale: &AccountSale) -> Result<Built, SaleError> {
    if sale.wallet == sale.vanity {
        return Err(SaleError::Deal("wallet and vanity must differ"));
    }
    // A wallet paying itself would get the account for free.
    if sale.payee == sale.wallet || sale.payee == sale.vanity {
        return Err(SaleError::Deal(
            "the payee must be neither the wallet nor the vanity account",
        ));
    }
    let common = Common {
        wallet: &sale.wallet,
        seq: sale.wallet_seq,
        fee_per_op: sale.fee_per_op,
        max_time: sale.max_time,
        memo: &sale.vanity,
    };
    common.check()?;
    if sale.base_reserve <= 0
        || sale
            .base_reserve
            .checked_mul(3)
            .is_none_or(|least| sale.starting_balance < least)
    {
        return Err(SaleError::Deal("starting balance below 3 base reserves"));
    }
    if sale.price <= 0 {
        return Err(SaleError::Deal("price"));
    }
    Ok(common.build(network_id, 3, |w| {
        payment_op(w, &sale.payee, sale.price);
        w.u32(0) // no operation source
            .u32(OP_CREATE_ACCOUNT)
            .u32(KEY_TYPE_ED25519)
            .fixed(&sale.vanity)
            .i64(sale.starting_balance);
        w.u32(1) // the vanity account is the source
            .u32(KEY_TYPE_ED25519)
            .fixed(&sale.vanity)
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
            .fixed(&sale.wallet)
            .u32(1);
    }))
}

pub fn payment(network_id: &[u8; 32], sale: &PaymentSale) -> Result<Built, SaleError> {
    if sale.wallet == sale.payee {
        return Err(SaleError::Deal("wallet and payee must differ"));
    }
    let common = Common {
        wallet: &sale.wallet,
        seq: sale.wallet_seq,
        fee_per_op: sale.fee_per_op,
        max_time: sale.max_time,
        memo: &sale.item,
    };
    common.check()?;
    if sale.price <= 0 {
        return Err(SaleError::Deal("price"));
    }
    Ok(common.build(network_id, 1, |w| payment_op(w, &sale.payee, sale.price)))
}

/// The envelope the wallet signs: `ENVELOPE_TYPE_TX`, the transaction, no
/// signature.
pub fn unsigned_envelope(built: &Built) -> Vec<u8> {
    let mut w = Writer::with_capacity(built.tx.len() + 8);
    w.u32(ENVELOPE_TYPE_TX).fixed(&built.tx).u32(0);
    w.into_bytes()
}

/// The wallet's signature from the envelope it signed.
///
/// Accepts only `ENVELOPE_TYPE_TX`, exactly `built.tx`, and exactly one
/// signature, with the wallet's hint, that verifies strictly over
/// `built.hash`. The wallet must be the transaction's source. Exactly one:
/// Stellar refuses unused signatures (`txBAD_AUTH_EXTRA`).
pub fn wallet_signature(built: &Built, wallet: &[u8; 32], signed_envelope: &[u8]) -> Result<[u8; 64], SaleError> {
    let mut r = Reader::new(signed_envelope);
    if r.u32().map_err(|_| SaleError::Malformed)? != ENVELOPE_TYPE_TX {
        return Err(SaleError::Tampered);
    }
    // Any difference from the transaction is tampering; an end before its
    // last byte is a cut envelope.
    let after_type = signed_envelope.get(4..).unwrap_or_default();
    if after_type.iter().zip(&built.tx).any(|(a, b)| a != b) {
        return Err(SaleError::Tampered);
    }
    r.fixed(built.tx.len()).map_err(|_| SaleError::Malformed)?;
    let count = r.count(MAX_SIGNATURES).map_err(|_| SaleError::Malformed)?;
    let mut signatures = Vec::with_capacity(1);
    for _ in 0..count {
        let hint = r.array::<4>().map_err(|_| SaleError::Malformed)?;
        let signature = r.var(64).map_err(|_| SaleError::Malformed)?;
        signatures.push((hint, signature));
    }
    r.finish().map_err(|_| SaleError::Malformed)?;
    let [(signature_hint, signature)] = signatures.as_slice() else {
        return Err(SaleError::BadSignature);
    };
    let source = built.tx.get(4..36).ok_or(SaleError::BadSignature)?;
    if source != wallet || *signature_hint != hint(wallet) {
        return Err(SaleError::BadSignature);
    }
    let signature: [u8; 64] = (*signature).try_into().map_err(|_| SaleError::BadSignature)?;
    VerifyingKey::from_bytes(wallet)
        .and_then(|key| key.verify_strict(&built.hash, &Signature::from_bytes(&signature)))
        .map_err(|_| SaleError::BadSignature)?;
    Ok(signature)
}

/// The envelope to submit: the transaction and its `(hint, signature)`
/// pairs, the wallet's first. At most 20, the XDR limit.
pub fn envelope(built: &Built, signatures: &[([u8; 4], [u8; 64])]) -> Result<Vec<u8>, SaleError> {
    let count = u32::try_from(signatures.len())
        .ok()
        .filter(|&n| n <= MAX_SIGNATURES)
        .ok_or(SaleError::Deal("too many signatures"))?;
    let mut w = Writer::with_capacity(built.tx.len() + 8 + 72 * signatures.len());
    w.u32(ENVELOPE_TYPE_TX).fixed(&built.tx).u32(count);
    for (hint, signature) in signatures {
        w.fixed(hint).var(signature);
    }
    Ok(w.into_bytes())
}

/// The hash memo of a transaction [`Common::build`] wrote: the address it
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

#[cfg(test)]
mod tests {
    use ed25519_dalek::{Signer, SigningKey};
    use stellar_xdr::{Limits, ReadXdr, TransactionEnvelope, WriteXdr};

    use super::*;
    use crate::contract::network_id;
    use crate::handover::{self, AccountDeal, HandoverError, Offer, PaymentDeal, XLM};
    use crate::key::{VanityKey, random_scalar};

    fn signing() -> SigningKey {
        let mut seed = [0u8; 32];
        crate::random::fill(&mut seed).unwrap();
        SigningKey::from_bytes(&seed)
    }

    fn account_deal(sale: &AccountSale) -> AccountDeal {
        AccountDeal {
            wallet: sale.wallet,
            wallet_seq: sale.wallet_seq,
            payee: sale.payee,
            vanity: sale.vanity,
            price: sale.price,
            starting_balance: sale.starting_balance,
            base_reserve: sale.base_reserve,
            fee_per_op: sale.fee_per_op,
            max_time: sale.max_time,
        }
    }

    fn payment_deal(sale: &PaymentSale) -> PaymentDeal {
        PaymentDeal {
            wallet: sale.wallet,
            wallet_seq: sale.wallet_seq,
            payee: sale.payee,
            item: sale.item,
            price: sale.price,
            fee_per_op: sale.fee_per_op,
            max_time: sale.max_time,
        }
    }

    fn envelope_bytes(base64: &str) -> Vec<u8> {
        TransactionEnvelope::from_xdr_base64(base64, Limits::none())
            .unwrap()
            .to_xdr(Limits::none())
            .unwrap()
    }

    /// Our bytes are the offer's at every step: the transaction, its hash, the
    /// unsigned envelope, the wallet's signature read back, and the envelope
    /// to submit with `ours` added.
    fn same_as_offer(built: &Built, offer: &Offer, wallet: &SigningKey, ours: &[([u8; 32], [u8; 64])]) {
        assert_eq!(built.tx, offer.tx.to_xdr(Limits::none()).unwrap());
        assert_eq!(built.hash, offer.hash);
        assert_eq!(unsigned_envelope(built), envelope_bytes(&offer.unsigned_xdr));

        let public = wallet.verifying_key().to_bytes();
        let signed = envelope(built, &[(hint(&public), wallet.sign(&built.hash).to_bytes())]).unwrap();
        let signed_base64 = TransactionEnvelope::from_xdr(&signed, Limits::none())
            .unwrap()
            .to_xdr_base64(Limits::none())
            .unwrap();
        let theirs = handover::wallet_signature(offer, &signed_base64).unwrap();
        let signature = wallet_signature(built, &public, &signed).unwrap();
        assert_eq!(theirs.signature.0.as_slice(), signature);

        let mut signatures = vec![(hint(&public), signature)];
        signatures.extend(ours.iter().map(|(key, s)| (hint(key), *s)));
        assert_eq!(
            envelope(built, &signatures).unwrap(),
            envelope_bytes(&handover::finalize(offer, theirs, ours).unwrap())
        );
    }

    #[test]
    fn account_sale_is_the_handover_offer() {
        let id = network_id("Test SDF Network ; September 2015");
        let wallet = signing();
        let vanity = VanityKey::new(random_scalar().unwrap()).unwrap();
        let sale = AccountSale {
            wallet: wallet.verifying_key().to_bytes(),
            wallet_seq: 41,
            payee: signing().verifying_key().to_bytes(),
            vanity: vanity.public(),
            price: 25 * XLM,
            starting_balance: 2 * XLM,
            base_reserve: XLM / 2,
            fee_per_op: 1000,
            max_time: 1_900_000_000,
        };
        let built = account(&id, &sale).unwrap();
        let offer = handover::account_offer(&id, &account_deal(&sale)).unwrap();
        let vanity_signature = vanity.sign(&built.hash).unwrap();
        same_as_offer(&built, &offer, &wallet, &[(vanity.public(), vanity_signature)]);
    }

    #[test]
    fn payment_sale_is_the_handover_offer() {
        let id = network_id("Public Global Stellar Network ; September 2015");
        let wallet = signing();
        let sale = PaymentSale {
            wallet: wallet.verifying_key().to_bytes(),
            wallet_seq: 7_700_000_123_456,
            payee: signing().verifying_key().to_bytes(),
            item: [9u8; 32],
            price: 5 * XLM,
            fee_per_op: MIN_FEE,
            max_time: 1_900_000_000,
        };
        let built = payment(&id, &sale).unwrap();
        let offer = handover::payment_offer(&id, &payment_deal(&sale)).unwrap();
        same_as_offer(&built, &offer, &wallet, &[]);
    }

    #[test]
    fn refuses_the_deals_handover_refuses() {
        let id = network_id("Test SDF Network ; September 2015");
        let wallet = signing().verifying_key().to_bytes();
        let payee = signing().verifying_key().to_bytes();
        let vanity = signing().verifying_key().to_bytes();
        let not_a_point = (2u8..)
            .map(|b| {
                let mut key = [0u8; 32];
                key[0] = b;
                key
            })
            .find(|key| VerifyingKey::from_bytes(key).is_err())
            .unwrap();
        let mut identity = [0u8; 32];
        identity[0] = 1;

        let base = AccountSale {
            wallet,
            wallet_seq: 1,
            payee,
            vanity,
            price: 25 * XLM,
            starting_balance: 3 * XLM / 2,
            base_reserve: XLM / 2,
            fee_per_op: MIN_FEE,
            max_time: 1_900_000_000,
        };
        assert!(account(&id, &base).is_ok());
        let accounts = [
            ("the wallet buys itself", AccountSale { vanity: wallet, ..base }),
            ("the wallet pays itself", AccountSale { payee: wallet, ..base }),
            ("the account pays for itself", AccountSale { payee: vanity, ..base }),
            (
                "below 3 base reserves",
                AccountSale {
                    starting_balance: 3 * XLM / 2 - 1,
                    ..base
                },
            ),
            (
                "no base reserve",
                AccountSale {
                    base_reserve: 0,
                    ..base
                },
            ),
            ("free", AccountSale { price: 0, ..base }),
            ("negative price", AccountSale { price: -XLM, ..base }),
            ("never expires", AccountSale { max_time: 0, ..base }),
            ("fee below minimum", AccountSale { fee_per_op: 99, ..base }),
            (
                "sequence exhausted",
                AccountSale {
                    wallet_seq: i64::MAX,
                    ..base
                },
            ),
            (
                "wallet not a point",
                AccountSale {
                    wallet: not_a_point,
                    ..base
                },
            ),
            (
                "weak wallet",
                AccountSale {
                    wallet: [0; 32],
                    ..base
                },
            ),
            (
                "identity wallet",
                AccountSale {
                    wallet: identity,
                    ..base
                },
            ),
        ];
        for (name, sale) in &accounts {
            assert!(matches!(account(&id, sale), Err(SaleError::Deal(_))), "{name}");
            assert!(
                matches!(
                    handover::account_offer(&id, &account_deal(sale)),
                    Err(HandoverError::Deal(_))
                ),
                "{name}"
            );
        }

        let base = PaymentSale {
            wallet,
            wallet_seq: 1,
            payee,
            item: [9; 32],
            price: 5 * XLM,
            fee_per_op: MIN_FEE,
            max_time: 1_900_000_000,
        };
        assert!(payment(&id, &base).is_ok());
        let payments = [
            ("the wallet pays itself", PaymentSale { payee: wallet, ..base }),
            ("free", PaymentSale { price: 0, ..base }),
            ("never expires", PaymentSale { max_time: 0, ..base }),
            ("fee below minimum", PaymentSale { fee_per_op: 99, ..base }),
            (
                "sequence exhausted",
                PaymentSale {
                    wallet_seq: i64::MAX,
                    ..base
                },
            ),
            (
                "weak wallet",
                PaymentSale {
                    wallet: [0; 32],
                    ..base
                },
            ),
        ];
        for (name, sale) in &payments {
            assert!(matches!(payment(&id, sale), Err(SaleError::Deal(_))), "{name}");
            assert!(
                matches!(
                    handover::payment_offer(&id, &payment_deal(sale)),
                    Err(HandoverError::Deal(_))
                ),
                "{name}"
            );
        }
    }
}

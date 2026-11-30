//! The sale transactions built with `stellar-xdr`: the reference the tests of
//! [`crate::sale`], [`crate::gate`] and [`crate::engine`] compare against, byte
//! for byte. The shipped code never uses it.
//!
//! A `G` sale is one atomic transaction, its source the buyer's wallet:
//! 1. `Payment(wallet → payee, price)`, our fee;
//! 2. `CreateAccount(vanity, starting balance)`, funded by the wallet itself;
//! 3. `SetOptions(source = vanity, signer = wallet weight 1, master weight 0,
//!    thresholds 1)`.
//!
//! It all happens or nothing does. `CreateAccount` fails on an existing
//! account, which makes it the final "not activated" check. We send no XLM
//! and hold no account: the only key on our side is the vanity key, which
//! signs operation 3. The wallet signs the unsigned offer first.
//!
//! A `C` sale is a plain `Payment(wallet → payee)`; the salt is revealed once
//! it succeeds.
//!
//! Every sale carries a hash memo: the 32 raw bytes of the address it pays
//! for (the account's public key, or the contract id). The chain itself is
//! then the sales ledger: each payment to the payee names what it bought.

use ed25519_dalek::VerifyingKey;
use sha2::{Digest, Sha256};
use stellar_xdr::{
    AccountId, Asset, CreateAccountOp, DecoratedSignature, Hash, Limits, Memo, MuxedAccount, Operation, OperationBody,
    PaymentOp, Preconditions, PublicKey, ReadXdr, SequenceNumber, SetOptionsOp, Signature, SignatureHint,
    Signer as XdrSigner, SignerKey, TimeBounds, TimePoint, Transaction, TransactionEnvelope, TransactionExt,
    TransactionSignaturePayload, TransactionSignaturePayloadTaggedTransaction, TransactionV1Envelope, Uint256,
    WriteXdr,
};
use thiserror::Error;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum HandoverError {
    #[error("refused deal: {0}")]
    Deal(&'static str),
    #[error("not a transaction envelope")]
    Malformed,
    #[error("the signed transaction is not the one offered")]
    Tampered,
    #[error("no valid wallet signature")]
    BadSignature,
}

pub use crate::amount::XLM;

pub struct Offer {
    pub tx: Transaction,
    pub hash: [u8; 32],
    /// Base64 envelope with no signature, for the wallet.
    pub unsigned_xdr: String,
    pub wallet: [u8; 32],
}

pub struct AccountDeal {
    pub wallet: [u8; 32],
    /// The wallet's current sequence number; the offer uses the next one.
    pub wallet_seq: i64,
    /// Receives the price.
    pub payee: [u8; 32],
    pub vanity: [u8; 32],
    /// Our fee.
    pub price: i64,
    /// Paid by the wallet into its new account: at least `3 × base_reserve`,
    /// the account plus the buyer's signer.
    pub starting_balance: i64,
    /// The network's base reserve, read from the latest ledger header.
    pub base_reserve: i64,
    pub fee_per_op: u32,
    /// Unix time after which the network refuses the transaction.
    pub max_time: u64,
}

pub struct PaymentDeal {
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

fn muxed(key: &[u8; 32]) -> MuxedAccount {
    MuxedAccount::Ed25519(Uint256(*key))
}

fn account(key: &[u8; 32]) -> AccountId {
    AccountId(PublicKey::PublicKeyTypeEd25519(Uint256(*key)))
}

/// The network's minimum fee per operation, in stroops.
pub const MIN_FEE: u32 = 100;

fn check_common(wallet: &[u8; 32], seq: i64, fee_per_op: u32, max_time: u64) -> Result<(), HandoverError> {
    let key = VerifyingKey::from_bytes(wallet).map_err(|_| HandoverError::Deal("wallet is not a valid key"))?;
    if key.is_weak() {
        return Err(HandoverError::Deal("wallet is a weak key"));
    }
    if seq.checked_add(1).is_none() {
        return Err(HandoverError::Deal("wallet sequence number is exhausted"));
    }
    if fee_per_op < MIN_FEE {
        return Err(HandoverError::Deal("fee below the network minimum"));
    }
    // 0 means "no upper bound" on Stellar: an offer must always expire.
    if max_time == 0 {
        return Err(HandoverError::Deal("an offer needs an expiry"));
    }
    Ok(())
}

fn transaction(
    wallet: &[u8; 32],
    seq: i64,
    fee_per_op: u32,
    max_time: u64,
    item: &[u8; 32],
    ops: Vec<Operation>,
) -> Transaction {
    Transaction {
        source_account: muxed(wallet),
        fee: fee_per_op.saturating_mul(ops.len() as u32),
        seq_num: SequenceNumber(seq + 1),
        cond: Preconditions::Time(TimeBounds {
            min_time: TimePoint(0),
            max_time: TimePoint(max_time),
        }),
        memo: Memo::Hash(Hash(*item)),
        operations: ops.try_into().expect("at most 100 operations"),
        ext: TransactionExt::V0,
    }
}

/// `sha256(network_id ‖ ENVELOPE_TYPE_TX ‖ tx)`, what every signer signs.
pub fn tx_hash(network_id: &[u8; 32], tx: &Transaction) -> [u8; 32] {
    let payload = TransactionSignaturePayload {
        network_id: Hash(*network_id),
        tagged_transaction: TransactionSignaturePayloadTaggedTransaction::Tx(tx.clone()),
    };
    Sha256::digest(payload.to_xdr(Limits::none()).expect("payload encodes")).into()
}

fn offer(network_id: &[u8; 32], wallet: [u8; 32], tx: Transaction) -> Offer {
    let hash = tx_hash(network_id, &tx);
    let envelope = TransactionEnvelope::Tx(TransactionV1Envelope {
        tx: tx.clone(),
        signatures: Default::default(),
    });
    let unsigned_xdr = envelope.to_xdr_base64(Limits::none()).expect("envelope encodes");
    Offer {
        tx,
        hash,
        unsigned_xdr,
        wallet,
    }
}

pub fn account_offer(network_id: &[u8; 32], deal: &AccountDeal) -> Result<Offer, HandoverError> {
    if deal.wallet == deal.vanity {
        return Err(HandoverError::Deal("wallet and vanity must differ"));
    }
    // A wallet paying itself would get the account for free.
    if deal.payee == deal.wallet || deal.payee == deal.vanity {
        return Err(HandoverError::Deal(
            "the payee must be neither the wallet nor the vanity account",
        ));
    }
    check_common(&deal.wallet, deal.wallet_seq, deal.fee_per_op, deal.max_time)?;
    if deal.base_reserve <= 0 || deal.starting_balance < 3 * deal.base_reserve {
        return Err(HandoverError::Deal("starting balance below 3 base reserves"));
    }
    if deal.price <= 0 {
        return Err(HandoverError::Deal("price"));
    }
    let ops = vec![
        Operation {
            source_account: None,
            body: OperationBody::Payment(PaymentOp {
                destination: muxed(&deal.payee),
                asset: Asset::Native,
                amount: deal.price,
            }),
        },
        Operation {
            source_account: None,
            body: OperationBody::CreateAccount(CreateAccountOp {
                destination: account(&deal.vanity),
                starting_balance: deal.starting_balance,
            }),
        },
        Operation {
            source_account: Some(muxed(&deal.vanity)),
            body: OperationBody::SetOptions(SetOptionsOp {
                inflation_dest: None,
                clear_flags: None,
                set_flags: None,
                master_weight: Some(0),
                low_threshold: Some(1),
                med_threshold: Some(1),
                high_threshold: Some(1),
                home_domain: None,
                signer: Some(XdrSigner {
                    key: SignerKey::Ed25519(Uint256(deal.wallet)),
                    weight: 1,
                }),
            }),
        },
    ];
    Ok(offer(
        network_id,
        deal.wallet,
        transaction(
            &deal.wallet,
            deal.wallet_seq,
            deal.fee_per_op,
            deal.max_time,
            &deal.vanity,
            ops,
        ),
    ))
}

pub fn payment_offer(network_id: &[u8; 32], deal: &PaymentDeal) -> Result<Offer, HandoverError> {
    if deal.wallet == deal.payee {
        return Err(HandoverError::Deal("wallet and payee must differ"));
    }
    check_common(&deal.wallet, deal.wallet_seq, deal.fee_per_op, deal.max_time)?;
    if deal.price <= 0 {
        return Err(HandoverError::Deal("price"));
    }
    let ops = vec![Operation {
        source_account: None,
        body: OperationBody::Payment(PaymentOp {
            destination: muxed(&deal.payee),
            asset: Asset::Native,
            amount: deal.price,
        }),
    }];
    Ok(offer(
        network_id,
        deal.wallet,
        transaction(
            &deal.wallet,
            deal.wallet_seq,
            deal.fee_per_op,
            deal.max_time,
            &deal.item,
            ops,
        ),
    ))
}

fn hint(public: &[u8; 32]) -> SignatureHint {
    SignatureHint(public[28..].try_into().expect("4 bytes"))
}

pub fn decorated(public: &[u8; 32], signature: [u8; 64]) -> DecoratedSignature {
    DecoratedSignature {
        hint: hint(public),
        signature: Signature(signature.to_vec().try_into().expect("64 bytes")),
    }
}

/// One valid wallet signature on exactly the offered transaction.
///
/// Exactly one: Stellar refuses unused signatures (`txBAD_AUTH_EXTRA`), and
/// an envelope holds at most 20.
pub fn wallet_signature(offer: &Offer, signed_xdr: &str) -> Result<DecoratedSignature, HandoverError> {
    let envelope = TransactionEnvelope::from_xdr_base64(
        signed_xdr.trim(),
        Limits {
            depth: 500,
            len: 100_000,
        },
    )
    .map_err(|_| HandoverError::Malformed)?;
    let TransactionEnvelope::Tx(envelope) = envelope else {
        return Err(HandoverError::Tampered);
    };
    if envelope.tx != offer.tx {
        return Err(HandoverError::Tampered);
    }
    let verifying = VerifyingKey::from_bytes(&offer.wallet).map_err(|_| HandoverError::BadSignature)?;
    let wanted = hint(&offer.wallet);
    envelope
        .signatures
        .iter()
        .filter(|s| s.hint == wanted)
        .find(|s| {
            <[u8; 64]>::try_from(s.signature.0.as_slice())
                .map(|bytes| {
                    verifying
                        .verify_strict(&offer.hash, &ed25519_dalek::Signature::from_bytes(&bytes))
                        .is_ok()
                })
                .unwrap_or(false)
        })
        .cloned()
        .ok_or(HandoverError::BadSignature)
}

/// The envelope to submit: the wallet's signature plus ours.
pub fn finalize(
    offer: &Offer,
    wallet: DecoratedSignature,
    ours: &[([u8; 32], [u8; 64])],
) -> Result<String, HandoverError> {
    let mut signatures = vec![wallet];
    signatures.extend(ours.iter().map(|(public, signature)| decorated(public, *signature)));
    let signatures = signatures
        .try_into()
        .map_err(|_| HandoverError::Deal("too many signatures"))?;
    TransactionEnvelope::Tx(TransactionV1Envelope {
        tx: offer.tx.clone(),
        signatures,
    })
    .to_xdr_base64(Limits::none())
    .map_err(|_| HandoverError::Malformed)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::contract::network_id;
    use crate::key::{VanityKey, random_scalar};
    use ed25519_dalek::{Signer, SigningKey, Verifier};

    fn signing() -> SigningKey {
        let mut seed = [0u8; 32];
        crate::random::fill(&mut seed).unwrap();
        SigningKey::from_bytes(&seed)
    }

    fn sign_envelope(offer: &Offer, key: &SigningKey) -> String {
        signed_by(offer, &[key])
    }

    fn signed_by(offer: &Offer, keys: &[&SigningKey]) -> String {
        let signatures: Vec<DecoratedSignature> = keys
            .iter()
            .map(|k| decorated(&k.verifying_key().to_bytes(), k.sign(&offer.hash).to_bytes()))
            .collect();
        TransactionEnvelope::Tx(TransactionV1Envelope {
            tx: offer.tx.clone(),
            signatures: signatures.try_into().unwrap(),
        })
        .to_xdr_base64(Limits::none())
        .unwrap()
    }

    #[test]
    fn account_sale_round_trip() {
        let id = network_id("Test SDF Network ; September 2015");
        let wallet = signing();
        let vanity = VanityKey::new(random_scalar().unwrap()).unwrap();
        let payee = signing().verifying_key().to_bytes();
        let deal = AccountDeal {
            wallet: wallet.verifying_key().to_bytes(),
            wallet_seq: 41,
            payee,
            vanity: vanity.public(),
            price: 25 * XLM,
            starting_balance: 2 * XLM,
            base_reserve: XLM / 2,
            fee_per_op: 1000,
            max_time: 1_900_000_000,
        };
        let offer = account_offer(&id, &deal).unwrap();
        assert_eq!(offer.tx.operations.len(), 3);
        let OperationBody::Payment(payment) = &offer.tx.operations[0].body else {
            panic!("the first operation is the payment");
        };
        assert_eq!(payment.destination, muxed(&payee));
        // The memo names the account bought.
        assert_eq!(offer.tx.memo, Memo::Hash(Hash(vanity.public())));
        // The wallet funds the account: no other source in the transaction.
        assert!(offer.tx.operations[..2].iter().all(|op| op.source_account.is_none()));
        assert_eq!(offer.tx.seq_num, SequenceNumber(42));
        assert_eq!(offer.tx.fee, 3000);
        let envelope = TransactionEnvelope::from_xdr_base64(&offer.unsigned_xdr, Limits::none()).unwrap();
        assert_eq!(envelope.hash(id).unwrap(), offer.hash);

        // Twenty copies of the wallet's signature: one is kept, none panics.
        let signed = signed_by(&offer, &[&wallet; 20]);
        let sig = wallet_signature(&offer, &signed).unwrap();
        let fin = finalize(&offer, sig, &[(vanity.public(), vanity.sign(&offer.hash).unwrap())]).unwrap();
        let TransactionEnvelope::Tx(env) = TransactionEnvelope::from_xdr_base64(&fin, Limits::none()).unwrap() else {
            panic!("v1 envelope");
        };
        assert_eq!(env.signatures.len(), 2);
        for (public, s) in [deal.wallet, vanity.public()].iter().zip(env.signatures.iter()) {
            let bytes: [u8; 64] = s.signature.0.as_slice().try_into().unwrap();
            VerifyingKey::from_bytes(public)
                .unwrap()
                .verify(&offer.hash, &ed25519_dalek::Signature::from_bytes(&bytes))
                .unwrap();
        }
    }

    #[test]
    fn refuses_tampering_and_strangers() {
        let id = network_id("Test SDF Network ; September 2015");
        let wallet = signing();
        let deal = PaymentDeal {
            wallet: wallet.verifying_key().to_bytes(),
            wallet_seq: 1,
            payee: signing().verifying_key().to_bytes(),
            item: [9u8; 32],
            price: 5 * XLM,
            fee_per_op: 100,
            max_time: 1_900_000_000,
        };
        let offer = payment_offer(&id, &deal).unwrap();
        assert_eq!(offer.tx.memo, Memo::Hash(Hash([9u8; 32])));

        let stranger = sign_envelope(&offer, &signing());
        assert_eq!(wallet_signature(&offer, &stranger), Err(HandoverError::BadSignature));

        let mut cheaper = payment_offer(&id, &PaymentDeal { price: 1, ..deal }).unwrap();
        cheaper.wallet = offer.wallet;
        let tampered = sign_envelope(&cheaper, &wallet);
        assert_eq!(wallet_signature(&offer, &tampered), Err(HandoverError::Tampered));

        assert_eq!(wallet_signature(&offer, "garbage"), Err(HandoverError::Malformed));
        assert!(wallet_signature(&offer, &sign_envelope(&offer, &wallet)).is_ok());
    }

    #[test]
    fn refuses_bad_deals() {
        let id = network_id("Test SDF Network ; September 2015");
        let base = || AccountDeal {
            wallet: signing().verifying_key().to_bytes(),
            wallet_seq: 1,
            payee: signing().verifying_key().to_bytes(),
            vanity: signing().verifying_key().to_bytes(),
            price: 25 * XLM,
            starting_balance: 2 * XLM,
            base_reserve: XLM / 2,
            fee_per_op: MIN_FEE,
            max_time: 1_900_000_000,
        };
        assert!(account_offer(&id, &base()).is_ok());
        let wallet = signing().verifying_key().to_bytes();
        assert!(matches!(
            account_offer(
                &id,
                &AccountDeal {
                    wallet,
                    payee: wallet,
                    ..base()
                }
            ),
            Err(HandoverError::Deal(_))
        ));
        let refused = |deal: AccountDeal| matches!(account_offer(&id, &deal), Err(HandoverError::Deal(_)));
        assert!(refused(AccountDeal {
            starting_balance: 3 * XLM / 2 - 1,
            ..base()
        }));
        assert!(refused(AccountDeal { price: 0, ..base() }));
        assert!(refused(AccountDeal { max_time: 0, ..base() }));
        assert!(refused(AccountDeal {
            fee_per_op: 99,
            ..base()
        }));
        assert!(refused(AccountDeal {
            wallet_seq: i64::MAX,
            ..base()
        }));
        assert!(refused(AccountDeal {
            wallet: [0u8; 32],
            ..base()
        }));
        let mut identity = [0u8; 32];
        identity[0] = 1;
        assert!(refused(AccountDeal {
            wallet: identity,
            ..base()
        }));
    }
}

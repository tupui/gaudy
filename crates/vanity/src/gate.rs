//! The `C` release: the salt of a contract address stays sealed until its
//! payment succeeds.
//!
//! [`seal_contract`] seals the salt with the sale it belongs to: the deployer,
//! the network, the wallet and the payment transaction. [`release`] gives the
//! salt back only for the wallet's signed envelope of that transaction, a
//! successful result, and a salt that makes the contract id the payment's memo
//! names.
//!
//! What it cannot check: that `result` comes from the chain. A script that
//! calls `release` with a forged success result gets the salt. That risk is
//! accepted and stated in docs/security.md. Nor can it release only once: the
//! page deletes the escrow after a release.

use sha2::{Digest, Sha256};
use thiserror::Error;
use zeroize::Zeroizing;

use crate::contract::{Deployer, preimage};
use crate::escrow;
use crate::sale::{self, Built, SaleError};
use crate::xdr::{self, Outcome, Reader, Writer, XdrError};

#[derive(Clone, Copy, Debug, Error, PartialEq, Eq)]
pub enum GateError {
    #[error("the escrow does not open")]
    Escrow,
    #[error(transparent)]
    Sale(#[from] SaleError),
    #[error("the salt is not the one of the contract paid for")]
    Mismatch,
    #[error("unreadable transaction result: {0}")]
    Result(XdrError),
    #[error("the payment did not succeed")]
    Failed,
}

const DEPLOYER_ACCOUNT: u32 = 0;
const DEPLOYER_CONTRACT: u32 = 1;

/// The escrow for the salt of a `C` sale, `built` being its payment from
/// `wallet`. The plaintext is `salt ‖ deployer ‖ network_id ‖ wallet ‖ tx`, in
/// XDR, zeroized once sealed.
pub fn seal_contract(
    key: &[u8; 32],
    salt: &[u8; 32],
    deployer: &Deployer,
    network_id: &[u8; 32],
    built: &Built,
    wallet: &[u8; 32],
) -> Vec<u8> {
    let (kind, id) = match deployer {
        Deployer::Account(public) => (DEPLOYER_ACCOUNT, public),
        Deployer::Contract(id) => (DEPLOYER_CONTRACT, id),
    };
    let mut w = Writer::with_capacity(32 + 36 + 32 + 32 + 4 + built.tx.len());
    w.fixed(salt)
        .u32(kind)
        .fixed(id)
        .fixed(network_id)
        .fixed(wallet)
        .var(&built.tx);
    let plaintext = Zeroizing::new(w.into_bytes());
    escrow::seal(key, &plaintext)
}

/// What an escrow holds. No `Debug`: it holds the salt.
struct Sealed {
    salt: Zeroizing<[u8; 32]>,
    deployer: Deployer,
    network_id: [u8; 32],
    wallet: [u8; 32],
    built: Built,
}

impl Sealed {
    fn read(plaintext: &[u8]) -> Result<Self, XdrError> {
        let mut r = Reader::new(plaintext);
        let salt = Zeroizing::new(r.array()?);
        let deployer = match r.u32()? {
            DEPLOYER_ACCOUNT => Deployer::Account(r.array()?),
            DEPLOYER_CONTRACT => Deployer::Contract(r.array()?),
            _ => return Err(XdrError::Unexpected("deployer")),
        };
        let network_id = r.array()?;
        let wallet = r.array()?;
        let tx = r.var(u32::MAX)?.to_vec();
        r.finish()?;
        Ok(Self {
            salt,
            deployer,
            network_id,
            wallet,
            built: Built {
                hash: sale::tx_hash(&network_id, &tx),
                tx,
            },
        })
    }
}

/// The salt, if `envelope` is the sealed transaction carrying a valid wallet
/// signature and `result` (`getTransaction` `resultXdr`) is a success.
///
/// `result` is taken on trust: a forged success gets the salt (see the
/// module documentation).
pub fn release(key: &[u8; 32], escrow: &[u8], envelope: &[u8], result: &[u8]) -> Result<[u8; 32], GateError> {
    let plaintext = Zeroizing::new(escrow::open(key, escrow).map_err(|_| GateError::Escrow)?);
    let sealed = Sealed::read(&plaintext).map_err(|_| GateError::Escrow)?;
    sale::wallet_signature(&sealed.built, &sealed.wallet, envelope)?;
    let pre = Zeroizing::new(preimage(&sealed.network_id, &sealed.deployer, &sealed.salt));
    let contract_id: [u8; 32] = Sha256::digest(pre.as_slice()).into();
    if sale::memo(&sealed.built.tx) != Some(contract_id) {
        return Err(GateError::Mismatch);
    }
    match xdr::outcome(result).map_err(GateError::Result)? {
        Outcome::Success { .. } => Ok(*sealed.salt),
        Outcome::Failed { .. } => Err(GateError::Failed),
    }
}

#[cfg(test)]
mod tests {
    use ed25519_dalek::{Signer, SigningKey};
    use stellar_xdr::{
        Asset, DecoratedSignature, FeeBumpTransaction, FeeBumpTransactionEnvelope, FeeBumpTransactionExt,
        FeeBumpTransactionInnerTx, Limits, MuxedAccount, Operation, OperationBody, OperationResult, OperationResultTr,
        PaymentOp, PaymentResult, ReadXdr, SetOptionsOp, Signer as XdrSigner, SignerKey, Transaction,
        TransactionEnvelope, TransactionResult, TransactionResultExt, TransactionResultResult, TransactionV1Envelope,
        Uint256, VecM, WriteXdr,
    };

    use super::*;
    use crate::contract::{contract_id_xdr, network_id};
    use crate::handover::{self, AccountDeal, PaymentDeal, XLM};
    use crate::sale::{AccountSale, PaymentSale};

    fn random() -> [u8; 32] {
        let mut bytes = [0u8; 32];
        crate::random::fill(&mut bytes).unwrap();
        bytes
    }

    fn public(key: &SigningKey) -> [u8; 32] {
        key.verifying_key().to_bytes()
    }

    /// `tx` signed by each of `signers`, each under its own hint.
    fn signed_by(id: &[u8; 32], tx: &Transaction, signers: &[&SigningKey]) -> Vec<u8> {
        let pairs: Vec<_> = signers.iter().map(|k| (*k, *k)).collect();
        signed_as(id, tx, &pairs)
    }

    /// `tx` with one signature per `(key named by the hint, key that signs)`.
    fn signed_as(id: &[u8; 32], tx: &Transaction, signers: &[(&SigningKey, &SigningKey)]) -> Vec<u8> {
        let hash = handover::tx_hash(id, tx);
        let signatures: Vec<DecoratedSignature> = signers
            .iter()
            .map(|(hinted, signer)| handover::decorated(&public(hinted), signer.sign(&hash).to_bytes()))
            .collect();
        TransactionEnvelope::Tx(TransactionV1Envelope {
            tx: tx.clone(),
            signatures: signatures.try_into().unwrap(),
        })
        .to_xdr(Limits::none())
        .unwrap()
    }

    fn changed(tx: &Transaction, change: impl FnOnce(&mut Vec<Operation>)) -> Transaction {
        let mut ops = tx.operations.to_vec();
        change(&mut ops);
        Transaction {
            operations: ops.try_into().unwrap(),
            ..tx.clone()
        }
    }

    fn first_payment(ops: &mut [Operation]) -> &mut PaymentOp {
        match &mut ops[0].body {
            OperationBody::Payment(payment) => payment,
            _ => panic!("a sale starts with its payment"),
        }
    }

    /// The wallet's envelope wrapped in a fee bump it also signs.
    fn fee_bump(id: &[u8; 32], inner: &[u8], wallet: &SigningKey) -> Vec<u8> {
        let TransactionEnvelope::Tx(inner) = TransactionEnvelope::from_xdr(inner, Limits::none()).unwrap() else {
            panic!("a v1 envelope");
        };
        let tx = FeeBumpTransaction {
            fee_source: MuxedAccount::Ed25519(Uint256(public(wallet))),
            fee: 10_000,
            inner_tx: FeeBumpTransactionInnerTx::Tx(inner),
            ext: FeeBumpTransactionExt::V0,
        };
        let hash = TransactionEnvelope::TxFeeBump(FeeBumpTransactionEnvelope {
            tx: tx.clone(),
            signatures: VecM::default(),
        })
        .hash(*id)
        .unwrap();
        let signature = handover::decorated(&public(wallet), wallet.sign(&hash).to_bytes());
        TransactionEnvelope::TxFeeBump(FeeBumpTransactionEnvelope {
            tx,
            signatures: vec![signature].try_into().unwrap(),
        })
        .to_xdr(Limits::none())
        .unwrap()
    }

    /// Envelopes of the sale `tx` that the wallet check refuses, with the
    /// error each gives. The wallet validly signs every changed transaction,
    /// so only the byte comparison stops those.
    fn bad_envelopes(
        id: &[u8; 32],
        tx: &Transaction,
        wallet: &SigningKey,
        stranger: &SigningKey,
    ) -> Vec<(&'static str, Vec<u8>, SaleError)> {
        let to_stranger = MuxedAccount::Ed25519(Uint256(public(stranger)));
        let resigned = |tx: Transaction| signed_by(id, &tx, &[wallet]);
        let good = signed_by(id, tx, &[wallet]);
        vec![
            (
                "pays less",
                resigned(changed(tx, |ops| first_payment(ops).amount -= 1)),
                SaleError::Tampered,
            ),
            (
                "pays someone else",
                resigned(changed(tx, |ops| first_payment(ops).destination = to_stranger.clone())),
                SaleError::Tampered,
            ),
            (
                "an extra signer",
                resigned(changed(tx, |ops| {
                    ops.push(Operation {
                        source_account: None,
                        body: OperationBody::SetOptions(SetOptionsOp {
                            inflation_dest: None,
                            clear_flags: None,
                            set_flags: None,
                            master_weight: None,
                            low_threshold: None,
                            med_threshold: None,
                            high_threshold: None,
                            home_domain: None,
                            signer: Some(XdrSigner {
                                key: SignerKey::Ed25519(Uint256(public(stranger))),
                                weight: 1,
                            }),
                        }),
                    })
                })),
                SaleError::Tampered,
            ),
            (
                "an extra operation",
                resigned(changed(tx, |ops| {
                    ops.push(Operation {
                        source_account: None,
                        body: OperationBody::Payment(PaymentOp {
                            destination: to_stranger.clone(),
                            asset: Asset::Native,
                            amount: XLM,
                        }),
                    })
                })),
                SaleError::Tampered,
            ),
            (
                "a stranger's signature",
                signed_by(id, tx, &[stranger]),
                SaleError::BadSignature,
            ),
            (
                "a stranger's signature under the wallet's hint",
                signed_as(id, tx, &[(wallet, stranger)]),
                SaleError::BadSignature,
            ),
            ("no signature", signed_by(id, tx, &[]), SaleError::BadSignature),
            (
                "the wallet's signature twice",
                signed_by(id, tx, &[wallet, wallet]),
                SaleError::BadSignature,
            ),
            (
                "the wallet's and a stranger's",
                signed_by(id, tx, &[wallet, stranger]),
                SaleError::BadSignature,
            ),
            ("a fee bump", fee_bump(id, &good, wallet), SaleError::Tampered),
            ("truncated", good[..good.len() - 1].to_vec(), SaleError::Malformed),
            ("trailing bytes", [&good[..], &[0; 4]].concat(), SaleError::Malformed),
        ]
    }

    fn result(result: TransactionResultResult) -> Vec<u8> {
        TransactionResult {
            fee_charged: 100,
            result,
            ext: TransactionResultExt::V0,
        }
        .to_xdr(Limits::none())
        .unwrap()
    }

    fn payment_result(code: PaymentResult) -> VecM<OperationResult> {
        vec![OperationResult::OpInner(OperationResultTr::Payment(code))]
            .try_into()
            .unwrap()
    }

    #[test]
    fn releases_only_the_paid_salt() {
        let id = network_id("Test SDF Network ; September 2015");
        let (wallet, stranger) = (SigningKey::from_bytes(&random()), SigningKey::from_bytes(&random()));
        let payee = random();
        let deployer = Deployer::Account(public(&SigningKey::from_bytes(&random())));
        let (salt, key) = (random(), random());

        let sale = PaymentSale {
            wallet: public(&wallet),
            wallet_seq: 7,
            payee,
            item: contract_id_xdr(&id, &deployer, &salt),
            price: 5 * XLM,
            fee_per_op: 100,
            max_time: 1_900_000_000,
        };
        let built = sale::payment(&id, &sale).unwrap();
        let offer = handover::payment_offer(
            &id,
            &PaymentDeal {
                wallet: sale.wallet,
                wallet_seq: sale.wallet_seq,
                payee: sale.payee,
                item: sale.item,
                price: sale.price,
                fee_per_op: sale.fee_per_op,
                max_time: sale.max_time,
            },
        )
        .unwrap();
        let escrow = seal_contract(&key, &salt, &deployer, &id, &built, &sale.wallet);
        let good = signed_by(&id, &offer.tx, &[&wallet]);
        let paid = result(TransactionResultResult::TxSuccess(payment_result(
            PaymentResult::Success,
        )));

        // The paid sale passes both checks: the control for every row below.
        assert_eq!(
            sale::wallet_signature(&built, &sale.wallet, &good),
            Ok(wallet.sign(&built.hash).to_bytes())
        );
        assert_eq!(release(&key, &escrow, &good, &paid), Ok(salt));

        for (name, envelope, error) in bad_envelopes(&id, &offer.tx, &wallet, &stranger) {
            assert_eq!(
                sale::wallet_signature(&built, &sale.wallet, &envelope),
                Err(error),
                "{name}"
            );
            assert_eq!(
                release(&key, &escrow, &envelope, &paid),
                Err(GateError::Sale(error)),
                "{name}"
            );
        }

        // The wallet check of a `G` sale refuses the same envelopes.
        let account = AccountSale {
            wallet: sale.wallet,
            wallet_seq: 7,
            payee,
            vanity: random(),
            price: 25 * XLM,
            starting_balance: 2 * XLM,
            base_reserve: XLM / 2,
            fee_per_op: 100,
            max_time: 1_900_000_000,
        };
        let account_built = sale::account(&id, &account).unwrap();
        let account_offer = handover::account_offer(
            &id,
            &AccountDeal {
                wallet: account.wallet,
                wallet_seq: account.wallet_seq,
                payee: account.payee,
                vanity: account.vanity,
                price: account.price,
                starting_balance: account.starting_balance,
                base_reserve: account.base_reserve,
                fee_per_op: account.fee_per_op,
                max_time: account.max_time,
            },
        )
        .unwrap();
        let account_good = signed_by(&id, &account_offer.tx, &[&wallet]);
        assert!(sale::wallet_signature(&account_built, &account.wallet, &account_good).is_ok());
        for (name, envelope, error) in bad_envelopes(&id, &account_offer.tx, &wallet, &stranger) {
            assert_eq!(
                sale::wallet_signature(&account_built, &account.wallet, &envelope),
                Err(error),
                "account sale: {name}"
            );
        }

        // What only the release checks: the escrow and the result.
        let mut tampered = escrow.clone();
        *tampered.last_mut().unwrap() ^= 1;
        let mainnet = network_id("Public Global Stellar Network ; September 2015");
        let seal = |salt: &[u8; 32], deployer: &Deployer, network: &[u8; 32], built: &Built, wallet: &[u8; 32]| {
            seal_contract(&key, salt, deployer, network, built, wallet)
        };
        let releases = [
            (
                "a failed payment",
                escrow.clone(),
                good.clone(),
                result(TransactionResultResult::TxFailed(payment_result(
                    PaymentResult::Underfunded,
                ))),
                GateError::Failed,
            ),
            (
                "an expired payment",
                escrow.clone(),
                good.clone(),
                result(TransactionResultResult::TxTooLate),
                GateError::Failed,
            ),
            (
                "an unreadable result",
                escrow.clone(),
                good.clone(),
                vec![0; 3],
                GateError::Result(XdrError::Truncated),
            ),
            (
                "a tampered escrow",
                tampered,
                good.clone(),
                paid.clone(),
                GateError::Escrow,
            ),
            (
                "an escrow under another key",
                seal_contract(&random(), &salt, &deployer, &id, &built, &sale.wallet),
                good.clone(),
                paid.clone(),
                GateError::Escrow,
            ),
            (
                "the escrow of another sale",
                seal(&salt, &deployer, &id, &account_built, &sale.wallet),
                good.clone(),
                paid.clone(),
                GateError::Sale(SaleError::Tampered),
            ),
            (
                "the escrow of another network",
                seal(&salt, &deployer, &mainnet, &built, &sale.wallet),
                good.clone(),
                paid.clone(),
                GateError::Sale(SaleError::BadSignature),
            ),
            (
                "a stranger sealed as the wallet",
                seal(&salt, &deployer, &id, &built, &public(&stranger)),
                signed_by(&id, &offer.tx, &[&stranger]),
                paid.clone(),
                GateError::Sale(SaleError::BadSignature),
            ),
            (
                "the salt of another contract",
                seal(&random(), &deployer, &id, &built, &sale.wallet),
                good.clone(),
                paid.clone(),
                GateError::Mismatch,
            ),
            (
                "another deployer",
                seal(&salt, &Deployer::Contract(random()), &id, &built, &sale.wallet),
                good.clone(),
                paid.clone(),
                GateError::Mismatch,
            ),
        ];
        for (name, escrow, envelope, result, error) in releases {
            assert_eq!(release(&key, &escrow, &envelope, &result), Err(error), "{name}");
        }
    }

    /// Buyers' browsers keep escrows across releases: one sealed by the
    /// release of November 2026 (bcdeca2, on testnet) still opens.
    #[test]
    fn opens_a_salt_sealed_by_an_earlier_release() {
        const ESCROW: &str = "\
            640440f938bcd7a8a0b2c694a6503ac8d5f275cf9d0a634cdb180a5a766959e688f7a41df5d24405cd8984fe8e22513be470\
            401450858316dcce6dcd3b8bc528e06ee7eb6d8672ec0e5fe3531eaa9e8e7bc8a6a0a2996c13b5802df916406752fe52674e\
            5ba61ca1d3d77b0c03b6fce8d7659ec796038e86b5886b3b611f1f74f353c1fd1d7d6752f6355dfade5a113f10542214cb61\
            8f90070176581d79467352efca67abc7ac21a90e6cc4463511eb5e8bd58a58897608b697abefd7b6ad5245a5d28c03857ce6\
            1a186accdabb702878bd0b8ee08657c00f5168b9b4b5793ef2071593f1374b218838462e18f2274db5d1b756e678b738a1bf\
            fc44e388d327cba4f1cab0aad5de3165f964165820d5dc49d90c973dc9fa163a5107d2af3e43e9f99ce0f99b7d9817f9799d\
            c99a41b5f64779598a9a9fe646a7eecb54c48a028e18c8438301460dadcb6df3afd0c4f90066e94a74476785";
        const SIGNED: &str = "\
            0000000200000000c6458c7b71b53511f2ab706403cae8f07b6e3eae2da466d17f324ba913a8e48b00002710005bad190000\
            0001000000010000000000000000000000006b0dc48c00000003083f8b8d8fbdc8ea1fa500f195840f2a4de6dec151e396ac\
            9e4041e140ff1b28000000010000000000000001000000008ab4dc045c8b18f80bf89f525d7f80529d52f629be71d9b70286\
            0efb78ce1707000000000000000002625a00000000000000000113a8e48b00000040cdcc83cdd293a9e84b2805d9a1284d7b\
            4fb6f231a18310d319a0418891e4f1bbedf787ff81c5f012297054de0d86372d79c5b62fa6516a1b68eadb20856e200d";
        const PAID: &str = "\
            0000000000000064000000000000000100000000000000010000000000000000";
        const SALT: &str = "\
            921af0b122cce674e30ecedf0a9f5dd70d83b834417d8cdfa28062a600000002";
        let bytes = |text: &str| hex::decode(text).unwrap();
        let salt = release(&crate::site::ESCROW_KEY, &bytes(ESCROW), &bytes(SIGNED), &bytes(PAID));
        assert_eq!(salt.unwrap().to_vec(), bytes(SALT));
    }
}

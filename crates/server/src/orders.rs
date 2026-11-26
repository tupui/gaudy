//! Grab, submit and reconcile: the sale of one hit.

use std::time::Duration;

use serde_json::{Value, json};
use stellar_xdr::{OperationBody, Preconditions};
use vanity::grind::Hit;
use vanity::grind::Secret;
use vanity::handover::{
    AccountDeal, HandoverError, Offer, PaymentDeal, account_offer, finalize, payment_offer, wallet_signature,
};
use vanity::layout::{self, Kind};

use crate::config::VatRate;
use crate::core::{Core, OrderRow, deploy_lines, kind_letter, now};
use crate::oracle::{Rate, format_cents, parse_cents};
use crate::pricing::format_xlm;
use crate::rpc::{Failure, SendOutcome, TxOutcome, classify_failure};
use crate::store::{Reject, Store, TakeError};

#[derive(Debug)]
pub struct ApiError(pub u16, pub Value);

fn fail(status: u16, code: &str) -> ApiError {
    ApiError(status, json!({"error": code}))
}

fn fail_detail(status: u16, code: &str, detail: impl ToString) -> ApiError {
    ApiError(status, json!({"error": code, "detail": detail.to_string()}))
}

fn rpc_down(e: String) -> ApiError {
    fail_detail(502, "rpc", e)
}

fn rejected(r: Reject) -> ApiError {
    match r {
        Reject::NotFound => fail(404, "not_found"),
        Reject::Sniped => fail(409, "sniped"),
        Reject::Forbidden => fail(403, "forbidden"),
    }
}

fn random_hex(bytes: usize) -> String {
    let mut buf = vec![0u8; bytes];
    getrandom::fill(&mut buf).expect("OS randomness");
    hex::encode(buf)
}

fn max_time(offer: &Offer) -> u64 {
    match &offer.tx.cond {
        Preconditions::Time(t) => t.max_time.0,
        _ => 0,
    }
}

/// The payment to `PAY_TO`, which is the price.
fn paid(offer: &Offer) -> i64 {
    offer
        .tx
        .operations
        .iter()
        .find_map(|op| match &op.body {
            OperationBody::Payment(p) => Some(p.amount),
            _ => None,
        })
        .unwrap_or(0)
}

/// How long a delivery waits for a stale EUR rate before going without.
const RATE_WAIT: Duration = Duration::from_secs(2);

/// A `G` grab also says what the wallet puts into its new account. Both kinds
/// say what the price is in EUR, from the cached rate only: a grab never waits
/// on the oracle, though a stale cache starts a fetch for the sale to come.
fn with_funding(core: &Core, kind: Kind, price: i64, mut reply: Value) -> Value {
    if let Some(funding) = core.funding(kind) {
        reply["funding"] = json!(format_xlm(funding));
    }
    let rate = core.oracle.as_ref().and_then(|o| o.cached());
    reply["price_eur"] = json!(rate.and_then(|r| r.price_eur(price)));
    reply
}

/// `POST /grab/{address}`: checks, reserves, and builds the offer.
pub async fn grab(core: &Core, sid: Option<&str>, address: &str, wallet: &str) -> Result<Value, ApiError> {
    let Some((Kind::Account, wallet_key)) = layout::decode(wallet) else {
        return Err(fail_detail(400, "bad_wallet", "the wallet must be a plain G address"));
    };
    let t = now();
    if let Some((order, xdr, until)) = core.store.offer_for(address, sid, &wallet_key, t) {
        let view = core.store.view(address).ok_or_else(|| fail(404, "not_found"))?;
        let price = core.price(view.kind, view.score, view.anchored);
        return Ok(with_funding(
            core,
            view.kind,
            price,
            json!({"order": order, "xdr": xdr, "price": format_xlm(price), "expires_at": until, "expires_in": until.saturating_sub(t)}),
        ));
    }
    let kind = core.store.grabbable(address, sid, t).map_err(rejected)?;
    let Some(wallet_info) = core.chain.account(&wallet_key).await.map_err(rpc_down)? else {
        return Err(fail_detail(
            400,
            "wallet_missing",
            "the wallet account does not exist on this network",
        ));
    };

    // The last word on whether the address is free is the chain.
    let (_, payload) = layout::decode(address).ok_or_else(|| fail(404, "not_found"))?;
    match kind {
        Kind::Account => {
            if let Some(existing) = core.chain.account(&payload).await.map_err(rpc_down)? {
                core.store.remove(address);
                core.mark_gone(address);
                core.incident(address, "taken_at_grab", Some(&existing), None);
                return Err(fail(410, "taken"));
            }
        }
        Kind::Contract => {
            if core.chain.contract_exists(&payload).await.map_err(rpc_down)? {
                core.store.remove(address);
                core.mark_gone(address);
                eprintln!("vanity: contract {address} already has an instance; dropped");
                return Err(fail(410, "taken"));
            }
        }
    }
    let ledger = core.chain.latest_ledger().await.map_err(rpc_down)?;
    core.base_reserve
        .store(ledger.base_reserve, std::sync::atomic::Ordering::Relaxed);

    let order = random_hex(16);
    let t = now();
    let until = t + core.config.hold_secs;
    core.store.reserve(address, sid, &order, until, t).map_err(rejected)?;
    let release = |e: ApiError| {
        core.store.release_order(address, &order);
        e
    };
    let view = core.store.view(address).ok_or_else(|| fail(404, "not_found"))?;
    let price = core.price(kind, view.score, view.anchored);
    let payee = core.payee();
    let offer = match kind {
        Kind::Account => account_offer(
            &core.network_id,
            &AccountDeal {
                wallet: wallet_key,
                wallet_seq: wallet_info.seq,
                payee,
                vanity: payload,
                price,
                starting_balance: core.starting_balance(),
                base_reserve: core.base_reserve(),
                fee_per_op: core.config.fee_per_op,
                max_time: until,
            },
        ),
        Kind::Contract => payment_offer(
            &core.network_id,
            &PaymentDeal {
                wallet: wallet_key,
                wallet_seq: wallet_info.seq,
                payee,
                item: payload,
                price,
                fee_per_op: core.config.fee_per_op,
                max_time: until,
            },
        ),
    }
    .map_err(|e| release(fail_detail(400, "bad_deal", e)))?;
    let xdr = offer.unsigned_xdr.clone();
    if !core.store.set_offer(address, &order, offer, wallet_key) {
        return Err(fail(409, "sniped"));
    }
    Ok(with_funding(
        core,
        kind,
        price,
        json!({"order": order, "xdr": xdr, "price": format_xlm(price), "expires_at": until, "expires_in": until.saturating_sub(now())}),
    ))
}

enum Verdict {
    Delivered(Value),
    Taken,
    Failed(String),
}

/// What a finished transaction means for the hit.
async fn settle(core: &Core, order: &str, taken: &Sale, outcome: Result<(), Failure>) -> Verdict {
    match outcome {
        Ok(()) => {
            // Before the hit leaves the store: from there to the row, no await.
            let rate = match &core.oracle {
                Some(oracle) => oracle.for_sale(RATE_WAIT).await,
                None => None,
            };
            Verdict::Delivered(deliver(core, order, taken, rate))
        }
        Err(Failure::AccountExists) => {
            let account = match taken.vanity {
                Some(k) => core.chain.account(&k).await.ok().flatten(),
                None => None,
            };
            core.store.remove(&taken.address);
            core.mark_gone(&taken.address);
            core.incident(&taken.address, "create_account_exists", account.as_ref(), Some(order));
            Verdict::Taken
        }
        Err(Failure::Other(detail)) => {
            core.store.release_order(&taken.address, order);
            Verdict::Failed(detail)
        }
    }
}

/// The parts of a sale the settlement needs once the offer is out of the store.
struct Sale {
    address: String,
    kind: Kind,
    wallet: [u8; 32],
    price: i64,
    tx_hash: String,
    vanity: Option<[u8; 32]>,
}

/// Delivers: the key is dropped, a salt is revealed, the order recorded with
/// its EUR value when the rate is known.
fn deliver(core: &Core, order: &str, sale: &Sale, rate: Option<Rate>) -> Value {
    let hit: Option<Hit> = core.store.remove(&sale.address);
    core.mark_gone(&sale.address);
    let (salt, deployer) = match hit.as_ref().map(|h| (&h.secret, Store::salt_of(h))) {
        Some((Secret::Salt { deployer, .. }, Some(salt))) => (Some(hex::encode(salt)), Some(*deployer)),
        _ => (None, None),
    };
    drop(hit);
    let row = OrderRow {
        id: order.to_string(),
        created: now(),
        address: sale.address.clone(),
        kind: kind_letter(sale.kind).into(),
        wallet: stellar_strkey::ed25519::PublicKey(sale.wallet)
            .to_string()
            .as_str()
            .to_owned(),
        deployer: deployer.map(|d| d.address()),
        price_stroops: sale.price,
        tx_hash: sale.tx_hash.clone(),
        salt: salt.clone(),
        network: core.config.network.name().into(),
        eur_per_xlm: rate.map(|r| r.eur_per_xlm()),
        price_eur: rate.and_then(|r| r.price_eur(sale.price)),
        rate_time: rate.map(|r| r.time),
        vat_rate: core.config.vat.map(VatRate::text),
    };
    if let Err(e) = core.db.insert(&row) {
        eprintln!("vanity: could not record order {order}: {e}");
    }
    order_json(core, &row, deployer.as_ref())
}

pub fn order_json(core: &Core, row: &OrderRow, deployer: Option<&vanity::contract::Deployer>) -> Value {
    let vat = row.vat_rate.as_deref().and_then(|t| VatRate::parse(t).ok());
    let mut out = json!({
        "status": "delivered",
        "order": row.id,
        "tx_hash": row.tx_hash,
        "address": row.address,
        "kind": row.kind,
        "price": format_xlm(row.price_stroops),
        "explorer": core.explorer_tx(&row.tx_hash),
        // For the receipt: when, who paid, where, and the memo the chain carries.
        "created": row.created,
        "wallet": row.wallet,
        "network": row.network,
        "pay_to": stellar_strkey::ed25519::PublicKey(core.payee()).to_string().as_str(),
        "memo": vanity::layout::decode(&row.address).map(|(_, payload)| hex::encode(payload)),
        // For the books: the price in EUR at delivery, and the rate behind it.
        "price_eur": row.price_eur,
        "eur_per_xlm": row.eur_per_xlm,
        "rate_time": row.rate_time,
        "rate_source": row.eur_per_xlm.as_ref().map(|_| "Reflector"),
        // The VAT the price contains, at the rate recorded with the sale.
        "vat_rate": vat.map(VatRate::text),
        "vat_xlm": vat.map(|v| format_xlm(v.contained(row.price_stroops))),
        "vat_eur": vat
            .zip(row.price_eur.as_deref().and_then(parse_cents))
            .map(|(v, cents)| format_cents(v.contained(cents))),
    });
    if let Some(salt) = &row.salt {
        out["salt"] = json!(salt);
        let parsed = deployer
            .copied()
            .or_else(|| row.deployer.as_deref().and_then(vanity::contract::Deployer::parse));
        if let Some(d) = parsed {
            out["deployer"] = json!(d.address());
            out["deploy"] = deploy_lines(&d, salt, core.config.network.name());
        }
    }
    out
}

fn verdict_reply(v: Verdict) -> Result<(u16, Value), ApiError> {
    match v {
        Verdict::Delivered(body) => Ok((200, body)),
        Verdict::Taken => Err(fail(410, "taken")),
        Verdict::Failed(detail) => Err(fail_detail(422, "tx_failed", detail)),
    }
}

/// `POST /orders/{id}`: verifies the wallet's signature, adds ours, submits.
pub async fn submit(core: &Core, order: &str, signed_xdr: &str) -> Result<(u16, Value), ApiError> {
    let taken = core.store.take_order(order, now()).map_err(|e| match e {
        TakeError::UnknownOrder => fail(404, "unknown_order"),
        TakeError::Expired => fail(410, "expired"),
        TakeError::Busy => fail(409, "already_submitted"),
    })?;
    let address = taken.address.clone();
    let offer = taken.offer;
    let refuse = |e: ApiError| {
        core.store.release_order(&address, order);
        e
    };
    let signature = wallet_signature(&offer, signed_xdr).map_err(|e| match e {
        HandoverError::Tampered | HandoverError::BadSignature | HandoverError::Malformed => {
            refuse(fail_detail(400, "bad_signature", e))
        }
        other => refuse(fail_detail(400, "bad_deal", other)),
    })?;

    let tx_hash = hex::encode(offer.hash);
    let mut vanity_key = None;
    let envelope = match taken.kind {
        Kind::Account => {
            let (public, vanity_signature) = core
                .store
                .sign_vanity(&address, &offer.hash)
                .map_err(|e| refuse(fail_detail(500, "sign", e)))?;
            vanity_key = Some(public);
            finalize(&offer, signature, &[(public, vanity_signature)])
        }
        Kind::Contract => finalize(&offer, signature, &[]),
    }
    .map_err(|e| refuse(fail_detail(400, "bad_signature", e)))?;
    let price = paid(&offer);
    core.store.set_tx_hash(&address, &tx_hash, price);
    let sale = Sale {
        address: address.clone(),
        kind: taken.kind,
        wallet: taken.wallet,
        price,
        tx_hash: tx_hash.clone(),
        vanity: vanity_key,
    };

    // Submit. Anything the network never confirmed to have refused is unknown.
    let mut tries = 0;
    loop {
        match core.chain.send(&envelope).await {
            Ok(SendOutcome::Queued) => break,
            Ok(SendOutcome::TryAgain) if tries < 3 => {
                tries += 1;
                tokio::time::sleep(core.poll_every).await;
            }
            Ok(SendOutcome::TryAgain) => {
                core.store.release_order(&address, order);
                return Err(fail_detail(503, "tx_failed", "the network asked to try again later"));
            }
            Ok(SendOutcome::Rejected { result_xdr }) => {
                let failure = classify_failure(result_xdr.as_deref());
                return verdict_reply(settle(core, order, &sale, Err(failure)).await);
            }
            Err(_) => return Ok(pending(core, order, &sale, &offer)),
        }
    }

    // The EUR rate refreshes while the transaction lands, so settling rarely waits.
    if let Some(oracle) = &core.oracle {
        oracle.warm();
    }
    let deadline = tokio::time::Instant::now() + core.poll_for;
    while tokio::time::Instant::now() < deadline {
        tokio::time::sleep(core.poll_every).await;
        match core.chain.transaction(&tx_hash).await {
            Ok(TxOutcome::Success) => {
                return verdict_reply(settle(core, order, &sale, Ok(())).await);
            }
            Ok(TxOutcome::Failed { result_xdr }) => {
                let failure = classify_failure(result_xdr.as_deref());
                return verdict_reply(settle(core, order, &sale, Err(failure)).await);
            }
            Ok(TxOutcome::NotFound) | Err(_) => {}
        }
    }
    Ok(pending(core, order, &sale, &offer))
}

fn pending(core: &Core, order: &str, sale: &Sale, offer: &Offer) -> (u16, Value) {
    core.store.mark_unknown(&sale.address, max_time(offer));
    (
        202,
        json!({"status": "pending", "order": order, "tx_hash": sale.tx_hash, "explorer": core.explorer_tx(&sale.tx_hash)}),
    )
}

/// `GET /orders/{id}`.
pub fn order_status(core: &Core, order: &str) -> Result<Value, ApiError> {
    if let Some(row) = core.db.get(order) {
        return Ok(order_json(core, &row, None));
    }
    match core.store.order_status(order) {
        Some(status) => Ok(json!({"status": status, "order": order})),
        None => Err(fail(404, "unknown_order")),
    }
}

/// One pass over orders whose outcome was unknown: once the transaction can
/// no longer be included, the chain decides.
pub async fn reconcile(core: &Core) {
    let Ok(ledger) = core.chain.latest_ledger().await else {
        return;
    };
    for p in core.store.unknowns() {
        let sale = Sale {
            address: p.address.clone(),
            kind: p.kind,
            wallet: p.wallet,
            price: p.price,
            tx_hash: p.tx_hash.clone(),
            vanity: layout::decode(&p.address)
                .map(|(_, k)| k)
                .filter(|_| p.kind == Kind::Account),
        };
        let outcome = match core.chain.transaction(&p.tx_hash).await {
            Ok(TxOutcome::Success) => Some(Ok(())),
            Ok(TxOutcome::Failed { result_xdr }) => Some(Err(classify_failure(result_xdr.as_deref()))),
            Ok(TxOutcome::NotFound) if ledger.close_time > p.max_time => {
                // Never included and now never will be, unless the account says otherwise.
                let delivered = match (sale.vanity, p.kind) {
                    (Some(key), Kind::Account) => match core.chain.account(&key).await {
                        Ok(Some(account)) => {
                            let wallet = stellar_strkey::ed25519::PublicKey(p.wallet)
                                .to_string()
                                .as_str()
                                .to_owned();
                            Some(account.signers.iter().any(|(k, _)| *k == wallet))
                        }
                        Ok(None) => Some(false),
                        Err(_) => None,
                    },
                    _ => Some(false),
                };
                match delivered {
                    Some(true) => Some(Ok(())),
                    Some(false) => Some(Err(Failure::Other("transaction expired unconfirmed".into()))),
                    None => None,
                }
            }
            _ => None,
        };
        if let Some(outcome) = outcome {
            let _ = settle(core, &p.order, &sale, outcome).await;
        }
    }
}

#[cfg(test)]
mod tests {
    use std::sync::Arc;
    use std::sync::atomic::Ordering;
    use std::time::Duration;

    use ed25519_dalek::{Signer, SigningKey};
    use stellar_xdr::{
        CreateAccountResult, Limits, OperationResult, OperationResultTr, ReadXdr, TransactionEnvelope,
        TransactionResult, TransactionResultExt, TransactionResultResult, WriteXdr,
    };
    use vanity::contract::{Deployer, network_id};
    use vanity::grind::{Found, Hit, Secret};
    use vanity::handover::decorated;
    use vanity::key::{VanityKey, random_scalar};

    use super::*;
    use crate::config::{Config, TESTNET_PASSPHRASE};
    use crate::core::Db;
    use crate::rpc::fake::{FakeChain, FakeOracle};
    use crate::rpc::{LedgerInfo, RpcResult};
    use crate::store::Phase;

    struct Rig {
        core: Core,
        chain: Arc<FakeChain>,
        wallet: SigningKey,
    }

    fn signing() -> SigningKey {
        let mut seed = [0u8; 32];
        getrandom::fill(&mut seed).unwrap();
        SigningKey::from_bytes(&seed)
    }

    fn rig(hold_secs: u64) -> Rig {
        let payee = stellar_strkey::ed25519::PublicKey(signing().verifying_key().to_bytes()).to_string();
        let incidents =
            std::env::temp_dir().join(format!("vanity-incidents-{}.jsonl", hex::encode(signing().to_bytes())));
        let vars = [
            ("PAY_TO", payee.as_str().to_owned()),
            ("HOLD_SECS", hold_secs.to_string()),
            ("INCIDENTS_PATH", incidents.display().to_string()),
        ];
        let config = Config::build(|k| vars.iter().find(|(n, _)| *n == k).map(|(_, v)| v.clone())).unwrap();
        let chain = Arc::new(FakeChain::new());
        let wallet = signing();
        chain.add_account(wallet.verifying_key().to_bytes(), 41);
        let core = Core {
            network_id: network_id(TESTNET_PASSPHRASE),
            db: Db::open(std::path::Path::new(":memory:")).unwrap(),
            store: Store::new(100, 1800),
            base_reserve: 5_000_000.into(),
            poll_every: Duration::from_millis(1),
            poll_for: Duration::from_millis(30),
            gone: tokio::sync::broadcast::channel(16).0,
            oracle: crate::oracle::EurRate::from_config(&config, chain.clone()),
            chain: chain.clone(),
            config,
        };
        Rig { core, chain, wallet }
    }

    fn found() -> Found {
        Found {
            spans: vec![],
            score: 20,
            hunt: None,
            anchored: false,
        }
    }

    fn g_hit(core: &Core) -> String {
        let key = VanityKey::new(random_scalar().unwrap()).unwrap();
        let hit = Hit {
            kind: Kind::Account,
            payload: key.public(),
            address: key.address(),
            secret: Secret::Scalar(key),
            found: found(),
        };
        core.store.insert(hit, None, now()).address
    }

    fn c_hit(core: &Core, deployer: Deployer) -> String {
        let salt = [7u8; 32];
        let payload = vanity::contract::contract_id_xdr(&core.network_id, &deployer, &salt);
        let hit = Hit {
            kind: Kind::Contract,
            payload,
            address: layout::encode_string(Kind::Contract, &payload),
            secret: Secret::Salt {
                salt,
                deployer,
                network_id: core.network_id,
            },
            found: found(),
        };
        core.store.insert(hit, None, now()).address
    }

    fn sign_as(wallet: &SigningKey, core: &Core, xdr: &str) -> String {
        let TransactionEnvelope::Tx(mut env) = TransactionEnvelope::from_xdr_base64(xdr, Limits::none()).unwrap()
        else {
            panic!("v1")
        };
        let hash = TransactionEnvelope::Tx(env.clone()).hash(core.network_id).unwrap();
        let sig = wallet.sign(&hash).to_bytes();
        let mut sigs = env.signatures.to_vec();
        sigs.push(decorated(&wallet.verifying_key().to_bytes(), sig));
        env.signatures = sigs.try_into().unwrap();
        TransactionEnvelope::Tx(env).to_xdr_base64(Limits::none()).unwrap()
    }

    fn wallet_address(r: &Rig) -> String {
        stellar_strkey::ed25519::PublicKey(r.wallet.verifying_key().to_bytes())
            .to_string()
            .as_str()
            .to_owned()
    }

    async fn grabbed(r: &Rig, address: &str) -> (String, String) {
        let reply = grab(&r.core, None, address, &wallet_address(r)).await.unwrap();
        (
            reply["order"].as_str().unwrap().into(),
            reply["xdr"].as_str().unwrap().into(),
        )
    }

    fn script_tx(r: &Rig, outcomes: Vec<RpcResult<TxOutcome>>) {
        r.chain.tx_script.lock().unwrap().extend(outcomes);
    }

    #[tokio::test]
    async fn g_sale_delivers_and_drops_the_key() {
        let r = rig(120);
        let address = g_hit(&r.core);
        let (order, xdr) = grabbed(&r, &address).await;
        script_tx(&r, vec![Ok(TxOutcome::NotFound), Ok(TxOutcome::Success)]);
        let (status, body) = submit(&r.core, &order, &sign_as(&r.wallet, &r.core, &xdr))
            .await
            .unwrap();
        assert_eq!(status, 200);
        assert_eq!(body["address"], address.as_str());
        assert_eq!(body["kind"], "G");
        assert!(r.core.store.view(&address).is_none());
        assert_eq!(r.core.db.get(&order).unwrap().kind, "G");
        let sent = r.chain.sent.lock().unwrap();
        let TransactionEnvelope::Tx(env) = TransactionEnvelope::from_xdr_base64(&sent[0], Limits::none()).unwrap()
        else {
            panic!()
        };
        // The wallet and the vanity key: nobody else signs.
        assert_eq!(env.signatures.len(), 2);
        // The price is our fee; the wallet funds its own account on top.
        assert_eq!(body["price"], format_xlm(r.core.config.prices.price(4)).as_str());
        let OperationBody::CreateAccount(create) = &env.tx.operations[1].body else {
            panic!("the second operation creates the account")
        };
        assert!(env.tx.operations[1].source_account.is_none());
        assert_eq!(create.starting_balance, 3 * 5_000_000 + 10_000_000);
        assert_eq!(order_status(&r.core, &order).unwrap()["status"], "delivered");
        // No oracle reachable: the sale goes through, its EUR fields are null.
        for field in ["price_eur", "eur_per_xlm", "rate_time", "rate_source", "vat_eur"] {
            assert!(body[field].is_null(), "{field}");
        }
        // 5 XLM at the default 20% hold 0.8333333 XLM of VAT.
        assert_eq!(body["vat_rate"], "20");
        assert_eq!(body["vat_xlm"], "0.8333333");
        assert_eq!(r.core.db.get(&order).unwrap().eur_per_xlm, None);
    }

    #[tokio::test]
    async fn a_sale_records_its_eur_value_from_one_fetch() {
        let r = rig(120);
        let at = now() - 100;
        *r.chain.oracle.lock().unwrap() = Some(FakeOracle::live(at));
        let address = g_hit(&r.core);
        let first = grab(&r.core, None, &address, &wallet_address(&r)).await.unwrap();
        assert!(first["price_eur"].is_null(), "a cold cache: the grab does not wait");
        // The grab started the fetch; wait for that one, without a new one.
        let oracle = r.core.oracle.clone().unwrap();
        assert!(oracle.for_sale(Duration::from_secs(2)).await.is_some());
        let again = grab(&r.core, None, &address, &wallet_address(&r)).await.unwrap();
        // 5 XLM at 0.1162520 EUR.
        assert_eq!(again["price_eur"], "0.58");
        let order = again["order"].as_str().unwrap().to_string();
        script_tx(&r, vec![Ok(TxOutcome::Success)]);
        let signed = sign_as(&r.wallet, &r.core, again["xdr"].as_str().unwrap());
        let (status, body) = submit(&r.core, &order, &signed).await.unwrap();
        assert_eq!(status, 200);
        assert_eq!(body["price"], "5");
        assert_eq!(body["price_eur"], "0.58");
        assert_eq!(body["eur_per_xlm"], "0.1162520");
        assert_eq!(body["rate_time"], at);
        assert_eq!(body["rate_source"], "Reflector");
        // 0.58 EUR at 20% holds 0.0966 EUR: 0.10 to the cent.
        assert_eq!(body["vat_rate"], "20");
        assert_eq!(body["vat_xlm"], "0.8333333");
        assert_eq!(body["vat_eur"], "0.10");
        let row = r.core.db.get(&order).unwrap();
        assert_eq!(
            (row.eur_per_xlm.as_deref(), row.price_eur.as_deref(), row.rate_time),
            (Some("0.1162520"), Some("0.58"), Some(at))
        );
        assert_eq!(row.vat_rate.as_deref(), Some("20"));
        let later = order_status(&r.core, &order).unwrap();
        assert_eq!(
            (later["price_eur"].as_str(), later["vat_eur"].as_str()),
            (Some("0.58"), Some("0.10"))
        );
        // Two grabs and a sale: the one-time reads and one pair of prices.
        assert_eq!(r.chain.simulations(), 8);
    }

    #[test]
    fn a_receipt_keeps_the_vat_rate_of_its_sale() {
        let r = rig(120);
        let mut row = OrderRow {
            id: "o".into(),
            created: 1,
            address: "GA".into(),
            kind: "G".into(),
            wallet: "GW".into(),
            deployer: None,
            price_stroops: 60 * 10_000_000,
            tx_hash: "ff".into(),
            salt: None,
            network: "testnet".into(),
            eur_per_xlm: Some("0.1162520".into()),
            price_eur: Some("6.98".into()),
            rate_time: Some(1),
            vat_rate: Some("10".into()),
        };
        r.core.db.insert(&row).unwrap();
        // The server now runs at 20%; the sale was at 10%.
        let receipt = order_status(&r.core, "o").unwrap();
        assert_eq!(receipt["vat_rate"], "10");
        assert_eq!(receipt["vat_xlm"], "5.4545455");
        assert_eq!(receipt["vat_eur"], "0.63");
        // A sale recorded before VAT was kept, or without VAT: no VAT fields.
        row.vat_rate = None;
        r.core.db.insert(&row).unwrap();
        let receipt = order_status(&r.core, "o").unwrap();
        for field in ["vat_rate", "vat_xlm", "vat_eur"] {
            assert!(receipt[field].is_null(), "{field}");
        }
    }

    #[tokio::test]
    async fn oracle_off_leaves_eur_out_without_a_call() {
        let mut r = rig(120);
        r.core.oracle = None;
        *r.chain.oracle.lock().unwrap() = Some(FakeOracle::live(now()));
        let address = g_hit(&r.core);
        let (order, xdr) = grabbed(&r, &address).await;
        script_tx(&r, vec![Ok(TxOutcome::Success)]);
        let (status, body) = submit(&r.core, &order, &sign_as(&r.wallet, &r.core, &xdr))
            .await
            .unwrap();
        assert_eq!(status, 200);
        assert!(body["price_eur"].is_null() && body["rate_source"].is_null());
        assert_eq!(r.chain.simulations(), 0);
    }

    #[tokio::test]
    async fn c_sale_reveals_the_salt() {
        let r = rig(120);
        let deployer = Deployer::Account(r.wallet.verifying_key().to_bytes());
        let address = c_hit(&r.core, deployer);
        let (order, xdr) = grabbed(&r, &address).await;
        script_tx(&r, vec![Ok(TxOutcome::Success)]);
        let (status, body) = submit(&r.core, &order, &sign_as(&r.wallet, &r.core, &xdr))
            .await
            .unwrap();
        assert_eq!(status, 200);
        assert_eq!(body["salt"], hex::encode([7u8; 32]).as_str());
        assert!(body["deploy"]["cli"].as_str().unwrap().contains("--salt"));
        let sent = r.chain.sent.lock().unwrap();
        let TransactionEnvelope::Tx(env) = TransactionEnvelope::from_xdr_base64(&sent[0], Limits::none()).unwrap()
        else {
            panic!()
        };
        assert_eq!(env.signatures.len(), 1, "the wallet alone signs a C payment");
    }

    #[tokio::test]
    async fn an_activated_g_is_dumped_with_an_incident() {
        let r = rig(120);
        let address = g_hit(&r.core);
        let (_, key) = layout::decode(&address).unwrap();
        r.chain.add_account(key, 1);
        let err = grab(&r.core, None, &address, &wallet_address(&r)).await.unwrap_err();
        assert_eq!((err.0, err.1["error"].as_str()), (410, Some("taken")));
        assert!(r.core.store.view(&address).is_none());
        let log = std::fs::read_to_string(&r.core.config.incidents_path).unwrap();
        assert!(log.contains(&address) && log.contains("taken_at_grab"));
    }

    #[tokio::test]
    async fn a_c_with_an_instance_is_dropped() {
        let r = rig(120);
        let address = c_hit(&r.core, Deployer::Account([1; 32]));
        let (_, id) = layout::decode(&address).unwrap();
        r.chain.contracts.lock().unwrap().push(id);
        let err = grab(&r.core, None, &address, &wallet_address(&r)).await.unwrap_err();
        assert_eq!(err.0, 410);
        assert!(r.core.store.view(&address).is_none());
    }

    #[tokio::test]
    async fn the_second_grab_is_sniped() {
        let r = rig(120);
        let address = g_hit(&r.core);
        grabbed(&r, &address).await;
        let other = SigningKey::from_bytes(&[9u8; 32]).verifying_key().to_bytes();
        r.chain.add_account(other, 5);
        let other = stellar_strkey::ed25519::PublicKey(other)
            .to_string()
            .as_str()
            .to_owned();
        let err = grab(&r.core, None, &address, &other).await.unwrap_err();
        assert_eq!((err.0, err.1["error"].as_str()), (409, Some("sniped")));
    }

    #[tokio::test]
    async fn bad_wallets_are_refused() {
        let r = rig(120);
        let address = g_hit(&r.core);
        let c = layout::encode_string(Kind::Contract, &[1; 32]);
        assert_eq!(grab(&r.core, None, &address, &c).await.unwrap_err().0, 400);
        let unfunded = stellar_strkey::ed25519::PublicKey(signing().verifying_key().to_bytes()).to_string();
        assert_eq!(
            grab(&r.core, None, &address, unfunded.as_str()).await.unwrap_err().0,
            400
        );
        assert_eq!(
            grab(&r.core, None, "GNOPE", &wallet_address(&r)).await.unwrap_err().0,
            404
        );
    }

    #[tokio::test]
    async fn tampering_and_strangers_are_refused_and_free_the_hit() {
        let r = rig(120);
        let address = g_hit(&r.core);
        let (order, xdr) = grabbed(&r, &address).await;
        let stranger = sign_as(&signing(), &r.core, &xdr);
        let err = submit(&r.core, &order, &stranger).await.unwrap_err();
        assert_eq!((err.0, err.1["error"].as_str()), (400, Some("bad_signature")));
        assert!(r.chain.sent.lock().unwrap().is_empty());
        assert_eq!(r.core.store.phase(&address), Some(Phase::Available));
        // The order is spent: it cannot be signed again, a new grab is needed.
        assert_eq!(submit(&r.core, &order, &stranger).await.unwrap_err().0, 404);
        let (order2, xdr2) = grabbed(&r, &address).await;
        let tampered = {
            let TransactionEnvelope::Tx(mut env) = TransactionEnvelope::from_xdr_base64(&xdr2, Limits::none()).unwrap()
            else {
                panic!()
            };
            env.tx.fee += 1;
            sign_as(
                &r.wallet,
                &r.core,
                &TransactionEnvelope::Tx(env).to_xdr_base64(Limits::none()).unwrap(),
            )
        };
        assert_eq!(
            submit(&r.core, &order2, &tampered).await.unwrap_err().1["error"],
            "bad_signature"
        );
    }

    #[tokio::test]
    async fn an_expired_order_is_refused() {
        let r = rig(0);
        let address = g_hit(&r.core);
        let (order, xdr) = grabbed(&r, &address).await;
        let err = submit(&r.core, &order, &sign_as(&r.wallet, &r.core, &xdr))
            .await
            .unwrap_err();
        assert_eq!((err.0, err.1["error"].as_str()), (410, Some("expired")));
        assert_eq!(r.core.store.phase(&address), Some(Phase::Available));
    }

    #[tokio::test]
    async fn create_account_collision_dumps_the_hit() {
        let r = rig(120);
        let address = g_hit(&r.core);
        let (order, xdr) = grabbed(&r, &address).await;
        let result = TransactionResult {
            fee_charged: 1,
            result: TransactionResultResult::TxFailed(
                vec![
                    OperationResult::OpInner(OperationResultTr::Payment(stellar_xdr::PaymentResult::Success)),
                    OperationResult::OpInner(OperationResultTr::CreateAccount(CreateAccountResult::AlreadyExist)),
                ]
                .try_into()
                .unwrap(),
            ),
            ext: TransactionResultExt::V0,
        };
        let result_xdr = result.to_xdr_base64(Limits::none()).unwrap();
        script_tx(
            &r,
            vec![Ok(TxOutcome::Failed {
                result_xdr: Some(result_xdr),
            })],
        );
        let err = submit(&r.core, &order, &sign_as(&r.wallet, &r.core, &xdr))
            .await
            .unwrap_err();
        assert_eq!(err.0, 410);
        assert!(r.core.store.view(&address).is_none());
        assert!(
            std::fs::read_to_string(&r.core.config.incidents_path)
                .unwrap()
                .contains("create_account_exists")
        );
    }

    #[tokio::test]
    async fn other_failures_release_the_hit() {
        let r = rig(120);
        let address = g_hit(&r.core);
        let (order, xdr) = grabbed(&r, &address).await;
        r.chain
            .send_script
            .lock()
            .unwrap()
            .push_back(Ok(SendOutcome::Rejected { result_xdr: None }));
        let err = submit(&r.core, &order, &sign_as(&r.wallet, &r.core, &xdr))
            .await
            .unwrap_err();
        assert_eq!((err.0, err.1["error"].as_str()), (422, Some("tx_failed")));
        assert_eq!(r.core.store.phase(&address), Some(Phase::Available));
    }

    #[tokio::test]
    async fn an_unknown_outcome_stays_locked_until_the_chain_decides() {
        let r = rig(120);
        let deployer = Deployer::Account(r.wallet.verifying_key().to_bytes());
        let address = c_hit(&r.core, deployer);
        let (order, xdr) = grabbed(&r, &address).await;
        let signed = sign_as(&r.wallet, &r.core, &xdr);
        let (status, body) = submit(&r.core, &order, &signed).await.unwrap();
        assert_eq!((status, body["status"].as_str()), (202, Some("pending")));
        assert_eq!(
            submit(&r.core, &order, &signed).await.unwrap_err().0,
            409,
            "never signed twice"
        );
        assert_eq!(order_status(&r.core, &order).unwrap()["status"], "pending");

        // Before max_time passes on chain: still locked.
        r.core.store.sweep(now() + 10_000);
        reconcile(&r.core).await;
        assert!(matches!(r.core.store.phase(&address), Some(Phase::Unknown { .. })));

        // The transaction landed after all.
        script_tx(&r, vec![Ok(TxOutcome::Success)]);
        reconcile(&r.core).await;
        assert!(r.core.store.view(&address).is_none());
        let row = r.core.db.get(&order).unwrap();
        assert_eq!(row.salt.as_deref(), Some(hex::encode([7u8; 32]).as_str()));
        assert_eq!(row.price_stroops, r.core.config.prices.price(4));
    }

    #[tokio::test]
    async fn an_unconfirmed_order_past_max_time_is_released_or_delivered() {
        for delivered in [false, true] {
            let r = rig(120);
            let address = g_hit(&r.core);
            let (order, xdr) = grabbed(&r, &address).await;
            let (status, _) = submit(&r.core, &order, &sign_as(&r.wallet, &r.core, &xdr))
                .await
                .unwrap();
            assert_eq!(status, 202);
            *r.chain.ledger.lock().unwrap() = LedgerInfo {
                sequence: 200,
                close_time: now() + 10_000,
                base_reserve: 5_000_000,
            };
            if delivered {
                let (_, key) = layout::decode(&address).unwrap();
                let mut account = crate::rpc::AccountInfo {
                    seq: 1,
                    balance: 1,
                    thresholds: [0; 4],
                    signers: vec![],
                };
                account.signers.push((wallet_address(&r), 1));
                r.chain.accounts.lock().unwrap().insert(key, account);
            }
            reconcile(&r.core).await;
            if delivered {
                assert!(r.core.store.view(&address).is_none());
                assert!(r.core.db.get(&order).is_some());
            } else {
                assert_eq!(r.core.store.phase(&address), Some(Phase::Available));
            }
            let _ = r.core.base_reserve.load(Ordering::Relaxed);
        }
    }

    #[tokio::test]
    async fn a_match_from_the_first_char_costs_the_premium() {
        let r = rig(120);
        let core = &r.core;
        let base = core.config.prices.price(5);
        let premium = core.config.anchor_premium_permille;
        assert_eq!(core.price(Kind::Contract, 25, false), base);
        assert_eq!(core.price(Kind::Contract, 25, true), base * premium / 1000);
        // GDEGEN (22 bits) and G?DEGEN (25 bits) both fix 5 letters, so the
        // one that reads from the top costs the premium more, never less.
        assert_eq!(
            core.price(Kind::Account, 22, true),
            core.price(Kind::Account, 25, false) * premium / 1000
        );
        assert!(core.price(Kind::Account, 22, true) > core.price(Kind::Account, 25, false));
        // The fee is the same for both kinds; a G buyer also funds the account.
        assert_eq!(
            core.price(Kind::Account, 25, true),
            core.price(Kind::Contract, 25, true)
        );
        assert_eq!(core.funding(Kind::Account), Some(core.starting_balance()));
        assert_eq!(core.funding(Kind::Contract), None);
    }

    #[tokio::test]
    async fn grabbing_again_with_the_same_wallet_returns_the_same_offer() {
        let r = rig(120);
        let address = g_hit(&r.core);
        let first = grab(&r.core, None, &address, &wallet_address(&r)).await.unwrap();
        let again = grab(&r.core, None, &address, &wallet_address(&r)).await.unwrap();
        assert_eq!(first["order"], again["order"]);
        assert_eq!(first["xdr"], again["xdr"]);
        assert!(again["expires_in"].as_u64().unwrap() <= 120);
    }

    #[tokio::test]
    async fn a_delivered_address_is_announced_gone() {
        let r = rig(120);
        let mut gone = r.core.gone.subscribe();
        let address = g_hit(&r.core);
        let (order, xdr) = grabbed(&r, &address).await;
        script_tx(&r, vec![Ok(TxOutcome::Success)]);
        let (status, _) = submit(&r.core, &order, &sign_as(&r.wallet, &r.core, &xdr))
            .await
            .unwrap();
        assert_eq!(status, 200);
        assert_eq!(gone.try_recv().unwrap(), address);
    }
}

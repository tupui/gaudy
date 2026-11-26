//! The browser module: thin wasm-bindgen wrappers over the `vanity` core.
//!
//! These exports are the module's whole surface, and none of them returns a
//! key or a salt, except [`release_contract`] once its payment succeeded:
//! - [`site`], [`quote`], [`format_xlm`]: the compiled config and prices;
//! - [`Engine`]: one per Web Worker; finds sit behind handles, and sales are
//!   built from the engine's own data;
//! - [`finalize_account`], [`release_contract`]: the two ends of a sale;
//! - [`account_key`], [`contract_key`], [`account_seq`], [`base_reserve`],
//!   [`oracle_call`], [`price_data`], [`outcome`]: the XDR the page sends to
//!   RPC and reads back;
//! - [`Rate`], [`receipt`]: the numbers of a receipt;
//! - [`build`], and with the `bench` feature `Bench`: the speed bench.
//!
//! Bytes cross as `Uint8Array`, addresses as strkeys, amounts in stroops as
//! numbers (exact below 2^53, far above any price) and sequence numbers as
//! `BigInt`.

use js_sys::{Array, Object, Reflect};
use vanity::amount;
use vanity::contract::{Deployer, SaltWalker};
use vanity::engine::{self, Engine as Core, Find};
#[cfg(feature = "bench")]
use vanity::g_ref::RefWalker;
use vanity::gate;
use vanity::grind::{Target, Walker};
use vanity::layout::{self, Kind};
use vanity::quote as quoting;
use vanity::rate::{self, RateSource};
use vanity::receipt::Receipt;
use vanity::site;
#[cfg(not(feature = "bench"))]
use vanity::words::{Grade, Tier};
#[cfg(feature = "bench")]
use vanity::words::{Grade, Tier, WordIndex};
use vanity::xdr::{self, OracleAsset, Outcome};
use vanity_fast::FastWalker;
use wasm_bindgen::prelude::*;

/// Reflector's Pulse oracles quote with 14 decimals.
const REFLECTOR_DECIMALS: u32 = 14;

fn object(fields: &[(&str, JsValue)]) -> Object {
    let o = Object::new();
    for (key, value) in fields {
        Reflect::set(&o, &JsValue::from_str(key), value).expect("a plain object");
    }
    o
}

fn error(e: impl std::fmt::Display) -> JsError {
    JsError::new(&e.to_string())
}

fn kind(text: &str) -> Result<Kind, JsError> {
    match text {
        "G" => Ok(Kind::Account),
        "C" => Ok(Kind::Contract),
        other => Err(error(format!("kind is G or C, not {other}"))),
    }
}

fn account(address: &str) -> Result<[u8; 32], JsError> {
    match layout::decode(address) {
        Some((Kind::Account, key)) => Ok(key),
        _ => Err(error(format!("{address} is not a G… address"))),
    }
}

fn contract(address: &str) -> Result<[u8; 32], JsError> {
    match layout::decode(address) {
        Some((Kind::Contract, id)) => Ok(id),
        _ => Err(error(format!("{address} is not a C… address"))),
    }
}

fn g(key: &[u8; 32]) -> String {
    layout::encode_string(Kind::Account, key)
}

fn c(id: &[u8; 32]) -> String {
    layout::encode_string(Kind::Contract, id)
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|b| format!("{b:02x}")).collect()
}

fn tier(tier: Tier) -> &'static str {
    match tier {
        Tier::Plain => "plain",
        Tier::Cool => "cool",
        Tier::Legendary => "legendary",
    }
}

/// The compiled config the page needs.
#[wasm_bindgen]
pub fn site() -> Object {
    let n = &site::NETWORK;
    let strings = |list: &[&str]| list.iter().map(|s| JsValue::from_str(s)).collect::<Array>();
    let feed = &site::FEED;
    let seller = &site::SELLER;
    object(&[
        ("network", n.name.into()),
        ("passphrase", n.passphrase.into()),
        ("payTo", n.pay_to.map(|k| g(&k)).into()),
        ("rpc", strings(n.rpc).into()),
        ("horizon", n.horizon.into()),
        ("explorer", n.explorer.into()),
        ("oracleXlm", c(&n.oracle_xlm).into()),
        ("oracleFx", c(&n.oracle_fx).into()),
        ("cap", (site::PRICES.cap as f64).into()),
        ("vatRate", site::SALE.vat_rate.text().into()),
        ("validSecs", (site::SALE.valid_secs as f64).into()),
        (
            "feed",
            object(&[
                (
                    "bars",
                    feed.bars.iter().map(|b| JsValue::from(*b)).collect::<Array>().into(),
                ),
                ("windowMs", feed.window_ms.into()),
                ("cooldownSecs", feed.cooldown_secs.into()),
            ])
            .into(),
        ),
        (
            "seller",
            object(&[
                ("name", seller.name.into()),
                ("address", seller.address.into()),
                ("vatId", seller.vat_id.into()),
                ("email", seller.email.into()),
            ])
            .into(),
        ),
    ])
}

/// Every placement of `word`, priced as a find would be.
#[wasm_bindgen]
pub fn quote(kind_letter: &str, word: &str, second: &str) -> Result<Array, JsError> {
    let kind = kind(kind_letter)?;
    let second = second
        .bytes()
        .next()
        .filter(|c| (b'A'..=b'D').contains(c))
        .unwrap_or(b'A');
    let target = Target {
        words: Some(site::index(kind)),
        ..Default::default()
    };
    let placements = quoting::quote(&target, kind, word, second).map_err(error)?;
    Ok(placements
        .into_iter()
        .map(|p| {
            JsValue::from(object(&[
                ("prefix", p.prefix.into()),
                ("suffix", p.suffix.into()),
                ("from", (p.from as u32).into()),
                ("picked", p.picked.into()),
                ("bits", p.bits.into()),
                ("price", (p.price as f64).into()),
            ]))
        })
        .collect())
}

/// Stroops as XLM text without trailing zeros: `25`, `7.5`.
#[wasm_bindgen(js_name = formatXlm)]
pub fn format_xlm(stroops: f64) -> String {
    amount::format_xlm(stroops as i64)
}

fn find(f: Find) -> JsValue {
    let spans: Array = f
        .found
        .spans
        .iter()
        .map(|s| {
            let tier = match s.grade {
                Grade::Word(t) => tier(t),
                Grade::Denied => "denied",
            };
            JsValue::from(object(&[
                ("start", (s.start as u32).into()),
                ("len", (s.len as u32).into()),
                ("word", s.word.as_str().into()),
                ("tier", tier.into()),
            ]))
        })
        .collect();
    object(&[
        ("handle", f.handle.into()),
        ("address", f.address.into()),
        ("price", (f.found.price as f64).into()),
        ("bits", f.found.bits.into()),
        ("hunt", f.found.hunt.map(|h| h as f64).into()),
        ("spans", spans.into()),
    ])
    .into()
}

/// A worker's grinder over this build's network. Outside it a find is a
/// handle.
#[wasm_bindgen]
pub struct Engine {
    inner: Core,
}

#[wasm_bindgen]
impl Engine {
    /// `kind` is `G` or `C`; a `C` engine grinds salts for `deployer`.
    #[wasm_bindgen(constructor)]
    pub fn new(kind_letter: &str, deployer: Option<String>) -> Result<Engine, JsError> {
        let kind = kind(kind_letter)?;
        let mut target = Target {
            words: Some(site::index(kind)),
            ..Default::default()
        };
        let walker: Box<dyn Walker> = match kind {
            Kind::Account => Box::new(FastWalker::new(256)),
            Kind::Contract => {
                let deployer = deployer
                    .as_deref()
                    .and_then(Deployer::parse)
                    .ok_or_else(|| error("a C engine needs its deployer, a G or C address"))?;
                target.scope = Some((deployer, site::NETWORK.id));
                Box::new(SaltWalker::new(site::NETWORK.id, deployer, 1024))
            }
        };
        Ok(Engine {
            inner: Core::new(kind, walker, target),
        })
    }

    /// Replaces the hunts: an array of `{id, prefix, suffix}`. A denied or
    /// malformed pattern refuses them all.
    #[wasm_bindgen(js_name = setHunts)]
    pub fn set_hunts(&mut self, hunts: Array) -> Result<(), JsError> {
        let field =
            |hunt: &JsValue, key: &str| Reflect::get(hunt, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED);
        let mut parsed = Vec::new();
        for hunt in hunts.iter() {
            let id = field(&hunt, "id")
                .as_f64()
                .ok_or_else(|| error("a hunt needs a numeric id"))? as u64;
            let prefix = field(&hunt, "prefix").as_string().unwrap_or_default();
            let suffix = field(&hunt, "suffix").as_string().unwrap_or_default();
            parsed.push((id, prefix, suffix));
        }
        let borrowed: Vec<(u64, &str, &str)> = parsed.iter().map(|(i, p, s)| (*i, p.as_str(), s.as_str())).collect();
        self.inner.set_hunts(&borrowed).map_err(error)
    }

    /// Runs `batches` batches: `{tried, finds}`.
    pub fn grind(&mut self, batches: u32) -> Object {
        let (tried, finds) = self.inner.grind(batches);
        object(&[
            ("tried", (tried as f64).into()),
            ("finds", finds.into_iter().map(find).collect::<Array>().into()),
        ])
    }

    /// Drops a find and its secret.
    pub fn forget(&mut self, handle: u32) {
        self.inner.forget(handle);
    }

    /// The `G` sale of a find to `wallet`: `{tx, hash, unsigned, vanity,
    /// vanitySignature, price, funding, maxTime}`. The wallet signs
    /// `unsigned`; [`finalize_account`] adds the rest.
    #[wasm_bindgen(js_name = sellAccount)]
    pub fn sell_account(
        &self,
        handle: u32,
        wallet: &str,
        wallet_seq: i64,
        base_reserve: u32,
        now: f64,
        shown_price: f64,
    ) -> Result<Object, JsError> {
        let offer = self
            .inner
            .sell_account(
                handle,
                &account(wallet)?,
                wallet_seq,
                i64::from(base_reserve),
                now as u64,
                shown_price as i64,
            )
            .map_err(error)?;
        let unsigned = vanity::sale::unsigned_envelope(&offer.built);
        Ok(object(&[
            ("tx", js_sys::Uint8Array::from(offer.built.tx.as_slice()).into()),
            ("hash", hex(&offer.built.hash).into()),
            ("unsigned", js_sys::Uint8Array::from(unsigned.as_slice()).into()),
            ("vanity", g(&offer.vanity).into()),
            (
                "vanitySignature",
                js_sys::Uint8Array::from(&offer.vanity_signature[..]).into(),
            ),
            ("price", (offer.price as f64).into()),
            ("funding", (offer.funding as f64).into()),
            ("maxTime", (offer.max_time as f64).into()),
        ]))
    }

    /// The `C` sale of a find to `wallet`: `{tx, hash, unsigned, escrow, price,
    /// maxTime}`. The page keeps `escrow` until [`release_contract`] opens it.
    #[wasm_bindgen(js_name = sellContract)]
    pub fn sell_contract(
        &self,
        handle: u32,
        wallet: &str,
        wallet_seq: i64,
        now: f64,
        shown_price: f64,
    ) -> Result<Object, JsError> {
        let offer = self
            .inner
            .sell_contract(handle, &account(wallet)?, wallet_seq, now as u64, shown_price as i64)
            .map_err(error)?;
        let unsigned = vanity::sale::unsigned_envelope(&offer.built);
        Ok(object(&[
            ("tx", js_sys::Uint8Array::from(offer.built.tx.as_slice()).into()),
            ("hash", hex(&offer.built.hash).into()),
            ("unsigned", js_sys::Uint8Array::from(unsigned.as_slice()).into()),
            ("escrow", js_sys::Uint8Array::from(offer.escrow.as_slice()).into()),
            ("price", (offer.price as f64).into()),
            ("maxTime", (offer.max_time as f64).into()),
        ]))
    }
}

/// The envelope to submit for a `G` sale: refuses anything but the offered
/// transaction signed by `wallet`.
#[wasm_bindgen(js_name = finalizeAccount)]
pub fn finalize_account(
    tx: &[u8],
    wallet: &str,
    signed: &[u8],
    vanity: &str,
    vanity_signature: &[u8],
) -> Result<Vec<u8>, JsError> {
    let signature: [u8; 64] = vanity_signature
        .try_into()
        .map_err(|_| error("a signature is 64 bytes"))?;
    engine::finalize_account(
        &site::NETWORK,
        tx,
        &account(wallet)?,
        signed,
        &account(vanity)?,
        &signature,
    )
    .map_err(error)
}

/// Refuses a signed envelope unless it is exactly `tx` signed by `wallet`.
/// A `C` payment is submitted as the wallet signed it, so this runs first:
/// [`release_contract`] would refuse an altered one after it was paid.
#[wasm_bindgen(js_name = checkSigned)]
pub fn check_signed(tx: &[u8], wallet: &str, signed: &[u8]) -> Result<(), JsError> {
    let built = vanity::sale::Built {
        tx: tx.to_vec(),
        hash: vanity::sale::tx_hash(&site::NETWORK.id, tx),
    };
    vanity::sale::wallet_signature(&built, &account(wallet)?, signed)
        .map(|_| ())
        .map_err(error)
}

/// The salt of a paid `C` sale: `escrow` from [`Engine::sell_contract`], and
/// the envelope and result `getTransaction` returned for it.
#[wasm_bindgen(js_name = releaseContract)]
pub fn release_contract(escrow: &[u8], envelope: &[u8], result: &[u8]) -> Result<Vec<u8>, JsError> {
    gate::release(&site::ESCROW_KEY, escrow, envelope, result)
        .map(|salt| salt.to_vec())
        .map_err(error)
}

/// The ledger key of an account, for `getLedgerEntries`.
#[wasm_bindgen(js_name = accountKey)]
pub fn account_key(address: &str) -> Result<Vec<u8>, JsError> {
    Ok(xdr::account_key(&account(address)?))
}

/// The ledger key of a contract's instance: present once it is deployed.
#[wasm_bindgen(js_name = contractKey)]
pub fn contract_key(address: &str) -> Result<Vec<u8>, JsError> {
    Ok(xdr::contract_instance_key(&contract(address)?))
}

/// The sequence number in an account's ledger entry.
#[wasm_bindgen(js_name = accountSeq)]
pub fn account_seq(entry: &[u8]) -> Result<i64, JsError> {
    xdr::account_seq(entry).map_err(error)
}

/// The base reserve in a ledger header, in stroops.
#[wasm_bindgen(js_name = baseReserve)]
pub fn base_reserve(header: &[u8]) -> Result<u32, JsError> {
    xdr::base_reserve(header).map_err(error)
}

/// An envelope to simulate: Reflector's `lastprice`, or `price` at `at`
/// (Unix seconds), of XLM (`which = "xlm"`) or EUR (`"fx"`), both in USD.
#[wasm_bindgen(js_name = oracleCall)]
pub fn oracle_call(which: &str, at: Option<f64>) -> Result<Vec<u8>, JsError> {
    let n = &site::NETWORK;
    let source = n.pay_to.ok_or_else(|| error("this build has no PAY_TO"))?;
    let (oracle, symbol) = match which {
        "xlm" => (n.oracle_xlm, "XLM"),
        "fx" => (n.oracle_fx, "EUR"),
        other => return Err(error(format!("oracle is xlm or fx, not {other}"))),
    };
    xdr::oracle_call(&source, &oracle, OracleAsset::Other(symbol), at.map(|t| t as u64)).map_err(error)
}

/// A simulated oracle answer: `null`, or `{price, timestamp}` with the price
/// as a decimal string (14 decimals).
#[wasm_bindgen(js_name = priceData)]
pub fn price_data(retval: &[u8]) -> Result<JsValue, JsError> {
    Ok(match xdr::price_data(retval).map_err(error)? {
        None => JsValue::NULL,
        Some((price, timestamp)) => object(&[
            ("price", price.to_string().into()),
            ("timestamp", (timestamp as f64).into()),
        ])
        .into(),
    })
}

/// A sale's result: `{ok, taken, code}`. `taken` means the account already
/// exists, and nothing moved.
#[wasm_bindgen]
pub fn outcome(result: &[u8]) -> Result<Object, JsError> {
    let outcome = xdr::outcome(result).map_err(error)?;
    let (ok, code) = match &outcome {
        Outcome::Success { .. } => (true, 0),
        Outcome::Failed { code, .. } => (false, *code),
    };
    Ok(object(&[
        ("ok", ok.into()),
        ("taken", outcome.account_exists().into()),
        ("code", code.into()),
    ]))
}

/// An XLM/EUR rate with its source and time.
#[wasm_bindgen]
pub struct Rate {
    inner: rate::Rate,
}

#[wasm_bindgen]
impl Rate {
    /// From Reflector's XLM and EUR prices in USD, as decimal strings.
    pub fn reflector(xlm_usd: &str, eur_usd: &str, timestamp: f64) -> Result<Rate, JsError> {
        let parse = |s: &str| s.parse::<i128>().map_err(error);
        rate::Rate::from_reflector(parse(xlm_usd)?, parse(eur_usd)?, REFLECTOR_DECIMALS, timestamp as u64)
            .map(|inner| Rate { inner })
            .map_err(error)
    }

    /// From Kraken's XLMEUR trade price, such as `0.32237600`.
    pub fn kraken(price: &str, timestamp: f64) -> Result<Rate, JsError> {
        rate::Rate::from_kraken(price, timestamp as u64)
            .map(|inner| Rate { inner })
            .map_err(error)
    }
}

/// EUR per XLM as decimal text without trailing zeros.
fn rate_text(r: &rate::Rate) -> String {
    let (whole, frac) = (r.units() / rate::SCALE, r.units() % rate::SCALE);
    let text = format!("{whole}.{frac:014}");
    text.trim_end_matches('0').trim_end_matches('.').to_string()
}

/// A receipt's numbers for a price in stroops: `{price, net, vat, vatRate,
/// eur}`, where `eur` is `null` without a rate, or `{price, net, vat}` in
/// cents with `rate`, `source` and `timestamp`.
#[wasm_bindgen]
pub fn receipt(price: f64, rate: Option<Rate>) -> Object {
    let r = Receipt::new(price as i64, site::SALE.vat_rate, rate.as_ref().map(|r| &r.inner));
    let eur = r.eur.map_or(JsValue::NULL, |e| {
        let source = match e.rate.source() {
            RateSource::Reflector => "Reflector",
            RateSource::Kraken => "Kraken",
        };
        object(&[
            ("price", (e.price as f64).into()),
            ("net", (e.net as f64).into()),
            ("vat", (e.vat as f64).into()),
            ("rate", rate_text(&e.rate).into()),
            ("source", source.into()),
            ("timestamp", (e.rate.timestamp() as f64).into()),
        ])
        .into()
    });
    object(&[
        ("price", (r.price as f64).into()),
        ("net", (r.net as f64).into()),
        ("vat", (r.vat as f64).into()),
        ("vatRate", r.vat_rate.text().into()),
        ("eur", eur),
    ])
}

#[cfg(feature = "bench")]
const BENCH_DEPLOYER: &str = "GAAZI4TCR3TY5OJHCTJC2A4QSY6CJWJH5IAJTGKIN2ER7LBNVKOCCWN7";

/// One kernel on one word index, run batch by batch, for the speed bench.
#[cfg(feature = "bench")]
#[wasm_bindgen]
pub struct Bench {
    walker: Box<dyn Walker>,
    target: Target,
    hits: Vec<vanity::grind::Hit>,
    found: u32,
}

#[cfg(feature = "bench")]
#[wasm_bindgen]
impl Bench {
    /// `kernel` is `fast`, `ref` (both `G`) or `salt` (`C`). `index` is
    /// `none` (the pure kernel), `words` (the legendary, cool and deny lists)
    /// or `full` (every list, the plain one too).
    #[wasm_bindgen(constructor)]
    pub fn new(kernel: &str, index: &str) -> Result<Bench, JsError> {
        let kind = if kernel == "salt" {
            Kind::Contract
        } else {
            Kind::Account
        };
        let walker: Box<dyn Walker> = match kernel {
            "fast" => Box::new(FastWalker::new(256)),
            "ref" => Box::new(RefWalker::new(1024)),
            "salt" => {
                let deployer = Deployer::parse(BENCH_DEPLOYER).ok_or_else(|| error("bad deployer"))?;
                Box::new(SaltWalker::new(site::TESTNET.id, deployer, 1024))
            }
            other => return Err(error(format!("unknown kernel {other}"))),
        };
        let words = match index {
            "none" => None,
            "words" => {
                let listed = site::words().filter(|(_, grade)| *grade != Grade::Word(Tier::Plain));
                Some(WordIndex::new(kind, listed, site::MIN_LEN, kind == Kind::Contract))
            }
            "full" => Some(site::index(kind)),
            other => return Err(error(format!("unknown index {other}"))),
        };
        Ok(Bench {
            walker,
            target: Target {
                words,
                ..Default::default()
            },
            hits: Vec::new(),
            found: 0,
        })
    }

    /// Runs `batches` batches and returns how many candidates were tried.
    pub fn run(&mut self, batches: u32) -> f64 {
        let mut tried = 0u64;
        for _ in 0..batches {
            tried += self.walker.batch(&self.target, &mut self.hits);
            self.found += self.hits.len() as u32;
            self.hits.clear();
        }
        tried as f64
    }

    /// Hits reported so far.
    pub fn found(&self) -> u32 {
        self.found
    }
}

/// How this module was built: the field limbs, and `+simd` with SIMD128.
#[wasm_bindgen]
pub fn build() -> String {
    let field = if cfg!(feature = "field32") {
        "field32"
    } else {
        "field64"
    };
    let simd = if cfg!(target_feature = "simd128") { "+simd" } else { "" };
    format!("{field}{simd}")
}

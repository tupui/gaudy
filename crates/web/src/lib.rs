//! The browser module: thin wasm-bindgen wrappers over the `vanity` core.
//!
//! These exports are the module's whole surface, and none of them returns a
//! key or a salt, except [`release_contract`] once its payment succeeded:
//! - [`site()`], [`quote`], [`format_xlm`], [`funding`]: the compiled config
//!   and prices;
//! - [`Engine`]: one per Web Worker; finds sit behind handles, and sales are
//!   built from the engine's own data;
//! - [`finalize_account`], [`check_signed`], [`release_contract`]: the checks
//!   at the two ends of a sale;
//! - [`account_key`], [`contract_key`], [`account_seq`], [`base_reserve`],
//!   [`oracle_call`], [`price_data`], [`outcome`]: the XDR the page sends to
//!   RPC and reads back;
//! - [`Rate`], [`receipt`]: the numbers of a receipt;
//! - [`build`], and with the `bench` feature `Bench`: the speed bench.
//!
//! Bytes cross as `Uint8Array`, addresses as strkeys, amounts in stroops as
//! numbers (exact below 2^53, far above any price) and sequence numbers as
//! `BigInt`. A refusal is an `Error` whose `name` says which: `input`,
//! `pattern`, `denied`, `gone`, `mismatch`, `price`, `deal`, `badsig`,
//! `escrow`, `failed`, `xdr` or `config`.

use std::cell::OnceCell;

use js_sys::{Array, Object, Reflect, Uint8Array, Uint32Array};
use vanity::amount;
use vanity::contract::{Deployer, SaltWalker};
use vanity::engine::{self, Buyer, Engine as Core, EngineError, Find};
#[cfg(feature = "bench")]
use vanity::g_ref::RefWalker;
use vanity::gate::{self, GateError};
use vanity::grind::{Target, Walker};
use vanity::layout::{self, Kind};
use vanity::quote::{self as quoting, QuoteError};
use vanity::rate::{self, RateSource};
use vanity::receipt::Receipt;
use vanity::sale::{self, Built, SaleError};
use vanity::site;
#[cfg(not(feature = "bench"))]
use vanity::words::{Grade, Tier};
#[cfg(feature = "bench")]
use vanity::words::{Grade, Tier, WordIndex};
use vanity::xdr::{self, OracleAsset, Outcome, XdrError};
use vanity_fast::FastWalker;
use vanity_fast::gpu::{self, GpuWalker, Probe};
use wasm_bindgen::prelude::*;

fn object(fields: &[(&str, JsValue)]) -> Object {
    let o = Object::new();
    for (key, value) in fields {
        Reflect::set(&o, &JsValue::from_str(key), value).expect("a plain object");
    }
    o
}

fn bytes(data: &[u8]) -> JsValue {
    Uint8Array::from(data).into()
}

fn words(data: &[u32]) -> JsValue {
    Uint32Array::from(data).into()
}

/// A refusal the page tells apart by its `name`; the message is for people.
fn fail(name: &str, e: impl std::fmt::Display) -> JsValue {
    let error = js_sys::Error::new(&e.to_string());
    error.set_name(name);
    error.into()
}

fn input(e: impl std::fmt::Display) -> JsValue {
    fail("input", e)
}

fn xdr_error(e: XdrError) -> JsValue {
    fail("xdr", e)
}

fn sale_error(e: SaleError) -> JsValue {
    let name = if matches!(e, SaleError::Deal(_)) {
        "deal"
    } else {
        "badsig"
    };
    fail(name, e)
}

fn engine_error(e: EngineError) -> JsValue {
    let name = match &e {
        EngineError::Gone => "gone",
        EngineError::Mismatch | EngineError::WrongKind => "mismatch",
        EngineError::Price { .. } => "price",
        EngineError::Denied => "denied",
        EngineError::Pattern(_) => "pattern",
        EngineError::Sale(e) => return sale_error(*e),
        EngineError::NoPayee | EngineError::Key(_) => "config",
    };
    fail(name, e)
}

fn kind(text: &str) -> Result<Kind, JsValue> {
    match text {
        "G" => Ok(Kind::Account),
        "C" => Ok(Kind::Contract),
        other => Err(input(format!("kind is G or C, not {other}"))),
    }
}

fn account(address: &str) -> Result<[u8; 32], JsValue> {
    match layout::decode(address) {
        Some((Kind::Account, key)) => Ok(key),
        _ => Err(input(format!("{address} is not a G… address"))),
    }
}

fn contract(address: &str) -> Result<[u8; 32], JsValue> {
    match layout::decode(address) {
        Some((Kind::Contract, id)) => Ok(id),
        _ => Err(input(format!("{address} is not a C… address"))),
    }
}

fn buyer(wallet: &str, seq: i64, now: f64) -> Result<Buyer, JsValue> {
    Ok(Buyer {
        wallet: account(wallet)?,
        seq,
        now: now as u64,
    })
}

fn g(key: &[u8; 32]) -> String {
    layout::encode_string(Kind::Account, key)
}

fn hex(data: &[u8]) -> String {
    data.iter().map(|b| format!("{b:02x}")).collect()
}

fn tier(tier: Tier) -> &'static str {
    match tier {
        Tier::Plain => "plain",
        Tier::Cool => "cool",
        Tier::Legendary => "legendary",
    }
}

/// What the page reads of the compiled config.
#[wasm_bindgen]
pub fn site() -> Object {
    let n = &site::NETWORK;
    let seller = &site::SELLER;
    object(&[
        ("network", n.name.into()),
        ("passphrase", n.passphrase.into()),
        ("payTo", n.pay_to.map(|k| g(&k)).into()),
        (
            "rpc",
            n.rpc.iter().map(|s| JsValue::from_str(s)).collect::<Array>().into(),
        ),
        ("horizon", n.horizon.into()),
        ("explorer", n.explorer.into()),
        (
            "feed",
            object(&[
                ("windowMs", site::FEED.window_ms.into()),
                ("cooldownSecs", site::FEED.cooldown_secs.into()),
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

/// The stroops a new account starts with on top of the price, at this base
/// reserve.
#[wasm_bindgen]
pub fn funding(base_reserve: u32) -> f64 {
    engine::funding(i64::from(base_reserve)) as f64
}

thread_local! {
    /// The pricing target of each kind, built on the first quote: a quote
    /// runs on every keystroke.
    static QUOTING: [OnceCell<Target>; 2] = const { [OnceCell::new(), OnceCell::new()] };
}

/// Every placement of `word`, priced as a find would be.
#[wasm_bindgen]
pub fn quote(kind_letter: &str, word: &str, second: &str) -> Result<Array, JsValue> {
    let kind = kind(kind_letter)?;
    let second = second
        .bytes()
        .next()
        .filter(|c| (b'A'..=b'D').contains(c))
        .unwrap_or(b'A');
    let slot = match kind {
        Kind::Account => 0,
        Kind::Contract => 1,
    };
    let placements = QUOTING.with(|targets| {
        let target = targets[slot].get_or_init(|| Target {
            words: Some(site::index(kind)),
            ..Default::default()
        });
        quoting::quote(target, kind, word, second)
    });
    let placements = placements.map_err(|e| match e {
        QuoteError::Denied => fail("denied", e),
        QuoteError::Pattern(_) => fail("pattern", e),
    })?;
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

/// The GPU's share of a `G` engine: its jobs, and the probe it has to pass.
struct Gpu {
    walker: GpuWalker,
    probe: Option<Probe>,
}

/// A worker's grinder over this build's network. Outside it a find is a
/// handle.
#[wasm_bindgen]
pub struct Engine {
    inner: Core,
    gpu: Option<Gpu>,
}

fn no_gpu() -> JsValue {
    fail("gpu", "gpuStart comes first, on a G engine")
}

#[wasm_bindgen]
impl Engine {
    /// `kind` is `G` or `C`; a `C` engine grinds salts for `deployer`.
    #[wasm_bindgen(constructor)]
    pub fn new(kind_letter: &str, deployer: Option<String>) -> Result<Engine, JsValue> {
        let kind = kind(kind_letter)?;
        let mut target = Target {
            words: Some(site::index(kind)),
            ..Default::default()
        };
        let walker: Box<dyn Walker> = match kind {
            Kind::Account => Box::new(FastWalker::new(vanity_fast::HALF_BATCH)),
            Kind::Contract => {
                let deployer = deployer
                    .as_deref()
                    .and_then(Deployer::parse)
                    .ok_or_else(|| input("a C engine needs its deployer, a G or C address"))?;
                target.scope = Some((deployer, site::NETWORK.id));
                Box::new(SaltWalker::new(site::NETWORK.id, deployer, 1024))
            }
        };
        Ok(Engine {
            inner: Core::new(kind, walker, target),
            gpu: None,
        })
    }

    /// Replaces the hunts: an array of `{id, prefix, suffix}`. A denied or
    /// malformed pattern refuses them all.
    #[wasm_bindgen(js_name = setHunts)]
    pub fn set_hunts(&mut self, hunts: Array) -> Result<(), JsValue> {
        let field =
            |hunt: &JsValue, key: &str| Reflect::get(hunt, &JsValue::from_str(key)).unwrap_or(JsValue::UNDEFINED);
        let mut parsed = Vec::new();
        for hunt in hunts.iter() {
            let id = field(&hunt, "id")
                .as_f64()
                .ok_or_else(|| input("a hunt needs a numeric id"))? as u64;
            let prefix = field(&hunt, "prefix").as_string().unwrap_or_default();
            let suffix = field(&hunt, "suffix").as_string().unwrap_or_default();
            parsed.push((id, prefix, suffix));
        }
        let borrowed: Vec<(u64, &str, &str)> = parsed.iter().map(|(i, p, s)| (*i, p.as_str(), s.as_str())).collect();
        self.inner.set_hunts(&borrowed).map_err(engine_error)
    }

    /// Runs `batches` batches: `{tried, finds}`.
    pub fn grind(&mut self, batches: u32) -> Object {
        let (tried, finds) = self.inner.grind(batches);
        object(&[
            ("tried", (tried as f64).into()),
            ("finds", finds.into_iter().map(find).collect::<Array>().into()),
        ])
    }

    /// Starts this `G` engine's GPU jobs: `{half, record, table, filters}`,
    /// what the shader (`web/src/grind/shader.js`) is built and fed with. All
    /// of it, as all the GPU is given after, is public: no scalar leaves.
    #[wasm_bindgen(js_name = gpuStart)]
    pub fn gpu_start(&mut self) -> Result<Object, JsValue> {
        if self.inner.kind() != Kind::Account {
            return Err(no_gpu());
        }
        self.gpu = Some(Gpu {
            walker: GpuWalker::default(),
            probe: None,
        });
        Ok(object(&[
            ("half", (gpu::HALF as u32).into()),
            ("record", (gpu::RECORD as u32).into()),
            ("table", words(&gpu::table_limbs())),
            ("filters", words(&gpu::filters(self.inner.target()))),
        ]))
    }

    /// Ends this engine's GPU jobs: those not answered yet are wiped. The
    /// finds already made stay.
    #[wasm_bindgen(js_name = gpuStop)]
    pub fn gpu_stop(&mut self) {
        self.gpu = None;
    }

    /// The hunts as the shader tests them, four words each: a mask and a
    /// value for a payload's first 32 bits, and for its last four characters.
    #[wasm_bindgen(js_name = gpuHunts)]
    pub fn gpu_hunts(&self) -> Uint32Array {
        let hunts = &self.inner.target().hunts;
        Uint32Array::from(hunts.iter().flat_map(|(_, p)| p.gpu()).collect::<Vec<_>>().as_slice())
    }

    /// The constants of a probe of `centers` centers, for [`Engine::gpu_probed`].
    #[wasm_bindgen(js_name = gpuProbe)]
    pub fn gpu_probe(&mut self, centers: u32) -> Result<Uint32Array, JsValue> {
        let gpu = self.gpu.as_mut().ok_or_else(no_gpu)?;
        let (probe, constants) = Probe::new(centers as usize);
        gpu.probe = Some(probe);
        Ok(Uint32Array::from(constants.as_slice()))
    }

    /// Whether the GPU's `records` for the last probe are exactly what this
    /// module's own kernel finds there under the current hunts.
    #[wasm_bindgen(js_name = gpuProbed)]
    pub fn gpu_probed(&mut self, records: &[u32]) -> Result<bool, JsValue> {
        let probe = self.gpu.as_mut().and_then(|gpu| gpu.probe.take()).ok_or_else(no_gpu)?;
        Ok(probe.passes(records, self.inner.target()))
    }

    /// The next job, of `centers` centers: `{id, centers}`, their constants.
    #[wasm_bindgen(js_name = gpuJob)]
    pub fn gpu_job(&mut self, centers: u32) -> Result<Object, JsValue> {
        let gpu = self.gpu.as_mut().ok_or_else(no_gpu)?;
        let (id, constants) = gpu.walker.job(centers as usize);
        Ok(object(&[("id", id.into()), ("centers", words(&constants))]))
    }

    /// What the GPU found in job `id`: `{tried, finds}`, as [`Engine::grind`].
    /// Each key is made from its own scalar and has to have the record's
    /// `y`; if one does not, this throws a `gpu` error, and the GPU must not
    /// be used again.
    #[wasm_bindgen(js_name = gpuDone)]
    pub fn gpu_done(&mut self, id: u32, records: &[u32]) -> Result<Object, JsValue> {
        let gpu = self.gpu.as_mut().ok_or_else(no_gpu)?;
        let mut hits = Vec::new();
        let tried = gpu
            .walker
            .done(id, records, self.inner.target(), &mut hits)
            .map_err(|_| fail("gpu", "the GPU's answer is wrong"))?;
        let finds = self.inner.keep(hits);
        Ok(object(&[
            ("tried", (tried as f64).into()),
            ("finds", finds.into_iter().map(find).collect::<Array>().into()),
        ]))
    }

    /// Drops a find and its secret.
    pub fn forget(&mut self, handle: u32) {
        self.inner.forget(handle);
    }

    /// The `G` sale of the find `handle`, which must be `address`, to
    /// `wallet`: `{tx, hash, unsigned, vanity, vanitySignature, price,
    /// funding, maxTime}`. The wallet signs `unsigned`; [`finalize_account`]
    /// adds the rest.
    #[wasm_bindgen(js_name = sellAccount)]
    #[allow(clippy::too_many_arguments)] // one flat call for JS
    pub fn sell_account(
        &self,
        handle: u32,
        address: &str,
        wallet: &str,
        wallet_seq: i64,
        base_reserve: u32,
        now: f64,
        shown_price: f64,
    ) -> Result<Object, JsValue> {
        let offer = self
            .inner
            .sell_account(
                handle,
                address,
                &buyer(wallet, wallet_seq, now)?,
                i64::from(base_reserve),
                shown_price as i64,
            )
            .map_err(engine_error)?;
        Ok(object(&[
            ("tx", bytes(&offer.built.tx)),
            ("hash", hex(&offer.built.hash).into()),
            ("unsigned", bytes(&sale::unsigned_envelope(&offer.built))),
            ("vanity", g(&offer.vanity).into()),
            ("vanitySignature", bytes(&offer.vanity_signature)),
            ("price", (offer.price as f64).into()),
            ("funding", (offer.funding as f64).into()),
            ("maxTime", (offer.max_time as f64).into()),
        ]))
    }

    /// The `C` sale of the find `handle`, which must be `address`, to
    /// `wallet`: `{tx, hash, unsigned, escrow, price, maxTime}`. The page
    /// keeps `escrow` until [`release_contract`] opens it.
    #[wasm_bindgen(js_name = sellContract)]
    pub fn sell_contract(
        &self,
        handle: u32,
        address: &str,
        wallet: &str,
        wallet_seq: i64,
        now: f64,
        shown_price: f64,
    ) -> Result<Object, JsValue> {
        let offer = self
            .inner
            .sell_contract(handle, address, &buyer(wallet, wallet_seq, now)?, shown_price as i64)
            .map_err(engine_error)?;
        Ok(object(&[
            ("tx", bytes(&offer.built.tx)),
            ("hash", hex(&offer.built.hash).into()),
            ("unsigned", bytes(&sale::unsigned_envelope(&offer.built))),
            ("escrow", bytes(&offer.escrow)),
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
) -> Result<Vec<u8>, JsValue> {
    let signature: [u8; 64] = vanity_signature
        .try_into()
        .map_err(|_| input("a signature is 64 bytes"))?;
    engine::finalize_account(
        &site::NETWORK,
        tx,
        &account(wallet)?,
        signed,
        &account(vanity)?,
        &signature,
    )
    .map_err(engine_error)
}

/// Refuses a signed envelope unless it is exactly `tx` signed by `wallet`.
/// A `C` payment is submitted as the wallet signed it, so this runs first:
/// [`release_contract`] would refuse an altered one after it was paid.
#[wasm_bindgen(js_name = checkSigned)]
pub fn check_signed(tx: &[u8], wallet: &str, signed: &[u8]) -> Result<(), JsValue> {
    let built = Built {
        tx: tx.to_vec(),
        hash: sale::tx_hash(&site::NETWORK.id, tx),
    };
    sale::wallet_signature(&built, &account(wallet)?, signed)
        .map(|_| ())
        .map_err(sale_error)
}

/// The salt of a paid `C` sale: `escrow` from [`Engine::sell_contract`], and
/// the envelope and result the network returned for its transaction.
#[wasm_bindgen(js_name = releaseContract)]
pub fn release_contract(escrow: &[u8], envelope: &[u8], result: &[u8]) -> Result<Vec<u8>, JsValue> {
    gate::release(&site::ESCROW_KEY, escrow, envelope, result)
        .map(|salt| salt.to_vec())
        .map_err(|e| match e {
            GateError::Sale(e) => sale_error(e),
            GateError::Failed => fail("failed", e),
            e => fail("escrow", e),
        })
}

/// The ledger key of an account, for `getLedgerEntries`.
#[wasm_bindgen(js_name = accountKey)]
pub fn account_key(address: &str) -> Result<Vec<u8>, JsValue> {
    Ok(xdr::account_key(&account(address)?))
}

/// The ledger key of a contract's instance: present once it is deployed.
#[wasm_bindgen(js_name = contractKey)]
pub fn contract_key(address: &str) -> Result<Vec<u8>, JsValue> {
    Ok(xdr::contract_instance_key(&contract(address)?))
}

/// The sequence number in an account's ledger entry.
#[wasm_bindgen(js_name = accountSeq)]
pub fn account_seq(entry: &[u8]) -> Result<i64, JsValue> {
    xdr::account_seq(entry).map_err(xdr_error)
}

/// The base reserve in a ledger header, in stroops.
#[wasm_bindgen(js_name = baseReserve)]
pub fn base_reserve(header: &[u8]) -> Result<u32, JsValue> {
    xdr::base_reserve(header).map_err(xdr_error)
}

/// An envelope to simulate: Reflector's `lastprice`, or `price` at `at`
/// (Unix seconds), of XLM (`which = "xlm"`) or EUR (`"fx"`), both in USD.
#[wasm_bindgen(js_name = oracleCall)]
pub fn oracle_call(which: &str, at: Option<f64>) -> Result<Vec<u8>, JsValue> {
    let n = &site::NETWORK;
    let source = n.pay_to.ok_or_else(|| fail("config", "this build has no PAY_TO"))?;
    let (oracle, symbol) = match which {
        "xlm" => (n.oracle_xlm, "XLM"),
        "fx" => (n.oracle_fx, "EUR"),
        other => return Err(input(format!("oracle is xlm or fx, not {other}"))),
    };
    xdr::oracle_call(&source, &oracle, OracleAsset::Other(symbol), at.map(|t| t as u64)).map_err(xdr_error)
}

/// A simulated oracle answer: `null`, or `{price, timestamp}` with the price
/// as a decimal string (14 decimals).
#[wasm_bindgen(js_name = priceData)]
pub fn price_data(retval: &[u8]) -> Result<JsValue, JsValue> {
    Ok(match xdr::price_data(retval).map_err(xdr_error)? {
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
pub fn outcome(result: &[u8]) -> Result<Object, JsValue> {
    let outcome = xdr::outcome(result).map_err(xdr_error)?;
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
    pub fn reflector(xlm_usd: &str, eur_usd: &str, timestamp: f64) -> Result<Rate, JsValue> {
        let parse = |s: &str| s.parse::<i128>().map_err(input);
        rate::Rate::from_reflector(parse(xlm_usd)?, parse(eur_usd)?, timestamp as u64)
            .map(|inner| Rate { inner })
            .map_err(input)
    }

    /// From Kraken's XLMEUR trade price, such as `0.32237600`.
    pub fn kraken(price: &str, timestamp: f64) -> Result<Rate, JsValue> {
        rate::Rate::from_kraken(price, timestamp as u64)
            .map(|inner| Rate { inner })
            .map_err(input)
    }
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
            ("rate", e.rate.text().into()),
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
    pub fn new(kernel: &str, index: &str) -> Result<Bench, JsValue> {
        let kind = if kernel == "salt" {
            Kind::Contract
        } else {
            Kind::Account
        };
        let walker: Box<dyn Walker> = match kernel {
            "fast" => Box::new(FastWalker::new(vanity_fast::HALF_BATCH)),
            "ref" => Box::new(RefWalker::new(1024)),
            "salt" => {
                let deployer = Deployer::parse(BENCH_DEPLOYER).ok_or_else(|| input("bad deployer"))?;
                Box::new(SaltWalker::new(site::TESTNET.id, deployer, 1024))
            }
            other => return Err(input(format!("unknown kernel {other}"))),
        };
        let words = match index {
            "none" => None,
            "words" => {
                let listed = site::words().filter(|(_, grade)| *grade != Grade::Word(Tier::Plain));
                Some(WordIndex::new(
                    kind,
                    listed,
                    site::MIN_LEN,
                    kind == Kind::Contract,
                    site::FEED.bars,
                ))
            }
            "full" => Some(site::index(kind)),
            other => return Err(input(format!("unknown index {other}"))),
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

/// The kernels' arithmetic in this very build: `batches` batches of
/// `kernel` (`fast` or `salt`) hunting `pattern`, every hit re-derived the
/// slow way. Returns `[tried, hits, failed]`: a kernel that misses keys
/// shows in its hits, which the odds give.
#[cfg(feature = "bench")]
#[wasm_bindgen(js_name = checkKernel)]
pub fn check_kernel(kernel: &str, prefix: &str, suffix: &str, batches: u32) -> Result<Vec<f64>, JsValue> {
    let (kind, mut walker): (Kind, Box<dyn Walker>) = match kernel {
        "fast" => (Kind::Account, Box::new(FastWalker::new(vanity_fast::HALF_BATCH))),
        "salt" => {
            let deployer = Deployer::parse(BENCH_DEPLOYER).ok_or_else(|| input("bad deployer"))?;
            (
                Kind::Contract,
                Box::new(SaltWalker::new(site::TESTNET.id, deployer, 1024)),
            )
        }
        other => return Err(input(format!("unknown kernel {other}"))),
    };
    let pattern = vanity::layout::Pattern::new(kind, prefix, suffix).map_err(|e| input(e.to_string()))?;
    let target = Target {
        hunts: vec![(1, pattern)],
        ..Default::default()
    };
    let (mut hits, mut tried, mut total, mut failed) = (Vec::new(), 0, 0, 0);
    for _ in 0..batches {
        tried += walker.batch(&target, &mut hits);
        total += hits.len();
        failed += hits
            .drain(..)
            .filter(|hit| !vanity::grind::verify(hit, &target))
            .count();
    }
    Ok(vec![tried as f64, total as f64, failed as f64])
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

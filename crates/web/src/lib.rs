//! The browser module: thin wasm-bindgen wrappers over the `vanity` core.
//!
//! These exports are the module's whole surface, and none of them returns a
//! key or a salt, except [`release_contract`] once its payment succeeded:
//! - [`site()`], [`landing`], [`quote`], [`format_xlm`], [`funding`]: the
//!   compiled config and prices;
//! - [`Engine`]: one per Web Worker; finds sit behind handles, and sales are
//!   built from the engine's own data;
//! - [`finalize_account`], [`check_signed`], [`release_contract`]: the checks
//!   at the two ends of a sale;
//! - [`account_key`], [`contract_key`], [`account_seq`], [`account_spendable`], [`base_reserve`],
//!   [`oracle_call`], [`price_data`], [`outcome`]: the XDR the page sends to
//!   RPC and reads back;
//! - [`Rate`], [`receipt`]: the numbers of a receipt;
//! - [`campaign`], [`claim`], [`nonce`], [`token_seed`], [`draw_token`]: the
//!   running campaign, what an address's token records, and the traits a
//!   session's luck draws for it, for the card and for the campaign's server,
//!   which runs this same module;
//! - [`token_call`], [`registry_call`], [`consent_preimage`]: whether a word
//!   has its token, who holds its name, and what a wallet signs to give the
//!   address its own;
//! - [`token_key`], [`read_token`]: the campaign's tokens as the chain keeps
//!   them, for the gallery.
//!
//! The `render` feature, the server's build, adds the networks the campaign
//! runs on and a token's files. The `bench` feature adds the exports of `bench`, for the speed bench and
//! the checks of `make wasm-check`. The page ships without it.
//!
//! Bytes cross as `Uint8Array`, addresses as strkeys, amounts in stroops as
//! numbers (exact below 2^53, far above any price) and sequence numbers as
//! `BigInt`. A refusal is an `Error` whose `name` says which: `input`,
//! `pattern`, `denied`, `gone`, `mismatch`, `price`, `deal`, `badsig`,
//! `escrow`, `failed`, `xdr`, `gpu` or `config`.

#[cfg(feature = "bench")]
mod bench;

use std::cell::OnceCell;

use js_sys::{Array, Object, Reflect, Uint8Array, Uint32Array};
use vanity::amount;
use vanity::claim::{self as claiming, ClaimError, Hunt};
use vanity::contract::{Deployer, SaltWalker};
use vanity::engine::{self, Buyer, Engine as Core, EngineError, Find};
use vanity::gate::{self, GateError};
use vanity::grind::{Target, Walker};
use vanity::layout::{self, Kind};
use vanity::quote::{self as quoting, QuoteError};
use vanity::rate::{self, RateSource};
use vanity::receipt::Receipt;
use vanity::sale::{self, Built, SaleError};
use vanity::site;
use vanity::words::Tier;
use vanity::xdr::{self, Outcome, XdrError};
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
        EngineError::Key(_) => "config",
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
        ("payTo", g(&n.pay_to).into()),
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

/// Runs `act` on the pricing target of `kind`.
fn pricing<T>(kind: Kind, act: impl FnOnce(&Target) -> T) -> T {
    let slot = match kind {
        Kind::Account => 0,
        Kind::Contract => 1,
    };
    QUOTING.with(|targets| {
        act(targets[slot].get_or_init(|| Target {
            words: Some(site::index(kind)),
            ..Default::default()
        }))
    })
}

/// Every placement of `word`, priced as a find would be. With a campaign
/// running, each also says the `word` its token would carry and its `name`,
/// unless a wildcard inside leaves it open.
#[wasm_bindgen]
pub fn quote(kind_letter: &str, word: &str, second: &str) -> Result<Array, JsValue> {
    let kind = kind(kind_letter)?;
    let typed = word;
    let second = second
        .bytes()
        .next()
        .filter(|c| (b'A'..=b'D').contains(c))
        .unwrap_or(b'A');
    let placements = pricing(kind, |target| quoting::quote(target, kind, word, second)).map_err(|e| match e {
        QuoteError::Denied => fail("denied", e),
        QuoteError::Pattern(_) => fail("pattern", e),
    })?;
    Ok(placements
        .into_iter()
        .map(|p| {
            let hunt = Hunt {
                word: typed,
                prefix: &p.prefix,
                suffix: &p.suffix,
            };
            let claimed = pricing(kind, |target| claiming::hunted(target, kind, hunt)).ok();
            let out = object(&[
                ("prefix", p.prefix.as_str().into()),
                ("suffix", p.suffix.as_str().into()),
                ("from", (p.from as u32).into()),
                ("picked", p.picked.into()),
                ("bits", p.bits.into()),
                ("price", (p.price as f64).into()),
            ]);
            if let (Some(campaign), Some(claimed)) = (nft::CAMPAIGN, claimed)
                && !claimed.word.contains('0')
            {
                carries(&out, campaign, &claimed.word);
            }
            JsValue::from(out)
        })
        .collect())
}

/// On `out`, what a token of `campaign` carries: its `word`, and the registry
/// `name` the word would take, if it can be one (`nameable`).
fn carries(out: &Object, campaign: &nft::Campaign, word: &str) {
    let name = format!("{}{}", campaign.prefix, word.to_ascii_lowercase());
    for (key, value) in [
        ("word", word.into()),
        ("nameable", nft::nameable(&name).into()),
        ("name", name.as_str().into()),
    ] {
        Reflect::set(out, &JsValue::from_str(key), &value).expect("a plain object");
    }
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
            JsValue::from(object(&[
                ("start", (s.start as u32).into()),
                ("len", (s.len as u32).into()),
                ("word", s.word.as_str().into()),
                ("tier", tier(s.tier).into()),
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
#[derive(Default)]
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
    fail("gpu", "no GPU job on this engine")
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

    /// What the shader (`web/src/grind/shader.js`) is built and fed with:
    /// `{half, table, filters}`. All of it, as all the GPU is given after,
    /// is public: no scalar leaves.
    #[wasm_bindgen(js_name = gpuSetup)]
    pub fn gpu_setup(&self) -> Object {
        object(&[
            ("half", (gpu::HALF as u32).into()),
            ("table", words(&gpu::table_limbs())),
            ("filters", words(&gpu::filters(self.inner.target()))),
        ])
    }

    /// The state of this engine's GPU jobs, from its first one on.
    fn gpu(&mut self) -> Result<&mut Gpu, JsValue> {
        if self.inner.kind() != Kind::Account {
            return Err(no_gpu());
        }
        Ok(self.gpu.get_or_insert_default())
    }

    /// Ends this engine's GPU jobs: those not answered yet are wiped. The
    /// finds already made stay.
    #[wasm_bindgen(js_name = gpuStop)]
    pub fn gpu_stop(&mut self) {
        self.gpu = None;
    }

    /// The hunts the GPU takes ([`Pattern::gpu`]), four words each: a mask and
    /// a value for a payload's first 32 bits, and for its last four characters.
    #[wasm_bindgen(js_name = gpuHunts)]
    pub fn gpu_hunts(&self) -> Uint32Array {
        let hunts = &self.inner.target().hunts;
        let hunts: Vec<u32> = hunts.iter().filter_map(|(_, p)| p.gpu()).flatten().collect();
        Uint32Array::from(hunts.as_slice())
    }

    /// The constants of a probe of `centers` centers, for [`Engine::gpu_probed`].
    #[wasm_bindgen(js_name = gpuProbe)]
    pub fn gpu_probe(&mut self, centers: u32) -> Result<Uint32Array, JsValue> {
        let gpu = self.gpu()?;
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
        let gpu = self.gpu()?;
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
            ("unsigned", bytes(&sale::envelope(&offer.built, &[]))),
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
            ("unsigned", bytes(&sale::envelope(&offer.built, &[]))),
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
    engine::finalize_account(tx, &account(wallet)?, signed, &account(vanity)?, &signature).map_err(engine_error)
}

/// Refuses a signed envelope unless it is exactly `tx` signed by `wallet`.
/// A `C` payment is submitted as the wallet signed it, so this runs first:
/// [`release_contract`] would refuse an altered one after it was paid.
#[wasm_bindgen(js_name = checkSigned)]
pub fn check_signed(tx: &[u8], wallet: &str, signed: &[u8]) -> Result<(), JsValue> {
    let built = Built::new(&site::NETWORK.id, tx.to_vec());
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
    xdr::account(entry).map(|a| a.seq).map_err(xdr_error)
}

/// The stroops the account in a ledger entry can pay out, past its reserve
/// and its open offers.
#[wasm_bindgen(js_name = accountSpendable)]
pub fn account_spendable(entry: &[u8], base_reserve: u32) -> Result<u64, JsValue> {
    xdr::account(entry)
        .map(|a| a.spendable(base_reserve))
        .map_err(xdr_error)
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
    let (oracle, symbol) = match which {
        "xlm" => (n.oracle_xlm, "XLM"),
        "fx" => (n.oracle_fx, "EUR"),
        other => return Err(input(format!("oracle is xlm or fx, not {other}"))),
    };
    Ok(xdr::oracle_call(&n.pay_to, &oracle, symbol, at.map(|t| t as u64)))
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

/// What a sale's result says: `success`, `taken` (the account exists
/// already, and nothing moved) or `failed`.
#[wasm_bindgen]
pub fn outcome(result: &[u8]) -> Result<String, JsValue> {
    let outcome = match xdr::outcome(result).map_err(xdr_error)? {
        Outcome::Success => "success",
        Outcome::Taken => "taken",
        Outcome::Failed => "failed",
    };
    Ok(outcome.into())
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

/// A tier's name as the number a token stores.
fn tier_number(name: &str) -> Result<u32, JsValue> {
    match name {
        "plain" => Ok(0),
        "cool" => Ok(1),
        "legendary" => Ok(2),
        other => Err(input(format!("no tier {other}"))),
    }
}

/// The campaign's landing, which every network's page opens on, or `null`.
#[wasm_bindgen]
pub fn landing() -> JsValue {
    let Some(l) = nft::LANDING else {
        return JsValue::NULL;
    };
    let list = |items: &[&str]| JsValue::from(items.iter().map(|&i| JsValue::from_str(i)).collect::<Array>());
    object(&[
        ("title", l.title.into()),
        ("pitch", l.pitch.into()),
        ("line", l.line.into()),
        ("levels", list(l.levels)),
    ])
    .into()
}

/// The running campaign, or `null` when none runs.
#[wasm_bindgen]
pub fn campaign() -> JsValue {
    let Some(c) = nft::CAMPAIGN else {
        return JsValue::NULL;
    };
    let crews: Array = c
        .crews
        .iter()
        .zip(["G", "C"])
        .map(|(crew, kind)| {
            let ([x, y, rotation], _) = crew.patch;
            JsValue::from(object(&[
                ("kind", kind.into()),
                ("id", crew.id.into()),
                ("name", crew.name.into()),
                ("lore", crew.lore.into()),
                (
                    "patch",
                    [x, y, rotation]
                        .iter()
                        .map(|&v| JsValue::from(v))
                        .collect::<Array>()
                        .into(),
                ),
            ]))
        })
        .collect();
    let descent: Array = c
        .descent
        .iter()
        .map(|s| {
            JsValue::from(object(&[
                ("at", s.at.into()),
                ("kind", s.kind.into()),
                ("name", s.name.into()),
                ("text", s.text.into()),
                ("slot", s.slot.into()),
                ("piece", s.piece.into()),
                ("level", s.level.into()),
                ("tier", s.tier.into()),
            ]))
        })
        .collect();
    object(&[
        ("name", c.name.into()),
        ("end", c.end.into()),
        ("story", c.story.into()),
        ("supply", c.supply.into()),
        ("descent", descent.into()),
        (
            "levels",
            c.levels
                .iter()
                .map(|(name, _)| JsValue::from_str(name))
                .collect::<Array>()
                .into(),
        ),
        (
            "levelsFrom",
            c.levels
                .iter()
                .map(|&(_, from)| JsValue::from(from))
                .collect::<Array>()
                .into(),
        ),
        ("nft", c.nft.into()),
        ("registry", c.registry.into()),
        ("server", c.server.into()),
        ("gateway", c.gateway.into()),
        ("registryName", c.registry_name.into()),
        ("prefix", c.prefix.into()),
        ("crews", crews.into()),
        ("manifestHash", hex(&c.manifest_hash).into()),
    ])
    .into()
}

/// A campaign session's nonce: 32 random bytes as hex, from the module's
/// one source of randomness.
#[wasm_bindgen]
pub fn nonce() -> Result<String, JsValue> {
    let mut bytes = [0u8; 32];
    vanity::random::fill(&mut bytes).map_err(|e| fail("config", e))?;
    Ok(hex(&bytes))
}

/// What the token of `address` records, as found by `hunt` (`{word, prefix,
/// suffix}`, as [`quote`] placed it) or by the feed (`undefined`): `{word,
/// letters, tier, price}`, and with a campaign running its `level` and the
/// registry `name` the word would take.
#[wasm_bindgen]
pub fn claim(address: &str, hunt: JsValue) -> Result<Object, JsValue> {
    let (kind, key) = layout::decode(address).ok_or_else(|| input(format!("{address} is not an address")))?;
    let text = |key: &str| {
        Reflect::get(&hunt, &JsValue::from_str(key))
            .ok()
            .and_then(|v| v.as_string())
            .unwrap_or_default()
    };
    let (word, prefix, suffix) = (text("word"), text("prefix"), text("suffix"));
    let hunt = (!hunt.is_undefined() && !hunt.is_null()).then_some(Hunt {
        word: &word,
        prefix: &prefix,
        suffix: &suffix,
    });
    let claimed = pricing(kind, |target| {
        claiming::claim(target, &layout::encode(kind, &key), hunt)
    });
    let c = claimed.map_err(|e| match e {
        ClaimError::Nothing => fail("denied", e),
        ClaimError::Pattern(_) => fail("pattern", e),
        _ => fail("mismatch", e),
    })?;
    let out = object(&[
        ("word", c.word.as_str().into()),
        ("letters", c.letters.into()),
        ("tier", tier(c.tier).into()),
        ("price", (c.price as f64).into()),
    ]);
    if let Some(campaign) = nft::CAMPAIGN {
        Reflect::set(&out, &"level".into(), &campaign.level(c.letters).into()).expect("a plain object");
        carries(&out, campaign, &c.word);
    }
    Ok(out)
}

/// The simulated call that asks the campaign's registry who holds `name`,
/// among its accounts for a `G` and its contracts for a `C`: an answer means
/// it is taken, a refusal that it is free.
#[wasm_bindgen(js_name = registryCall)]
pub fn registry_call(kind_letter: &str, name: &str) -> Result<Vec<u8>, JsValue> {
    let campaign = nft::CAMPAIGN.ok_or_else(|| fail("config", "no campaign runs"))?;
    let (_, registry) =
        layout::decode(campaign.registry).ok_or_else(|| fail("config", "the registry is not a contract id"))?;
    let holder = match kind(kind_letter)? {
        Kind::Account => "fetch_account_id",
        Kind::Contract => "fetch_contract_id",
    };
    Ok(xdr::text_call(&site::NETWORK.pay_to, &registry, holder, name))
}

/// The simulated call that asks the campaign's NFT contract which token
/// carries `word`: void, none does.
#[wasm_bindgen(js_name = tokenCall)]
pub fn token_call(word: &str) -> Result<Vec<u8>, JsValue> {
    Ok(xdr::text_call(
        &site::NETWORK.pay_to,
        &nft_contract()?,
        "token_of_word",
        word,
    ))
}

/// The campaign's NFT contract.
fn nft_contract() -> Result<[u8; 32], JsValue> {
    let campaign = nft::CAMPAIGN.ok_or_else(|| fail("config", "no campaign runs"))?;
    match layout::decode(campaign.nft) {
        Some((Kind::Contract, id)) => Ok(id),
        _ => Err(fail("config", "the NFT contract is not a contract id")),
    }
}

/// The ledger key of the campaign's token `id`, for `getLedgerEntries`:
/// present once it is minted. Ids run from 0 in the order of the sales.
#[wasm_bindgen(js_name = tokenKey)]
pub fn token_key(id: u32) -> Result<Vec<u8>, JsValue> {
    Ok(xdr::token_key(&nft_contract()?, id))
}

/// The token in the ledger entry of a [`token_key`]: `{id, address, word,
/// level, tier, seed, named}`, the seed as hex.
#[wasm_bindgen(js_name = readToken)]
pub fn read_token(entry: &[u8]) -> Result<Object, JsValue> {
    let t = xdr::token(entry).map_err(xdr_error)?;
    let tier_name = [Tier::Plain, Tier::Cool, Tier::Legendary]
        .get(t.tier as usize)
        .ok_or_else(|| input(format!("no tier {}", t.tier)))?;
    let (kind, key) = t.owner;
    Ok(object(&[
        ("id", t.id.into()),
        ("address", layout::encode_string(kind, &key).into()),
        ("word", t.word.as_str().into()),
        ("level", t.level.into()),
        ("tier", tier(*tier_name).into()),
        ("seed", hex(&t.seed).into()),
        ("named", t.named.into()),
    ]))
}

/// What the wallet signs to consent to the name `name` of the `G` address
/// `address`, for the campaign's registry and NFT contract on the build's
/// network, with the server's `nonce` (a 64-bit integer, as text) and last
/// ledger `until`: the preimage, which the page checks the server's against.
#[wasm_bindgen(js_name = consentPreimage)]
pub fn consent_preimage(address: &str, name: &str, nonce: &str, until: u32) -> Result<Vec<u8>, JsValue> {
    let campaign = nft::CAMPAIGN.ok_or_else(|| fail("config", "no campaign runs"))?;
    let (Kind::Account, account) =
        layout::decode(address).ok_or_else(|| input(format!("{address} is not an address")))?
    else {
        return Err(input("only a G account consents to its name"));
    };
    let contract = |id: &str| match layout::decode(id) {
        Some((Kind::Contract, key)) => Ok(key),
        _ => Err(fail("config", format!("{id} is not a contract id"))),
    };
    let nonce: i64 = nonce
        .parse()
        .map_err(|_| input("a consent's nonce is a 64-bit integer"))?;
    Ok(xdr::consent_preimage(
        &site::NETWORK.id,
        nonce,
        until,
        &contract(campaign.registry)?,
        name,
        &account,
        &contract(campaign.nft)?,
    ))
}

/// The seed of `address`'s token in the session whose 32-byte seed is
/// `session` (`nft::token_seed`): what `drawToken` draws from.
#[wasm_bindgen(js_name = tokenSeed)]
pub fn token_seed(session: &[u8], address: &str) -> Result<Vec<u8>, JsValue> {
    let session: &[u8; 32] = session.try_into().map_err(|_| input("a seed is 32 bytes"))?;
    layout::decode(address).ok_or_else(|| input(format!("{address} is not an address")))?;
    Ok(nft::token_seed(session, address).to_vec())
}

/// The token a 32-byte `seed` draws on the crew of `kind_letter`, at `level`,
/// for a word of `tier_name`: `{crew, level, background, traits, odds,
/// rare, layers}`. `traits` holds `[name, value]` pairs; `odds`, the draws
/// each piece luck drew takes on average, by trait or slot; `rare`, the slots
/// whose piece takes work or a word; `layers` holds file paths in the campaign folder, bottom first, with `null`
/// where the word's patch goes.
#[wasm_bindgen(js_name = drawToken)]
pub fn draw_token(seed: &[u8], kind_letter: &str, level: u32, tier_name: &str) -> Result<Object, JsValue> {
    let campaign = nft::CAMPAIGN.ok_or_else(|| fail("config", "no campaign runs"))?;
    let seed: &[u8; 32] = seed.try_into().map_err(|_| input("a seed is 32 bytes"))?;
    let tier = tier_number(tier_name)?;
    let crew = campaign
        .crew(kind(kind_letter)?.letter())
        .ok_or_else(|| input("no crew for that kind"))?;
    if level as usize >= campaign.levels.len() {
        return Err(input(format!("no level {level}")));
    }
    let drawn = crew.draw(seed, level, tier);
    let traits: Array = drawn
        .traits
        .iter()
        .map(|(name, value)| {
            JsValue::from(
                [JsValue::from_str(name), JsValue::from_str(value)]
                    .iter()
                    .collect::<Array>(),
            )
        })
        .collect();
    let odds = Object::new();
    for (name, draws) in &drawn.odds {
        Reflect::set(&odds, &(*name).into(), &(*draws).into()).expect("a plain object");
    }
    let rare: Array = drawn.rare.iter().map(|slot| JsValue::from_str(slot)).collect();
    // the slots shown through another trait, which add nothing to what luck drew
    let follows: Array = crew
        .slots
        .iter()
        .filter(|slot| slot.follows.is_some())
        .map(|slot| JsValue::from_str(slot.name))
        .collect();
    let layers: Array = drawn
        .layers
        .iter()
        .map(|layer| match layer {
            nft::Layer::File(path) => JsValue::from_str(path),
            nft::Layer::Patch => JsValue::NULL,
        })
        .collect();
    Ok(object(&[
        ("crew", crew.id.into()),
        ("level", level.into()),
        ("background", drawn.background.into()),
        ("traits", traits.into()),
        ("follows", follows.into()),
        ("odds", odds.into()),
        ("rare", rare.into()),
        ("layers", layers.into()),
    ]))
}

/// Every network the campaign runs on, for its server, which serves them all:
/// `[{network, passphrase, payTo, rpc, horizon, nft, registry, validSecs}]`,
/// `validSecs` being how long a sale's transaction can still land.
#[cfg(feature = "render")]
#[wasm_bindgen]
pub fn networks() -> Array {
    nft::NETWORKS
        .iter()
        .filter_map(|&(name, contract, registry)| {
            let n = [&site::TESTNET, &site::MAINNET].into_iter().find(|n| n.name == name)?;
            let rpc: Array = n.rpc.iter().map(|s| JsValue::from_str(s)).collect();
            Some(JsValue::from(object(&[
                ("network", n.name.into()),
                ("passphrase", n.passphrase.into()),
                ("payTo", g(&n.pay_to).into()),
                ("rpc", rpc.into()),
                ("horizon", n.horizon.into()),
                ("nft", contract.into()),
                ("registry", registry.into()),
                ("validSecs", (site::SALE.valid_secs as f64).into()),
            ])))
        })
        .collect()
}

/// The files a campaign token is pinned as, made from what it records: its
/// `seed`, the `kind` letter of its address, `level` and tier, the `word` on
/// its patch, and the `address` it is bound to. `{image, imageCid, imageCar,
/// metadata, metadataCid, metadataCar}`: the PNG and the metadata JSON, each
/// with its IPFS id and as a one-block CAR to import. The server's build only.
#[cfg(feature = "render")]
#[wasm_bindgen(js_name = tokenFiles)]
pub fn token_files(
    seed: &[u8],
    kind_letter: &str,
    level: u32,
    tier_name: &str,
    word: &str,
    address: &str,
) -> Result<Object, JsValue> {
    use nft::render;
    let campaign = nft::CAMPAIGN.ok_or_else(|| fail("config", "no campaign runs"))?;
    let seed: &[u8; 32] = seed.try_into().map_err(|_| input("a seed is 32 bytes"))?;
    let tier = tier_number(tier_name)?;
    let crew = campaign
        .crew(kind(kind_letter)?.letter())
        .ok_or_else(|| input("no crew for that kind"))?;
    let level_name = campaign
        .levels
        .get(level as usize)
        .ok_or_else(|| input(format!("no level {level}")))?
        .0;
    let drawn = crew.draw(seed, level, tier);
    let patch = render::Patch {
        word,
        at: crew.patch.0,
        tier,
    };
    let image = render::picture(&drawn, &patch, &|p| render::layer(p), nft::FONT_TTF).map_err(|e| fail("render", e))?;
    let image_cid = render::cid(&image);
    // what luck drew, as the card lists it: not the slots that only show a trait
    let shown: Vec<(&str, &str)> = drawn
        .traits
        .iter()
        .filter(|(name, value)| {
            *value != nft::NONE && !crew.slots.iter().any(|s| s.name == *name && s.follows.is_some())
        })
        .copied()
        .collect();
    let about = render::About {
        word,
        address,
        crew: crew.name,
        level: level_name,
        tier: tier_name,
        traits: &shown,
    };
    let metadata = render::metadata(&about, campaign.gateway, &image_cid);
    let bytes = |b: &[u8]| JsValue::from(Uint8Array::from(b));
    Ok(object(&[
        ("imageCar", bytes(&render::car(&image))),
        ("image", bytes(&image)),
        ("imageCid", image_cid.into()),
        ("metadataCar", bytes(&render::car(&metadata))),
        ("metadataCid", render::cid(&metadata).into()),
        ("metadata", bytes(&metadata)),
    ]))
}

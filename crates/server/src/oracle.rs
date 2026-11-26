//! The EUR value of XLM, from Reflector's on-chain oracles, read through the
//! server's own RPC client as simulated read-only contract calls. The
//! envelopes are unsigned and never submitted.
//!
//! Reflector has no cross price, so it takes two oracles, both quoted in USD:
//! XLM/EUR = (XLM in USD, the CEX & DEX feed) / (EUR in USD, the FX feed).
//!
//! The calls are lazy, cached, shared and rate-limited:
//! - nothing runs until a grab or a sale wants a rate;
//! - a rate read less than one oracle resolution ago (5 minutes) is reused;
//! - one fetch at a time, in its own task, so a caller that stops waiting does
//!   not cancel it, and the next sale finds its result;
//! - after a failure, no fetch for 60 s; meanwhile the last good rate is served
//!   while its oracle timestamp is less than 30 minutes old;
//! - `decimals()`, `base()` and `resolution()` are read once per contract.

use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use stellar_xdr::{
    ContractId, Hash, HostFunction, InvokeContractArgs, InvokeHostFunctionOp, Limits, Memo, MuxedAccount, Operation,
    OperationBody, Preconditions, ScAddress, ScMap, ScSymbol, ScVal, ScVec, SequenceNumber, Transaction,
    TransactionEnvelope, TransactionExt, TransactionV1Envelope, Uint256, VecM, WriteXdr,
};
use tokio::sync::watch;
use tokio::time::Instant;

use crate::config::{Config, Oracles};
use crate::core::now;
use crate::rpc::{Chain, Simulation};

/// After a failed fetch, the next one waits at least this long.
pub const BACKOFF: Duration = Duration::from_secs(60);
/// A rate whose oracle timestamp is this old or older is not used.
pub const MAX_AGE_SECS: u64 = 30 * 60;
/// Until `resolution()` is read, or when a contract has none: Reflector's 5 minutes.
const DEFAULT_RESOLUTION_SECS: u32 = 300;
/// One fetch, every call in it included, gives up after this.
const FETCH_TIMEOUT: Duration = Duration::from_secs(30);
/// `eur_per_xlm` has 7 decimals: units of 10^-7 EUR per XLM.
const RATE_SCALE: i128 = 10_000_000;
/// Stroops per XLM times rate units per EUR.
const STROOP_RATE_SCALE: i128 = 10_000_000 * RATE_SCALE;

/// EUR per XLM, as an oracle round gave it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Rate {
    /// Units of 10^-7 EUR per XLM.
    pub units: i128,
    /// Unix seconds: the older of the two oracle records.
    pub time: u64,
}

impl Rate {
    /// The exact rate with 7 decimals: `0.1162520`.
    pub fn eur_per_xlm(&self) -> String {
        format!("{}.{:07}", self.units / RATE_SCALE, self.units % RATE_SCALE)
    }

    /// `stroops` in EUR, rounded half up to the cent: `6.98`. Computed from
    /// the 7-decimal rate, so a recorded sale can be checked by hand.
    pub fn price_eur(&self, stroops: i64) -> Option<String> {
        let cents = div_round(
            i128::from(stroops).checked_mul(self.units)?.checked_mul(100)?,
            STROOP_RATE_SCALE,
        )?;
        Some(format_cents(i64::try_from(cents).ok()?))
    }
}

/// Cents as EUR with two decimals: `6.98`.
pub fn format_cents(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

/// EUR with two decimals, as `format_cents` writes it, in cents.
pub fn parse_cents(text: &str) -> Option<i64> {
    let (whole, frac) = text.split_once('.')?;
    if whole.is_empty() || frac.len() != 2 || !whole.bytes().chain(frac.bytes()).all(|b| b.is_ascii_digit()) {
        return None;
    }
    whole
        .parse::<i64>()
        .ok()?
        .checked_mul(100)?
        .checked_add(frac.parse().ok()?)
}

/// `n / d` rounded half up, for `n >= 0` and `d > 0`.
fn div_round(n: i128, d: i128) -> Option<i128> {
    if n < 0 || d <= 0 {
        return None;
    }
    n.checked_mul(2)?.checked_add(d)?.checked_div(d.checked_mul(2)?)
}

/// XLM/EUR in units of 10^-7, from two prices in the same base:
/// `xlm / 10^xlm_decimals` over `eur / 10^eur_decimals`. `None` for a price
/// that is not positive, a rate that rounds to zero, or an overflow.
pub fn eur_per_xlm(xlm: i128, xlm_decimals: u32, eur: i128, eur_decimals: u32) -> Option<i128> {
    if xlm <= 0 || eur <= 0 {
        return None;
    }
    // xlm · 10^(eur_decimals + 7) / (eur · 10^xlm_decimals), common powers of ten cancelled.
    let up = eur_decimals.checked_add(7)?;
    let common = up.min(xlm_decimals);
    let num = xlm.checked_mul(10i128.checked_pow(up - common)?)?;
    let den = eur.checked_mul(10i128.checked_pow(xlm_decimals - common)?)?;
    div_round(num, den).filter(|&units| units > 0)
}

/// Reflector's `PriceData`.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PriceData {
    pub price: i128,
    /// Unix seconds.
    pub timestamp: u64,
}

fn symbol(text: &str) -> Result<ScVal, String> {
    Ok(ScVal::Symbol(ScSymbol(
        text.try_into().map_err(|_| format!("bad symbol '{text}'"))?,
    )))
}

/// `Asset::Other(code)`: a contract enum is a vec of the variant's name and fields.
pub fn other_asset(code: &str) -> Result<ScVal, String> {
    let parts = vec![symbol("Other")?, symbol(code)?];
    Ok(ScVal::Vec(Some(ScVec(parts.try_into().map_err(|_| "asset")?))))
}

/// `Option<PriceData>`: a map of `price` and `timestamp`, or `Void`.
pub fn decode_price(value: &ScVal) -> Result<Option<PriceData>, String> {
    let entries = match value {
        ScVal::Void => return Ok(None),
        ScVal::Map(Some(ScMap(entries))) => entries,
        other => return Err(format!("lastprice returned {other:?}")),
    };
    let (mut price, mut timestamp) = (None, None);
    for entry in entries.iter() {
        let ScVal::Symbol(key) = &entry.key else { continue };
        match (key.0.as_vec().as_slice(), &entry.val) {
            (b"price", ScVal::I128(p)) => price = Some((i128::from(p.hi) << 64) | i128::from(p.lo)),
            (b"timestamp", ScVal::U64(t)) => timestamp = Some(*t),
            _ => {}
        }
    }
    match (price, timestamp) {
        (Some(price), Some(timestamp)) => Ok(Some(PriceData { price, timestamp })),
        _ => Err("PriceData without a price or a timestamp".into()),
    }
}

/// An unsigned envelope from `source` calling `function(args)` on `contract`,
/// for simulation only. RPC needs no sequence number or fee to simulate it.
pub fn call_envelope(
    source: &[u8; 32],
    contract: &[u8; 32],
    function: &str,
    args: Vec<ScVal>,
) -> Result<String, String> {
    let call = InvokeContractArgs {
        contract_address: ScAddress::Contract(ContractId(Hash(*contract))),
        function_name: ScSymbol(function.try_into().map_err(|_| format!("bad function '{function}'"))?),
        args: args.try_into().map_err(|_| "too many arguments")?,
    };
    let op = Operation {
        source_account: None,
        body: OperationBody::InvokeHostFunction(InvokeHostFunctionOp {
            host_function: HostFunction::InvokeContract(call),
            auth: VecM::default(),
        }),
    };
    let tx = Transaction {
        source_account: MuxedAccount::Ed25519(Uint256(*source)),
        fee: 100,
        seq_num: SequenceNumber(0),
        cond: Preconditions::None,
        memo: Memo::None,
        operations: vec![op].try_into().map_err(|_| "operations")?,
        ext: TransactionExt::V0,
    };
    TransactionEnvelope::Tx(TransactionV1Envelope {
        tx,
        signatures: VecM::default(),
    })
    .to_xdr_base64(Limits::none())
    .map_err(|e| e.to_string())
}

/// Why a fetch gave nothing.
#[derive(Debug)]
enum Fault {
    /// Try again after the backoff.
    Retry(String),
    /// The two oracles cannot be combined: EUR stays off until a restart.
    Fatal(String),
}

/// What is read once per process.
#[derive(Clone, Copy, Debug)]
struct Meta {
    xlm_decimals: u32,
    fx_decimals: u32,
    resolution: Duration,
}

struct ContractMeta {
    decimals: u32,
    base: ScVal,
    resolution: u32,
}

struct Good {
    rate: Rate,
    fetched_at: Instant,
    /// The oracle timestamp's age when fetched, in seconds.
    age_at_fetch: u64,
}

#[derive(Default)]
struct State {
    meta: Option<Meta>,
    good: Option<Good>,
    /// No fetch starts before this.
    retry_at: Option<Instant>,
    in_flight: bool,
    /// Set for good when the oracles cannot be combined.
    off: bool,
}

impl State {
    fn resolution(&self) -> Duration {
        self.meta
            .map_or(Duration::from_secs(DEFAULT_RESOLUTION_SECS.into()), |m| m.resolution)
    }

    /// The last good rate, while its oracle timestamp is under 30 minutes old.
    fn usable(&self) -> Option<Rate> {
        let good = self.good.as_ref()?;
        let age = good.age_at_fetch.saturating_add(good.fetched_at.elapsed().as_secs());
        (age < MAX_AGE_SECS).then_some(good.rate)
    }

    /// The last good rate, if read less than one resolution ago.
    fn fresh(&self) -> Option<Rate> {
        let good = self.good.as_ref()?;
        (good.fetched_at.elapsed() < self.resolution())
            .then(|| self.usable())
            .flatten()
    }
}

enum Kick {
    Fresh(Rate),
    /// A fetch is running.
    Wait,
    /// Backing off, or off.
    Hold,
}

/// The XLM/EUR rate provider.
pub struct EurRate {
    chain: Arc<dyn Chain>,
    /// The simulated envelopes' source: `PAY_TO`, which exists.
    source: [u8; 32],
    oracles: Oracles,
    state: Mutex<State>,
    /// Bumped when a fetch ends, for whoever waits on it.
    done: watch::Sender<u64>,
}

/// Ends a fetch, even one that panicked or was dropped: clears the in-flight
/// flag, stores the outcome, and wakes the waiters.
struct Flight {
    rate: Arc<EurRate>,
    outcome: Option<Result<Rate, Fault>>,
}

impl Flight {
    /// The fetch's outcome, which the drop stores.
    fn land(&mut self, outcome: Result<Rate, Fault>) {
        self.outcome = Some(outcome);
    }
}

impl Drop for Flight {
    fn drop(&mut self) {
        {
            let mut s = self.rate.state();
            s.in_flight = false;
            match self.outcome.take() {
                Some(Ok(rate)) => {
                    s.good = Some(Good {
                        rate,
                        fetched_at: Instant::now(),
                        age_at_fetch: now().saturating_sub(rate.time),
                    });
                    s.retry_at = None;
                }
                Some(Err(Fault::Fatal(e))) => {
                    s.off = true;
                    eprintln!("vanity: EUR amounts are off until a restart: {e}");
                }
                Some(Err(Fault::Retry(e))) => {
                    s.retry_at = Some(Instant::now() + BACKOFF);
                    eprintln!(
                        "vanity: no EUR rate from Reflector ({e}); next try in {} s",
                        BACKOFF.as_secs()
                    );
                }
                None => s.retry_at = Some(Instant::now() + BACKOFF),
            }
        }
        self.rate.done.send_modify(|n| *n = n.wrapping_add(1));
    }
}

impl EurRate {
    pub fn new(chain: Arc<dyn Chain>, source: [u8; 32], oracles: Oracles) -> Arc<Self> {
        Arc::new(Self {
            chain,
            source,
            oracles,
            state: Mutex::default(),
            done: watch::channel(0).0,
        })
    }

    /// `None` with `ORACLE=off`.
    pub fn from_config(config: &Config, chain: Arc<dyn Chain>) -> Option<Arc<Self>> {
        config.oracle.map(|oracles| Self::new(chain, config.pay_to, oracles))
    }

    fn state(&self) -> MutexGuard<'_, State> {
        self.state.lock().expect("oracle lock")
    }

    /// For a grab: the cached rate, without waiting. A stale cache starts a
    /// fetch in the background, so the sale that follows finds it warm.
    pub fn cached(self: &Arc<Self>) -> Option<Rate> {
        if let Kick::Fresh(rate) = self.kick() {
            return Some(rate);
        }
        self.state().usable()
    }

    /// Starts a fetch if the cache is stale, without waiting: a submitted sale
    /// warms it while its transaction lands.
    pub fn warm(self: &Arc<Self>) {
        self.kick();
    }

    /// For a sale: the cached rate if fresh. Otherwise waits up to `wait` for
    /// a fetch, then gives the last good rate under 30 minutes old, if any.
    pub async fn for_sale(self: &Arc<Self>, wait: Duration) -> Option<Rate> {
        let mut done = self.done.subscribe();
        match self.kick() {
            Kick::Fresh(rate) => return Some(rate),
            Kick::Wait => {
                let _ = tokio::time::timeout(wait, done.changed()).await;
            }
            Kick::Hold => {}
        }
        self.state().usable()
    }

    /// Starts a fetch if the cache is stale and none is running or backing off.
    fn kick(self: &Arc<Self>) -> Kick {
        let mut s = self.state();
        if s.off {
            return Kick::Hold;
        }
        if let Some(rate) = s.fresh() {
            return Kick::Fresh(rate);
        }
        if s.in_flight {
            return Kick::Wait;
        }
        if s.retry_at.is_some_and(|t| Instant::now() < t) {
            return Kick::Hold;
        }
        s.in_flight = true;
        drop(s);
        let mut flight = Flight {
            rate: self.clone(),
            outcome: None,
        };
        tokio::spawn(async move {
            let outcome = tokio::time::timeout(FETCH_TIMEOUT, flight.rate.fetch()).await;
            flight.land(outcome.unwrap_or_else(|_| Err(Fault::Retry("timed out".into()))));
        });
        Kick::Wait
    }

    async fn fetch(&self) -> Result<Rate, Fault> {
        let known = self.state().meta;
        let meta = match known {
            Some(meta) => meta,
            None => {
                let meta = self.load_meta().await?;
                self.state().meta = Some(meta);
                meta
            }
        };
        let (xlm, eur) = tokio::join!(
            self.lastprice(&self.oracles.xlm, "XLM"),
            self.lastprice(&self.oracles.fx, "EUR")
        );
        let (xlm, eur) = (xlm?, eur?);
        let units = eur_per_xlm(xlm.price, meta.xlm_decimals, eur.price, meta.fx_decimals)
            .ok_or_else(|| Fault::Retry(format!("cannot divide XLM {} by EUR {}", xlm.price, eur.price)))?;
        let time = xlm.timestamp.min(eur.timestamp);
        let age = now().saturating_sub(time);
        if age >= MAX_AGE_SECS {
            return Err(Fault::Retry(format!("the oracle's last price is {age} s old")));
        }
        Ok(Rate { units, time })
    }

    async fn load_meta(&self) -> Result<Meta, Fault> {
        let (xlm, fx) = tokio::join!(
            self.contract_meta(&self.oracles.xlm),
            self.contract_meta(&self.oracles.fx)
        );
        let (xlm, fx) = (xlm?, fx?);
        if xlm.base != fx.base {
            return Err(Fault::Fatal(format!(
                "ORACLE_XLM quotes in {:?} but ORACLE_FX in {:?}",
                xlm.base, fx.base
            )));
        }
        Ok(Meta {
            xlm_decimals: xlm.decimals,
            fx_decimals: fx.decimals,
            resolution: Duration::from_secs(xlm.resolution.min(fx.resolution).max(1).into()),
        })
    }

    async fn contract_meta(&self, contract: &[u8; 32]) -> Result<ContractMeta, Fault> {
        let decimals = match self.call(contract, "decimals", vec![]).await? {
            Simulation::Value(ScVal::U32(d)) => d,
            other => return Err(Fault::Retry(format!("decimals() gave {other:?}"))),
        };
        let base = match self.call(contract, "base", vec![]).await? {
            Simulation::Value(base) => base,
            Simulation::Failed(e) => return Err(Fault::Retry(format!("base(): {e}"))),
        };
        let resolution = match self.call(contract, "resolution", vec![]).await? {
            Simulation::Value(ScVal::U32(r)) => r,
            // A contract without `resolution()`: Reflector's default.
            _ => DEFAULT_RESOLUTION_SECS,
        };
        Ok(ContractMeta {
            decimals,
            base,
            resolution,
        })
    }

    async fn lastprice(&self, contract: &[u8; 32], code: &str) -> Result<PriceData, Fault> {
        let asset = other_asset(code).map_err(Fault::Retry)?;
        match self.call(contract, "lastprice", vec![asset]).await? {
            Simulation::Value(value) => decode_price(&value)
                .map_err(Fault::Retry)?
                .ok_or_else(|| Fault::Retry(format!("the oracle has no price for {code}"))),
            Simulation::Failed(e) => Err(Fault::Retry(format!("lastprice({code}): {e}"))),
        }
    }

    async fn call(&self, contract: &[u8; 32], function: &str, args: Vec<ScVal>) -> Result<Simulation, Fault> {
        let envelope = call_envelope(&self.source, contract, function, args).map_err(Fault::Retry)?;
        self.chain.simulate(&envelope).await.map_err(Fault::Retry)
    }
}

#[cfg(test)]
mod tests {
    use std::collections::HashMap;

    use stellar_xdr::ReadXdr;

    use super::*;
    use crate::rpc::fake::{FakeChain, FakeOracle};

    const XLM: [u8; 32] = [1; 32];
    const FX: [u8; 32] = [2; 32];

    fn provider(chain: &Arc<FakeChain>) -> Arc<EurRate> {
        EurRate::new(chain.clone(), [9; 32], Oracles { xlm: XLM, fx: FX })
    }

    fn chain_with(oracle: Option<FakeOracle>) -> Arc<FakeChain> {
        let chain = Arc::new(FakeChain::new());
        *chain.oracle.lock().unwrap() = oracle;
        chain
    }

    fn calls(chain: &FakeChain, function: &str) -> usize {
        chain
            .simulated
            .lock()
            .unwrap()
            .iter()
            .filter(|f| *f == function)
            .count()
    }

    const WAIT: Duration = Duration::from_secs(2);
    /// The six one-time reads and the two prices.
    const COLD: usize = 8;

    #[test]
    fn encodes_the_asset_and_the_call_as_the_cli_does() {
        // `stellar xdr encode --type ScVal` of {"vec":[{"symbol":"Other"},{"symbol":"XLM"}]}.
        assert_eq!(
            other_asset("XLM").unwrap().to_xdr_base64(Limits::none()).unwrap(),
            "AAAAEAAAAAEAAAACAAAADwAAAAVPdGhlcgAAAAAAAA8AAAADWExNAA=="
        );
        // `stellar contract invoke --build-only -- lastprice --asset '{"Other":"XLM"}'`
        // on testnet, with the fee set to 100 and the sequence to 0.
        let source =
            stellar_strkey::ed25519::PublicKey::from_string("GBUVCM6XH3ZXP66L6YFF7OVIGXSQ5JB2SLNC45Q2GBFCGDIGVBMZ5HQI")
                .unwrap()
                .0;
        let contract = stellar_strkey::Contract::from_string(crate::config::ORACLE_XLM_TESTNET)
            .unwrap()
            .0;
        assert_eq!(
            call_envelope(&source, &contract, "lastprice", vec![other_asset("XLM").unwrap()]).unwrap(),
            "AAAAAgAAAABpUTPXPvN3+8v2Cl+6qDXlDqQ6ktoudhowSiMNBqhZngAAAGQAAAAAAAAAAAAAAAAAAAAAAAAAAQAAAAAAAAAYAAAAAAAAAAGw7KROebfFrhD7dcxcLPrX7UfuazOzetkAMPD12FOYmAAAAAlsYXN0cHJpY2UAAAAAAAABAAAAEAAAAAEAAAACAAAADwAAAAVPdGhlcgAAAAAAAA8AAAADWExNAAAAAAAAAAAAAAAAAA=="
        );
    }

    #[test]
    fn decodes_price_data_and_void() {
        // Testnet `lastprice(Other(XLM))`, simulated on 2026-11-26.
        let live = ScVal::from_xdr_base64(
            "AAAAEQAAAAEAAAACAAAADwAAAAVwcmljZQAAAAAAAAoAAAAAAAAAAAAAC5kC1MSAAAAADwAAAAl0aW1lc3RhbXAAAAAAAAAFAAAAAGsIKvg=",
            Limits::none(),
        )
        .unwrap();
        assert_eq!(
            decode_price(&live),
            Ok(Some(PriceData {
                price: 12_751_805_400_192,
                timestamp: 1_795_697_400
            }))
        );
        // `lastprice(Other(NOPE))`: an asset the oracle does not quote.
        let void = ScVal::from_xdr_base64("AAAAAQ==", Limits::none()).unwrap();
        assert_eq!(decode_price(&void), Ok(None));
        assert!(decode_price(&ScVal::U32(14)).is_err());
        assert!(decode_price(&ScVal::Map(Some(ScMap(VecM::default())))).is_err());
    }

    #[test]
    fn rate_maths_is_exact() {
        // Mainnet, 2026-11-26: XLM 0.1275318 USD, EUR 1.0970292 USD, both 14 decimals.
        let units = eur_per_xlm(12_753_180_432_320, 14, 109_702_920_873_119, 14).unwrap();
        assert_eq!(units, 1_162_520);
        let rate = Rate { units, time: 7 };
        assert_eq!(rate.eur_per_xlm(), "0.1162520");
        assert_eq!(rate.price_eur(60 * 10_000_000).as_deref(), Some("6.98"));
        assert_eq!(rate.price_eur(15 * 10_000_000).as_deref(), Some("1.74"));
        assert_eq!(rate.price_eur(10_000_000).as_deref(), Some("0.12"));
        // Decimals that differ between the oracles.
        assert_eq!(eur_per_xlm(1_275_318, 7, 109_702_920_873_119, 14), Some(1_162_520));
        assert_eq!(eur_per_xlm(12_753_180_432_320, 14, 1_097_029, 6), Some(1_162_520));
        // Half up: 0.5 EUR per XLM on 0.01 XLM is 0.005 EUR.
        let half = Rate {
            units: 5_000_000,
            time: 0,
        };
        assert_eq!(half.price_eur(100_000).as_deref(), Some("0.01"));
        assert_eq!(half.price_eur(99_999).as_deref(), Some("0.00"));
        assert_eq!(eur_per_xlm(1, 7, 2, 0), Some(1), "0.5 units rounds up");
        assert_eq!(
            Rate {
                units: 12_345_678_901,
                time: 0
            }
            .eur_per_xlm(),
            "1234.5678901"
        );
        // Nothing for a price that is not positive, a zero rate or an overflow.
        assert_eq!(eur_per_xlm(0, 14, 1, 14), None);
        assert_eq!(eur_per_xlm(1, 14, -1, 14), None);
        assert_eq!(eur_per_xlm(1, 7, 3, 0), None);
        assert_eq!(eur_per_xlm(i128::MAX, 0, 1, 14), None);
        assert_eq!(eur_per_xlm(1, 0, 1, 40), None);
        assert_eq!(half.price_eur(-1), None);
        // EUR text and cents, both ways.
        assert_eq!(format_cents(698), "6.98");
        assert_eq!(format_cents(5), "0.05");
        assert_eq!(parse_cents("6.98"), Some(698));
        assert_eq!(parse_cents("0.05"), Some(5));
        for bad in ["6", "6.9", ".98", "6.987", "-1.00", "a.bc"] {
            assert_eq!(parse_cents(bad), None, "{bad}");
        }
    }

    #[tokio::test(start_paused = true)]
    async fn reads_once_then_only_when_stale() {
        let chain = chain_with(Some(FakeOracle::live(now())));
        let rate = provider(&chain);
        let first = rate.for_sale(WAIT).await.unwrap();
        assert_eq!(first.eur_per_xlm(), "0.1162520");
        assert_eq!(chain.simulations(), COLD);
        for function in ["decimals", "base", "resolution", "lastprice"] {
            assert_eq!(calls(&chain, function), 2, "{function}");
        }
        // Warm: no call, from a sale or a grab.
        assert_eq!(rate.for_sale(WAIT).await, Some(first));
        assert_eq!(rate.cached(), Some(first));
        tokio::time::advance(Duration::from_secs(299)).await;
        assert_eq!(rate.for_sale(WAIT).await, Some(first));
        assert_eq!(chain.simulations(), COLD, "an unchanged record is not read again");
        // One resolution later: the two prices only.
        tokio::time::advance(Duration::from_secs(2)).await;
        assert!(rate.for_sale(WAIT).await.is_some());
        assert_eq!(chain.simulations(), COLD + 2);
        assert_eq!(calls(&chain, "decimals"), 2, "decimals are read once");
    }

    #[tokio::test(start_paused = true)]
    async fn concurrent_sales_share_one_fetch() {
        let mut oracle = FakeOracle::live(now());
        oracle.delay = Duration::from_millis(100);
        let chain = chain_with(Some(oracle));
        let rate = provider(&chain);
        let waiters: Vec<_> = (0..20)
            .map(|_| {
                let rate = rate.clone();
                tokio::spawn(async move { rate.for_sale(WAIT).await })
            })
            .collect();
        for waiter in waiters {
            assert!(waiter.await.unwrap().is_some());
        }
        assert_eq!(chain.simulations(), COLD);
    }

    #[tokio::test(start_paused = true)]
    async fn a_grab_never_waits_but_warms_the_cache() {
        let mut oracle = FakeOracle::live(now());
        oracle.delay = Duration::from_secs(1);
        let chain = chain_with(Some(oracle));
        let rate = provider(&chain);
        let before = Instant::now();
        assert_eq!(rate.cached(), None);
        assert_eq!(rate.cached(), None);
        assert_eq!(Instant::now(), before, "no time passes in a grab");
        // The background fetch: one, whatever the number of grabs.
        tokio::time::sleep(Duration::from_secs(10)).await;
        assert_eq!(chain.simulations(), COLD);
        assert!(rate.cached().is_some());
        assert_eq!(chain.simulations(), COLD);
    }

    #[tokio::test(start_paused = true)]
    async fn a_slow_fetch_is_not_waited_for_past_the_timeout() {
        let mut oracle = FakeOracle::live(now());
        oracle.delay = Duration::from_secs(5);
        let chain = chain_with(Some(oracle));
        let rate = provider(&chain);
        let before = Instant::now();
        assert_eq!(rate.for_sale(WAIT).await, None);
        assert!(Instant::now() - before <= WAIT + Duration::from_millis(1));
        // It goes on in the background and serves the next sale.
        tokio::time::sleep(Duration::from_secs(30)).await;
        assert!(rate.for_sale(WAIT).await.is_some());
        assert_eq!(chain.simulations(), COLD);
    }

    #[tokio::test(start_paused = true)]
    async fn failures_back_off_and_serve_the_last_good_rate() {
        let chain = chain_with(Some(FakeOracle::live(now())));
        let rate = provider(&chain);
        let good = rate.for_sale(WAIT).await.unwrap();
        chain.oracle.lock().unwrap().as_mut().unwrap().down = true;

        // Stale and the oracle is down: one try, then the last good rate.
        tokio::time::advance(Duration::from_secs(301)).await;
        assert_eq!(rate.for_sale(WAIT).await, Some(good));
        assert_eq!(chain.simulations(), COLD + 2);
        // Within the backoff: no call at all.
        tokio::time::advance(Duration::from_secs(59)).await;
        assert_eq!(rate.for_sale(WAIT).await, Some(good));
        assert_eq!(rate.cached(), Some(good));
        assert_eq!(chain.simulations(), COLD + 2);
        // After it: one more try.
        tokio::time::advance(Duration::from_secs(2)).await;
        assert_eq!(rate.for_sale(WAIT).await, Some(good));
        assert_eq!(chain.simulations(), COLD + 4);
        // 30 minutes after the oracle's record: nothing.
        tokio::time::advance(Duration::from_secs(MAX_AGE_SECS)).await;
        assert_eq!(rate.for_sale(WAIT).await, None);
        assert_eq!(chain.simulations(), COLD + 6);
        // Back up: a fresh rate again, after the backoff.
        chain.oracle.lock().unwrap().as_mut().unwrap().down = false;
        assert_eq!(rate.for_sale(WAIT).await, None);
        assert_eq!(chain.simulations(), COLD + 6);
        tokio::time::advance(BACKOFF).await;
        assert!(rate.for_sale(WAIT).await.is_some());
        assert_eq!(chain.simulations(), COLD + 8);
    }

    #[tokio::test(start_paused = true)]
    async fn no_rpc_means_no_eur_and_few_calls() {
        let chain = chain_with(None);
        let rate = provider(&chain);
        assert_eq!(rate.for_sale(WAIT).await, None);
        // The first one-time read failed: nothing more in that fetch.
        let tried = chain.simulations();
        assert!(tried <= 2, "{tried}");
        for _ in 0..10 {
            assert_eq!(rate.for_sale(WAIT).await, None);
            assert_eq!(rate.cached(), None);
        }
        assert_eq!(chain.simulations(), tried);
    }

    #[tokio::test(start_paused = true)]
    async fn a_stalled_oracle_gives_no_rate() {
        let chain = chain_with(Some(FakeOracle::live(now() - MAX_AGE_SECS)));
        let rate = provider(&chain);
        assert_eq!(rate.for_sale(WAIT).await, None);
        // The one-time reads are kept: the retry reads the prices only.
        tokio::time::advance(BACKOFF).await;
        let at = now() - 60;
        *chain.oracle.lock().unwrap() = Some(FakeOracle::live(at));
        assert_eq!(rate.for_sale(WAIT).await.unwrap().time, at);
        assert_eq!(chain.simulations(), COLD + 2);
    }

    #[tokio::test(start_paused = true)]
    async fn oracles_in_different_bases_turn_eur_off() {
        let mut oracle = FakeOracle::live(now());
        oracle.bases = HashMap::from([(FX, "EUR".to_string())]);
        let chain = chain_with(Some(oracle));
        let rate = provider(&chain);
        assert_eq!(rate.for_sale(WAIT).await, None);
        let tried = chain.simulations();
        assert_eq!(calls(&chain, "lastprice"), 0);
        tokio::time::advance(Duration::from_secs(3600)).await;
        assert_eq!(rate.for_sale(WAIT).await, None);
        assert_eq!(chain.simulations(), tried, "never asked again");
    }

    #[tokio::test(start_paused = true)]
    async fn a_contract_without_resolution_uses_five_minutes() {
        let mut oracle = FakeOracle::live(now());
        oracle.resolution = None;
        let chain = chain_with(Some(oracle));
        let rate = provider(&chain);
        assert!(rate.for_sale(WAIT).await.is_some());
        tokio::time::advance(Duration::from_secs(299)).await;
        assert!(rate.for_sale(WAIT).await.is_some());
        assert_eq!(chain.simulations(), COLD);
        tokio::time::advance(Duration::from_secs(2)).await;
        assert!(rate.for_sale(WAIT).await.is_some());
        assert_eq!(chain.simulations(), COLD + 2);
    }
}

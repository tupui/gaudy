//! The XLM/EUR rate of a sale, by the page's rule (`web/src/sale/receipt.js`):
//!
//! - a sale under 18 h old takes Reflector's `price(asset, t)` at its close
//!   time `t`, XLM in USD over EUR in USD, two simulations through RPC;
//! - an older sale, or one for which either answer is empty or RPC fails,
//!   takes Kraken's first XLMEUR trade at or after `t`.
//!
//! Reflector keeps about 18 h of records, hence the window. Each answer is
//! kept for the run, Reflector's per 5-minute oracle step and Kraken's per
//! `t`, and Kraken is called at most once a second.

use std::collections::HashMap;
use std::thread;
use std::time::{Duration, Instant};

use vanity::rate::Rate;
use vanity::site::Network;
use vanity::xdr::{self, OracleAsset};

use super::http::Http;
use super::rpc::Rpc;

const FRESH_SECS: u64 = 18 * 3600;
const STEP_SECS: u64 = 300;
const KRAKEN: &str = "https://api.kraken.com/0/public/Trades";
const KRAKEN_GAP: Duration = Duration::from_secs(1);

pub struct Oracle<'a> {
    network: &'static Network,
    http: &'a Http,
    rpc: Rpc<'a>,
    reflector: HashMap<u64, Rate>,
    kraken: HashMap<u64, Rate>,
    last_kraken: Option<Instant>,
}

impl<'a> Oracle<'a> {
    pub fn new(http: &'a Http, network: &'static Network) -> Self {
        Self {
            network,
            http,
            rpc: Rpc::new(http, network.rpc),
            reflector: HashMap::new(),
            kraken: HashMap::new(),
            last_kraken: None,
        }
    }

    /// The rate for a sale closed at `t`, both in Unix seconds.
    pub fn rate(&mut self, t: u64, now: u64) -> Result<Rate, String> {
        if now.saturating_sub(t) < FRESH_SECS {
            match self.reflector(t) {
                Ok(Some(rate)) => return Ok(rate),
                Ok(None) => {}
                Err(e) => eprintln!("Reflector at {t}: {e}; Kraken instead"),
            }
        }
        self.kraken(t)
    }

    /// Reflector's rate at `t`, or `None` when an oracle has no record there.
    fn reflector(&mut self, t: u64) -> Result<Option<Rate>, String> {
        let step = t / STEP_SECS;
        if let Some(rate) = self.reflector.get(&step) {
            return Ok(Some(*rate));
        }
        let Some((xlm, xlm_time)) = self.price(self.network.oracle_xlm, "XLM", t)? else {
            return Ok(None);
        };
        let Some((eur, eur_time)) = self.price(self.network.oracle_fx, "EUR", t)? else {
            return Ok(None);
        };
        let rate = Rate::from_reflector(xlm, eur, xlm_time.min(eur_time)).map_err(|e| e.to_string())?;
        self.reflector.insert(step, rate);
        Ok(Some(rate))
    }

    /// One oracle's `price(Other(symbol), t)`, simulated from `PAY_TO`.
    fn price(&mut self, oracle: [u8; 32], symbol: &str, t: u64) -> Result<Option<(i128, u64)>, String> {
        let source = self.network.pay_to.ok_or("this network has no PAY_TO")?;
        let envelope =
            xdr::oracle_call(&source, &oracle, OracleAsset::Other(symbol), Some(t)).map_err(|e| e.to_string())?;
        match self.rpc.simulate(&envelope)? {
            None => Ok(None),
            Some(retval) => xdr::price_data(&retval).map_err(|e| format!("{symbol} price: {e}")),
        }
    }

    /// Kraken's first XLMEUR trade at or after `t`.
    fn kraken(&mut self, t: u64) -> Result<Rate, String> {
        if let Some(rate) = self.kraken.get(&t) {
            return Ok(*rate);
        }
        if let Some(last) = self.last_kraken {
            thread::sleep(KRAKEN_GAP.saturating_sub(last.elapsed()));
        }
        let url = format!("{KRAKEN}?pair=XLMEUR&since={}&count=1", u128::from(t) * 1_000_000_000);
        let body = self.http.get(&url);
        self.last_kraken = Some(Instant::now());
        let body = body?;
        if let Some(errors) = body["error"].as_array().filter(|e| !e.is_empty()) {
            let errors: Vec<&str> = errors.iter().filter_map(|e| e.as_str()).collect();
            return Err(format!("Kraken: {}", errors.join(", ")));
        }
        let trade = body["result"]
            .as_object()
            .and_then(|result| result.iter().find(|(key, _)| *key != "last"))
            .and_then(|(_, trades)| trades.get(0))
            .ok_or_else(|| format!("Kraken has no XLMEUR trade at or after {t}"))?;
        let price = trade[0].as_str().ok_or("Kraken: a trade without a price")?;
        let time = trade[2].as_f64().ok_or("Kraken: a trade without a time")?;
        let rate = Rate::from_kraken(price, time.floor() as u64).map_err(|e| format!("Kraken: {e}"))?;
        self.kraken.insert(t, rate);
        Ok(rate)
    }
}

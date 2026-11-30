//! Simulations through Stellar RPC, with failover over the configured
//! endpoints as the page does it (`web/src/net/rpc.js`): a call starts at the
//! endpoint that last answered, and any failure moves on to the next. When
//! every endpoint failed, it waits and goes round again, three times in all.

use std::thread;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};

use super::http::Http;

/// Rounds over every endpoint before a call gives up.
const ROUNDS: u32 = 3;
/// The wait after a round where every endpoint failed; it doubles.
const ROUND_WAIT: Duration = Duration::from_secs(2);

pub struct Rpc<'a> {
    http: &'a Http,
    urls: &'static [&'static str],
    first: usize,
}

impl<'a> Rpc<'a> {
    pub fn new(http: &'a Http, urls: &'static [&'static str]) -> Self {
        Self { http, urls, first: 0 }
    }

    /// Simulates an unsigned envelope holding one contract call, which is
    /// never submitted: the call's return value as XDR, or `None` when the
    /// simulation has none.
    pub fn simulate(&mut self, envelope: &[u8]) -> Result<Option<Vec<u8>>, String> {
        let body = json!({
            "jsonrpc": "2.0",
            "id": 1,
            "method": "simulateTransaction",
            "params": {"transaction": BASE64.encode(envelope)},
        });
        let mut wait = ROUND_WAIT;
        let mut last = String::from("no RPC endpoint");
        for round in 0..ROUNDS {
            if round > 0 {
                eprintln!("every RPC endpoint failed ({last}), again in {} s", wait.as_secs());
                thread::sleep(wait);
                wait *= 2;
            }
            for n in 0..self.urls.len() {
                let i = (self.first + n) % self.urls.len();
                let url = self.urls[i];
                match self.http.post(url, &body).and_then(|reply| value(url, &reply)) {
                    Ok(value) => {
                        self.first = i;
                        return Ok(value);
                    }
                    Err(e) => last = e,
                }
            }
        }
        Err(format!("the simulation failed on every RPC endpoint: {last}"))
    }
}

/// The return value in a reply. An error of RPC's, or of the simulation
/// itself, is an error.
fn value(url: &str, reply: &Value) -> Result<Option<Vec<u8>>, String> {
    let result = &reply["result"];
    for error in [&reply["error"], &result["error"]] {
        if !error.is_null() {
            return Err(format!("{url}: {error}"));
        }
    }
    result["results"][0]["xdr"]
        .as_str()
        .map(|xdr| {
            BASE64
                .decode(xdr)
                .map_err(|e| format!("{url}: the value is not base64: {e}"))
        })
        .transpose()
}

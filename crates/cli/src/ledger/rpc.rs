//! Stellar RPC with failover over the configured endpoints, as the page's
//! `web/src/net/rpc.js` does it. A call starts at the endpoint that last
//! answered. Any failure moves on to the next one, except a malformed request
//! (-32600, -32602), which is our bug and fails at once. When every endpoint
//! failed, it waits and goes round once more.

use std::thread;
use std::time::Duration;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use serde_json::{Value, json};

use super::http::{Failure, Http};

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

    pub fn call(&mut self, method: &str, params: Value) -> Result<Value, String> {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let mut wait = ROUND_WAIT;
        let mut last = String::from("no RPC endpoint");
        for round in 0..ROUNDS {
            if round > 0 {
                eprintln!(
                    "{method}: every RPC endpoint failed ({last}), again in {} s",
                    wait.as_secs()
                );
                thread::sleep(wait);
                wait *= 2;
            }
            for n in 0..self.urls.len() {
                let i = (self.first + n) % self.urls.len();
                match self.once(self.urls[i], method, &body) {
                    Ok(result) => {
                        self.first = i;
                        return Ok(result);
                    }
                    Err(f) if f.retryable => last = f.message,
                    Err(f) => return Err(f.message),
                }
            }
        }
        Err(format!("{method} failed on every RPC endpoint: {last}"))
    }

    fn once(&self, url: &str, method: &str, body: &Value) -> Result<Value, Failure> {
        let mut reply = self.http.post(url, body)?;
        if let Some(error) = reply.get("error") {
            let code = error["code"].as_i64();
            return Err(Failure {
                message: format!("{url}: {method}: {}", error["message"].as_str().unwrap_or("error")),
                retryable: !matches!(code, Some(-32600 | -32602)),
                wait: None,
            });
        }
        Ok(reply["result"].take())
    }

    /// Simulates an unsigned envelope holding one contract call, which is
    /// never submitted: the call's return value as XDR, or `None` when the
    /// simulation has none.
    pub fn simulate(&mut self, envelope: &[u8]) -> Result<Option<Vec<u8>>, String> {
        let result = self.call("simulateTransaction", json!({"transaction": BASE64.encode(envelope)}))?;
        match result["results"][0]["xdr"].as_str() {
            None => Ok(None),
            Some(xdr) => BASE64
                .decode(xdr)
                .map(Some)
                .map_err(|e| format!("simulateTransaction: retval is not base64: {e}")),
        }
    }
}

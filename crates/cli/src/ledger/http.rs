//! HTTP for the ledger: blocking, a 10 s timeout per request, and backoff on
//! 429, 5xx and transport errors.

use std::thread;
use std::time::Duration;

use serde_json::Value;
use ureq::Agent;
use ureq::http::Response;

const TIMEOUT: Duration = Duration::from_secs(10);
/// Tries of a GET before it gives up.
const TRIES: u32 = 5;
/// The first wait after a failed GET; it doubles each time.
const FIRST_WAIT: Duration = Duration::from_secs(1);
/// No wait is longer, `Retry-After` included.
const MAX_WAIT: Duration = Duration::from_secs(60);
/// A Horizon page of 200 payments with their transactions is well below this.
const MAX_BODY: u64 = 32 * 1024 * 1024;

/// Why a request gave nothing.
pub struct Failure {
    pub message: String,
    /// Worth trying again, here or at another endpoint: 429, 5xx, a timeout,
    /// a dropped connection or a body that is not JSON.
    pub retryable: bool,
    /// What the server asked for in `Retry-After`.
    pub wait: Option<Duration>,
}

impl Failure {
    fn retry(message: String) -> Self {
        Self {
            message,
            retryable: true,
            wait: None,
        }
    }
}

pub struct Http {
    agent: Agent,
}

impl Http {
    pub fn new() -> Self {
        let agent = Agent::config_builder()
            .timeout_global(Some(TIMEOUT))
            .http_status_as_error(false)
            .user_agent("gaudy-ledger")
            .build()
            .into();
        Self { agent }
    }

    /// GETs `url` as JSON. A retryable failure is tried again after 1, 2, 4
    /// and 8 s, or after the server's `Retry-After`.
    pub fn get(&self, url: &str) -> Result<Value, String> {
        let mut wait = FIRST_WAIT;
        let mut tries = 1;
        loop {
            let reply = self
                .agent
                .get(url)
                .header("accept", "application/json")
                .call()
                .map_err(|e| Failure::retry(format!("{url}: {e}")))
                .and_then(|response| read(url, response));
            match reply {
                Ok(body) => return Ok(body),
                Err(f) if f.retryable && tries < TRIES => {
                    let pause = f.wait.unwrap_or(wait).min(MAX_WAIT);
                    eprintln!("{}, again in {} s", f.message, pause.as_secs());
                    thread::sleep(pause);
                    wait *= 2;
                    tries += 1;
                }
                Err(f) => return Err(f.message),
            }
        }
    }

    /// POSTs `body` as JSON once: RPC's failover moves on to the next
    /// endpoint instead of waiting on this one.
    pub fn post(&self, url: &str, body: &Value) -> Result<Value, Failure> {
        let response = self
            .agent
            .post(url)
            .send_json(body)
            .map_err(|e| Failure::retry(format!("{url}: {e}")))?;
        read(url, response)
    }
}

fn read(url: &str, mut response: Response<ureq::Body>) -> Result<Value, Failure> {
    let status = response.status().as_u16();
    if status == 429 || status >= 500 {
        let wait = response
            .headers()
            .get("retry-after")
            .and_then(|v| v.to_str().ok())
            .and_then(|v| v.trim().parse().ok())
            .map(Duration::from_secs);
        return Err(Failure {
            message: format!("{url}: HTTP {status}"),
            retryable: true,
            wait,
        });
    }
    if !(200..300).contains(&status) {
        return Err(Failure {
            message: format!("{url}: HTTP {status}"),
            retryable: false,
            wait: None,
        });
    }
    response
        .body_mut()
        .with_config()
        .limit(MAX_BODY)
        .read_json()
        .map_err(|e| Failure::retry(format!("{url}: {e}")))
}

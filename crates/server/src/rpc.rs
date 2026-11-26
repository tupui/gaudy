//! Stellar RPC behind a trait, so the order logic runs against a fake.

use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::Duration;

use async_trait::async_trait;
use serde_json::{Value, json};
use stellar_xdr::{
    AccountId, ContractDataDurability, CreateAccountResult, LedgerEntryData, LedgerHeader, LedgerKey, LedgerKeyAccount,
    LedgerKeyContractData, Limits, OperationResult, OperationResultTr, PublicKey, ReadXdr, ScAddress, ScVal, SignerKey,
    TransactionResult, TransactionResultResult, Uint256, WriteXdr,
};

pub type RpcResult<T> = Result<T, String>;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct AccountInfo {
    pub seq: i64,
    pub balance: i64,
    pub thresholds: [u8; 4],
    pub signers: Vec<(String, u32)>,
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct LedgerInfo {
    pub sequence: u32,
    /// Close time of the latest ledger, unix seconds.
    pub close_time: u64,
    pub base_reserve: i64,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum SendOutcome {
    /// Accepted (`PENDING`) or already known (`DUPLICATE`): poll for it.
    Queued,
    /// `TRY_AGAIN_LATER`: not accepted, send again.
    TryAgain,
    /// `ERROR`: the network refused it, with the result XDR if given.
    Rejected { result_xdr: Option<String> },
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum TxOutcome {
    NotFound,
    Success,
    Failed { result_xdr: Option<String> },
}

/// What `simulateTransaction` says about a read-only contract call.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Simulation {
    /// The call's return value.
    Value(ScVal),
    /// The host refused the call (a missing function, a panic): the
    /// simulation's own `error`, not a transport failure.
    Failed(String),
}

#[async_trait]
pub trait Chain: Send + Sync {
    async fn network_passphrase(&self) -> RpcResult<String>;
    async fn latest_ledger(&self) -> RpcResult<LedgerInfo>;
    /// `None` when the account does not exist.
    async fn account(&self, key: &[u8; 32]) -> RpcResult<Option<AccountInfo>>;
    /// Whether the contract instance entry is in the ledger, live or archived.
    async fn contract_exists(&self, id: &[u8; 32]) -> RpcResult<bool>;
    async fn send(&self, envelope_xdr: &str) -> RpcResult<SendOutcome>;
    async fn transaction(&self, hash_hex: &str) -> RpcResult<TxOutcome>;
    /// Simulates an unsigned envelope holding one contract call; nothing is
    /// submitted.
    async fn simulate(&self, envelope_xdr: &str) -> RpcResult<Simulation>;
}

pub fn account_key(key: &[u8; 32]) -> LedgerKey {
    LedgerKey::Account(LedgerKeyAccount {
        account_id: AccountId(PublicKey::PublicKeyTypeEd25519(Uint256(*key))),
    })
}

pub fn instance_key(id: &[u8; 32]) -> LedgerKey {
    LedgerKey::ContractData(LedgerKeyContractData {
        contract: ScAddress::Contract(stellar_xdr::ContractId(stellar_xdr::Hash(*id))),
        key: ScVal::LedgerKeyContractInstance,
        durability: ContractDataDurability::Persistent,
    })
}

fn signer_name(key: &SignerKey) -> String {
    match key {
        SignerKey::Ed25519(k) => stellar_strkey::ed25519::PublicKey(k.0).to_string().as_str().to_owned(),
        other => format!("{other:?}"),
    }
}

/// An account from the `xdr` of a `getLedgerEntries` entry.
pub fn decode_account(xdr: &str) -> RpcResult<AccountInfo> {
    match LedgerEntryData::from_xdr_base64(xdr, Limits::none()).map_err(|e| format!("bad ledger entry: {e}"))? {
        LedgerEntryData::Account(a) => Ok(AccountInfo {
            seq: a.seq_num.0,
            balance: a.balance,
            thresholds: a.thresholds.0,
            signers: a.signers.iter().map(|s| (signer_name(&s.key), s.weight)).collect(),
        }),
        _ => Err("ledger entry is not an account".into()),
    }
}

pub fn decode_base_reserve(header_xdr: &str) -> RpcResult<i64> {
    let header = LedgerHeader::from_xdr_base64(header_xdr, Limits::none()).map_err(|e| format!("bad header: {e}"))?;
    Ok(header.base_reserve as i64)
}

/// Why a transaction failed, as far as the order logic cares.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Failure {
    /// `CreateAccount` found the account already there.
    AccountExists,
    Other(String),
}

pub fn classify_failure(result_xdr: Option<&str>) -> Failure {
    let Some(xdr) = result_xdr else {
        return Failure::Other("no result".into());
    };
    let Ok(result) = TransactionResult::from_xdr_base64(xdr, Limits::none()) else {
        return Failure::Other("unreadable result".into());
    };
    match &result.result {
        TransactionResultResult::TxFailed(ops) | TransactionResultResult::TxSuccess(ops) => {
            if ops.iter().any(|op| {
                matches!(
                    op,
                    OperationResult::OpInner(OperationResultTr::CreateAccount(CreateAccountResult::AlreadyExist))
                )
            }) {
                return Failure::AccountExists;
            }
            let failed: Vec<String> = ops
                .iter()
                .map(|op| match op {
                    OperationResult::OpInner(inner) => format!("{inner:?}"),
                    other => format!("{other:?}"),
                })
                .filter(|s| !s.contains("Success"))
                .take(2)
                .collect();
            Failure::Other(format!("tx_failed: {}", failed.join("; ")))
        }
        other => Failure::Other(format!("{other:?}")),
    }
}

/// JSON-RPC over HTTP with failover across several endpoints.
pub struct HttpChain {
    client: reqwest::Client,
    urls: Vec<String>,
    preferred: AtomicUsize,
}

impl HttpChain {
    pub fn new(urls: Vec<String>) -> Self {
        let client = reqwest::Client::builder()
            .timeout(Duration::from_secs(15))
            .build()
            .expect("http client");
        Self {
            client,
            urls,
            preferred: AtomicUsize::new(0),
        }
    }

    async fn call(&self, method: &str, params: Value) -> RpcResult<Value> {
        let body = json!({"jsonrpc": "2.0", "id": 1, "method": method, "params": params});
        let start = self.preferred.load(Ordering::Relaxed);
        let mut last = String::new();
        for n in 0..self.urls.len() {
            let i = (start + n) % self.urls.len();
            let reply = async {
                let response = self
                    .client
                    .post(&self.urls[i])
                    .json(&body)
                    .send()
                    .await
                    .map_err(|e| e.to_string())?;
                if !response.status().is_success() {
                    return Err(format!("HTTP {}", response.status()));
                }
                response.json::<Value>().await.map_err(|e| e.to_string())
            }
            .await;
            match reply {
                Ok(mut v) => {
                    if let Some(error) = v.get("error") {
                        last = format!("{}: {error}", self.urls[i]);
                        continue;
                    }
                    self.preferred.store(i, Ordering::Relaxed);
                    return Ok(v["result"].take());
                }
                Err(e) => last = format!("{}: {e}", self.urls[i]),
            }
        }
        Err(format!("{method} failed on every RPC endpoint: {last}"))
    }

    async fn entry(&self, key: &LedgerKey) -> RpcResult<Option<Value>> {
        let key_xdr = key.to_xdr_base64(Limits::none()).map_err(|e| e.to_string())?;
        let result = self.call("getLedgerEntries", json!({"keys": [key_xdr]})).await?;
        Ok(result["entries"].as_array().and_then(|e| e.first()).cloned())
    }
}

#[async_trait]
impl Chain for HttpChain {
    async fn network_passphrase(&self) -> RpcResult<String> {
        let result = self.call("getNetwork", json!({})).await?;
        result["passphrase"]
            .as_str()
            .map(str::to_string)
            .ok_or_else(|| "getNetwork has no passphrase".into())
    }

    async fn latest_ledger(&self) -> RpcResult<LedgerInfo> {
        let result = self.call("getLatestLedger", json!({})).await?;
        let sequence = result["sequence"].as_u64().ok_or("getLatestLedger has no sequence")? as u32;
        let close_time = result["closeTime"]
            .as_str()
            .and_then(|t| t.parse().ok())
            .or_else(|| result["closeTime"].as_u64())
            .ok_or("getLatestLedger has no closeTime")?;
        let base_reserve =
            decode_base_reserve(result["headerXdr"].as_str().ok_or("getLatestLedger has no headerXdr")?)?;
        Ok(LedgerInfo {
            sequence,
            close_time,
            base_reserve,
        })
    }

    async fn account(&self, key: &[u8; 32]) -> RpcResult<Option<AccountInfo>> {
        match self.entry(&account_key(key)).await? {
            None => Ok(None),
            Some(entry) => decode_account(entry["xdr"].as_str().ok_or("entry has no xdr")?).map(Some),
        }
    }

    /// RPC may return an archived entry with a `liveUntilLedgerSeq` in the
    /// past; either way the contract id is taken, so any returned entry counts.
    async fn contract_exists(&self, id: &[u8; 32]) -> RpcResult<bool> {
        Ok(self.entry(&instance_key(id)).await?.is_some())
    }

    async fn send(&self, envelope_xdr: &str) -> RpcResult<SendOutcome> {
        let result = self
            .call("sendTransaction", json!({"transaction": envelope_xdr}))
            .await?;
        match result["status"].as_str() {
            Some("PENDING") | Some("DUPLICATE") => Ok(SendOutcome::Queued),
            Some("TRY_AGAIN_LATER") => Ok(SendOutcome::TryAgain),
            Some("ERROR") => Ok(SendOutcome::Rejected {
                result_xdr: result["errorResultXdr"].as_str().map(str::to_string),
            }),
            other => Err(format!("sendTransaction status {other:?}")),
        }
    }

    async fn transaction(&self, hash_hex: &str) -> RpcResult<TxOutcome> {
        let result = self.call("getTransaction", json!({"hash": hash_hex})).await?;
        let result_xdr = result["resultXdr"].as_str().map(str::to_string);
        match result["status"].as_str() {
            Some("NOT_FOUND") => Ok(TxOutcome::NotFound),
            Some("SUCCESS") => Ok(TxOutcome::Success),
            Some("FAILED") => Ok(TxOutcome::Failed { result_xdr }),
            other => Err(format!("getTransaction status {other:?}")),
        }
    }

    async fn simulate(&self, envelope_xdr: &str) -> RpcResult<Simulation> {
        let result = self
            .call("simulateTransaction", json!({"transaction": envelope_xdr}))
            .await?;
        decode_simulation(&result)
    }
}

/// The `result` of `simulateTransaction`: a host error comes back in
/// `error`, the return value in `results[0].xdr`.
pub fn decode_simulation(result: &Value) -> RpcResult<Simulation> {
    if let Some(error) = result["error"].as_str() {
        return Ok(Simulation::Failed(error.to_string()));
    }
    let xdr = result["results"][0]["xdr"]
        .as_str()
        .ok_or("simulateTransaction has no result")?;
    ScVal::from_xdr_base64(xdr, Limits::none())
        .map(Simulation::Value)
        .map_err(|e| format!("bad simulation result: {e}"))
}

#[cfg(test)]
pub mod fake {
    use std::collections::{HashMap, VecDeque};
    use std::sync::Mutex;

    use stellar_xdr::{HostFunction, Int128Parts, OperationBody, ScMap, ScMapEntry, ScVec, TransactionEnvelope};

    use super::*;

    /// What a fake Reflector oracle answers, whatever the contract id.
    #[derive(Clone, Debug)]
    pub struct FakeOracle {
        /// `lastprice` by asset symbol: `(price, timestamp)`. Others are `Void`.
        pub prices: HashMap<String, (i128, u64)>,
        pub decimals: u32,
        /// `None`: the contract has no `resolution()`.
        pub resolution: Option<u32>,
        /// `base()` per contract; `USD` when not listed.
        pub bases: HashMap<[u8; 32], String>,
        /// Every call takes this long.
        pub delay: Duration,
        /// Every call fails, after the delay, as an unreachable RPC would.
        pub down: bool,
    }

    impl FakeOracle {
        /// XLM at 0.1275318 USD and EUR at 1.0970292 USD, quoted `at`.
        pub fn live(at: u64) -> Self {
            Self {
                prices: HashMap::from([
                    ("XLM".to_string(), (12_753_180_432_320, at)),
                    ("EUR".to_string(), (109_702_920_873_119, at)),
                ]),
                decimals: 14,
                resolution: Some(300),
                bases: HashMap::new(),
                delay: Duration::ZERO,
                down: false,
            }
        }
    }

    fn symbol(s: &str) -> ScVal {
        ScVal::Symbol(s.try_into().expect("symbol"))
    }

    /// The contract, function and `Other` asset symbol of a simulated call.
    fn invoked(envelope_xdr: &str) -> RpcResult<([u8; 32], String, Option<String>)> {
        let TransactionEnvelope::Tx(env) =
            TransactionEnvelope::from_xdr_base64(envelope_xdr, Limits::none()).map_err(|e| e.to_string())?
        else {
            return Err("not a v1 envelope".into());
        };
        let Some(OperationBody::InvokeHostFunction(op)) = env.tx.operations.first().map(|o| &o.body) else {
            return Err("not a contract call".into());
        };
        let HostFunction::InvokeContract(call) = &op.host_function else {
            return Err("not a contract call".into());
        };
        let ScAddress::Contract(stellar_xdr::ContractId(stellar_xdr::Hash(id))) = call.contract_address else {
            return Err("not a contract address".into());
        };
        let asset = match call.args.first() {
            Some(ScVal::Vec(Some(ScVec(parts)))) => match parts.get(1) {
                Some(ScVal::Symbol(s)) => Some(s.0.to_utf8_string_lossy()),
                _ => None,
            },
            _ => None,
        };
        Ok((id, call.function_name.0.to_utf8_string_lossy(), asset))
    }

    /// A scripted chain for tests.
    pub struct FakeChain {
        pub accounts: Mutex<HashMap<[u8; 32], AccountInfo>>,
        pub contracts: Mutex<Vec<[u8; 32]>>,
        pub ledger: Mutex<LedgerInfo>,
        pub send_script: Mutex<VecDeque<RpcResult<SendOutcome>>>,
        pub tx_script: Mutex<VecDeque<RpcResult<TxOutcome>>>,
        pub sent: Mutex<Vec<String>>,
        /// `None`: every simulation fails, as with no oracle reachable.
        pub oracle: Mutex<Option<FakeOracle>>,
        /// The functions simulated, in order.
        pub simulated: Mutex<Vec<String>>,
    }

    impl FakeChain {
        pub fn new() -> Self {
            Self {
                accounts: Default::default(),
                contracts: Default::default(),
                ledger: Mutex::new(LedgerInfo {
                    sequence: 100,
                    close_time: 1_000,
                    base_reserve: 5_000_000,
                }),
                send_script: Default::default(),
                tx_script: Default::default(),
                sent: Default::default(),
                oracle: Default::default(),
                simulated: Default::default(),
            }
        }

        pub fn simulations(&self) -> usize {
            self.simulated.lock().unwrap().len()
        }

        pub fn add_account(&self, key: [u8; 32], seq: i64) {
            self.accounts.lock().unwrap().insert(
                key,
                AccountInfo {
                    seq,
                    balance: 100 * 10_000_000,
                    thresholds: [1, 0, 0, 0],
                    signers: vec![],
                },
            );
        }
    }

    #[async_trait]
    impl Chain for FakeChain {
        async fn network_passphrase(&self) -> RpcResult<String> {
            Ok(crate::config::TESTNET_PASSPHRASE.into())
        }
        async fn latest_ledger(&self) -> RpcResult<LedgerInfo> {
            Ok(*self.ledger.lock().unwrap())
        }
        async fn account(&self, key: &[u8; 32]) -> RpcResult<Option<AccountInfo>> {
            Ok(self.accounts.lock().unwrap().get(key).cloned())
        }
        async fn contract_exists(&self, id: &[u8; 32]) -> RpcResult<bool> {
            Ok(self.contracts.lock().unwrap().contains(id))
        }
        async fn send(&self, envelope_xdr: &str) -> RpcResult<SendOutcome> {
            self.sent.lock().unwrap().push(envelope_xdr.to_string());
            self.send_script
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Ok(SendOutcome::Queued))
        }
        async fn transaction(&self, _hash_hex: &str) -> RpcResult<TxOutcome> {
            self.tx_script
                .lock()
                .unwrap()
                .pop_front()
                .unwrap_or(Ok(TxOutcome::NotFound))
        }
        async fn simulate(&self, envelope_xdr: &str) -> RpcResult<Simulation> {
            let (contract, function, asset) = invoked(envelope_xdr)?;
            self.simulated.lock().unwrap().push(function.clone());
            let Some(oracle) = self.oracle.lock().unwrap().clone() else {
                return Err("simulateTransaction failed on every RPC endpoint".into());
            };
            if !oracle.delay.is_zero() {
                tokio::time::sleep(oracle.delay).await;
            }
            if oracle.down {
                return Err("simulateTransaction failed on every RPC endpoint".into());
            }
            Ok(match function.as_str() {
                "decimals" => Simulation::Value(ScVal::U32(oracle.decimals)),
                "resolution" => match oracle.resolution {
                    Some(r) => Simulation::Value(ScVal::U32(r)),
                    None => Simulation::Failed("HostError: Error(WasmVm, MissingValue)".into()),
                },
                "base" => {
                    let base = oracle.bases.get(&contract).map_or("USD", String::as_str);
                    Simulation::Value(ScVal::Vec(Some(ScVec(
                        vec![symbol("Other"), symbol(base)].try_into().unwrap(),
                    ))))
                }
                "lastprice" => match asset.and_then(|a| oracle.prices.get(&a).copied()) {
                    Some((price, timestamp)) => Simulation::Value(ScVal::Map(Some(ScMap(
                        vec![
                            ScMapEntry {
                                key: symbol("price"),
                                val: ScVal::I128(Int128Parts {
                                    hi: (price >> 64) as i64,
                                    lo: price as u64,
                                }),
                            },
                            ScMapEntry {
                                key: symbol("timestamp"),
                                val: ScVal::U64(timestamp),
                            },
                        ]
                        .try_into()
                        .unwrap(),
                    )))),
                    None => Simulation::Value(ScVal::Void),
                },
                other => Simulation::Failed(format!("HostError: no function {other}")),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use stellar_xdr::{Limits, TransactionResultExt, WriteXdr};

    use super::*;

    fn result_xdr(result: TransactionResultResult) -> String {
        TransactionResult {
            fee_charged: 100,
            result,
            ext: TransactionResultExt::V0,
        }
        .to_xdr_base64(Limits::none())
        .unwrap()
    }

    #[test]
    fn classifies_create_account_collision() {
        let ops = vec![
            OperationResult::OpInner(OperationResultTr::Payment(stellar_xdr::PaymentResult::Success)),
            OperationResult::OpInner(OperationResultTr::CreateAccount(CreateAccountResult::AlreadyExist)),
        ];
        let xdr = result_xdr(TransactionResultResult::TxFailed(ops.try_into().unwrap()));
        assert_eq!(classify_failure(Some(&xdr)), Failure::AccountExists);
    }

    #[test]
    fn classifies_other_failures() {
        let xdr = result_xdr(TransactionResultResult::TxBadSeq);
        assert!(matches!(classify_failure(Some(&xdr)), Failure::Other(d) if d.contains("TxBadSeq")));
        let ops = vec![OperationResult::OpInner(OperationResultTr::Payment(
            stellar_xdr::PaymentResult::Underfunded,
        ))];
        let xdr = result_xdr(TransactionResultResult::TxFailed(ops.try_into().unwrap()));
        assert!(matches!(classify_failure(Some(&xdr)), Failure::Other(d) if d.contains("Underfunded")));
        assert!(matches!(classify_failure(None), Failure::Other(_)));
        assert!(matches!(classify_failure(Some("garbage")), Failure::Other(_)));
    }

    #[test]
    fn reads_simulation_results_and_host_errors() {
        // The shapes testnet RPC gave on 2026-11-26.
        let missing = json!({"error": "HostError: Error(WasmVm, MissingValue)", "events": [], "latestLedger": 5934792});
        assert_eq!(
            decode_simulation(&missing),
            Ok(Simulation::Failed("HostError: Error(WasmVm, MissingValue)".into()))
        );
        let void =
            json!({"results": [{"auth": [], "xdr": "AAAAAQ=="}], "minResourceFee": "6720", "latestLedger": 5934792});
        assert_eq!(decode_simulation(&void), Ok(Simulation::Value(ScVal::Void)));
        assert!(decode_simulation(&json!({"latestLedger": 1})).is_err());
        assert!(decode_simulation(&json!({"results": [{"xdr": "garbage"}]})).is_err());
    }

    #[test]
    fn keys_encode() {
        assert!(account_key(&[1; 32]).to_xdr_base64(Limits::none()).is_ok());
        assert!(instance_key(&[1; 32]).to_xdr_base64(Limits::none()).is_ok());
    }
}

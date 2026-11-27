//! Horizon, for two questions: `PAY_TO`'s payments after a cursor, oldest
//! first and with their transactions, and the operations of one transaction.
//!
//! Horizon rather than RPC: RPC's `getEvents` keeps 7 days, Horizon keeps a
//! year, and its `join=transactions` brings each payment's memo along.

use serde::Deserialize;

use super::http::Http;

/// Records per page, Horizon's most.
pub const PAGE: usize = 200;

/// A payment record (`payment`, `create_account`, `path_payment_*`,
/// `account_merge`, `invoke_host_function`…) or an operation record. Each
/// type has its own fields, so all but the common ones are optional.
#[derive(Deserialize)]
pub struct Record {
    pub id: String,
    pub paging_token: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub created_at: String,
    pub transaction_hash: String,
    pub asset_type: Option<String>,
    pub asset_code: Option<String>,
    pub asset_issuer: Option<String>,
    pub from: Option<String>,
    pub to: Option<String>,
    pub amount: Option<String>,
    pub funder: Option<String>,
    pub account: Option<String>,
    pub starting_balance: Option<String>,
    pub into: Option<String>,
    /// Joined in by `join=transactions`.
    pub transaction: Option<Transaction>,
}

#[derive(Deserialize)]
pub struct Transaction {
    pub ledger: u32,
    pub successful: bool,
    pub memo_type: String,
    /// Base64 for a hash memo.
    pub memo: Option<String>,
    pub operation_count: u32,
}

pub struct Horizon<'a> {
    http: &'a Http,
    base: &'static str,
}

impl<'a> Horizon<'a> {
    pub fn new(http: &'a Http, base: &'static str) -> Self {
        Self {
            http,
            base: base.trim_end_matches('/'),
        }
    }

    /// One page of `account`'s payments after `cursor` (from the first when
    /// empty), oldest first, each with its transaction.
    pub fn payments(&self, account: &str, cursor: &str) -> Result<Vec<Record>, String> {
        let mut url = format!(
            "{}/accounts/{account}/payments?join=transactions&order=asc&limit={PAGE}",
            self.base
        );
        if !cursor.is_empty() {
            url.push_str(&format!("&cursor={cursor}"));
        }
        self.records(&url)
    }

    /// The operations of the transaction `hash`; a transaction has at most 100.
    pub fn operations(&self, hash: &str) -> Result<Vec<Record>, String> {
        self.records(&format!("{}/transactions/{hash}/operations?limit={PAGE}", self.base))
    }

    fn records(&self, url: &str) -> Result<Vec<Record>, String> {
        let mut body = self.http.get(url)?;
        serde_json::from_value(body["_embedded"]["records"].take()).map_err(|e| format!("{url}: {e}"))
    }
}

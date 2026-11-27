//! `sync`: `PAY_TO`'s new payments, classified, priced and appended.
//!
//! A sale is a successful native `payment` to `PAY_TO` from another account,
//! in a transaction whose memo is a hash: the 32 bytes of the bought address.
//! It is a `G` sale when the same transaction creates that account, else a
//! `C` sale, as `web/src/sale/purchases.js` reads it. Every other record goes
//! to `other.jsonl`.
//!
//! Every record is keyed by its operation id, so a record already booked is
//! never booked again. A transaction pays for one address: a second payment
//! to `PAY_TO` in it goes to `other.jsonl`. The cursor moves past a
//! record only once it is written; a sale that cannot be priced stops the run
//! there, and the next run starts from it.

use std::collections::HashSet;

use base64::Engine;
use base64::engine::general_purpose::STANDARD as BASE64;
use vanity::amount::{format_xlm, parse_xlm};
use vanity::layout::{Kind, encode_string};
use vanity::rate::RateSource;
use vanity::receipt::Receipt;
use vanity::site::{self, Network};

use super::books::{Books, Cursor, OTHER, Other, SALES, Sale};
use super::horizon::{Horizon, PAGE, Record};
use super::http::Http;
use super::oracle::Oracle;
use super::{eur_text, now, pay_to, rfc3339, unix};

pub fn sync(network: &'static Network, books: &Books) -> Result<(), String> {
    let pay_to = pay_to(network)?;
    std::fs::create_dir_all(books.dir()).map_err(|e| format!("{}: {e}", books.dir().display()))?;
    let cursor = books.cursor(network.name, &pay_to)?.unwrap_or_else(|| Cursor {
        network: network.name.into(),
        pay_to: pay_to.clone(),
        cursor: String::new(),
        synced_at: String::new(),
    });
    let http = Http::new();
    let sales = books.sales()?;
    let mut run = Run {
        books,
        horizon: Horizon::new(&http, network.horizon),
        oracle: Oracle::new(&http, network),
        sold: sales.iter().map(|s| s.hash.clone()).collect(),
        booked: sales
            .into_iter()
            .map(|s| s.operation)
            .chain(books.others()?.into_iter().map(|o| o.id))
            .collect(),
        now: now(),
        pay_to,
        cursor,
        sales: 0,
        others: 0,
    };
    loop {
        let records = run.horizon.payments(&run.pay_to, &run.cursor.cursor)?;
        let full = records.len() == PAGE;
        let booked = records.into_iter().try_for_each(|r| run.book(r));
        books.save_cursor(&run.cursor)?;
        booked?;
        if !full {
            break;
        }
    }
    run.cursor.synced_at = rfc3339(run.now);
    books.save_cursor(&run.cursor)?;
    println!(
        "{}: {} sales and {} other payments added",
        rfc3339(run.now),
        run.sales,
        run.others
    );
    Ok(())
}

struct Run<'a> {
    books: &'a Books,
    horizon: Horizon<'a>,
    oracle: Oracle<'a>,
    /// Transaction hashes in `sales.jsonl`.
    sold: HashSet<String>,
    /// Operation ids in `sales.jsonl` and `other.jsonl`.
    booked: HashSet<String>,
    now: u64,
    pay_to: String,
    cursor: Cursor,
    sales: usize,
    others: usize,
}

impl Run<'_> {
    /// Books one record, then moves the cursor past it.
    fn book(&mut self, record: Record) -> Result<(), String> {
        let token = record.paging_token.clone();
        if !self.booked.contains(&record.id) {
            let id = record.id.clone();
            match self
                .memo(&record)
                .filter(|_| !self.sold.contains(&record.transaction_hash))
            {
                Some(memo) => {
                    let sale = self.sale(&record, &memo)?;
                    self.books.append(SALES, &sale)?;
                    println!(
                        "sale  {} {} {} XLM {} EUR ({})",
                        sale.kind, sale.address, sale.price_xlm, sale.price_eur, sale.rate_source
                    );
                    self.sold.insert(sale.hash);
                    self.sales += 1;
                }
                None => {
                    let other = other(record);
                    self.books.append(OTHER, &other)?;
                    println!(
                        "other {} {} {}",
                        other.kind,
                        other.amount.as_deref().unwrap_or("-"),
                        other.hash
                    );
                    self.others += 1;
                }
            }
            self.booked.insert(id);
        }
        self.cursor.cursor = token;
        Ok(())
    }

    /// The bought address's 32 bytes when `record` is a sale.
    fn memo(&self, record: &Record) -> Option<[u8; 32]> {
        let tx = record.transaction.as_ref()?;
        let sale = record.kind == "payment"
            && record.asset_type.as_deref() == Some("native")
            && record.to.as_deref() == Some(&self.pay_to)
            && record.from.as_deref() != Some(&self.pay_to)
            && tx.successful
            && tx.memo_type == "hash";
        if !sale {
            return None;
        }
        BASE64.decode(tx.memo.as_deref()?).ok()?.try_into().ok()
    }

    fn sale(&mut self, record: &Record, memo: &[u8; 32]) -> Result<Sale, String> {
        let hash = &record.transaction_hash;
        let tx = record.transaction.as_ref().ok_or("a sale without its transaction")?;
        // A `C` sale is the payment alone: only a longer transaction can
        // create the account.
        let account = encode_string(Kind::Account, memo);
        let creates = tx.operation_count > 1
            && self
                .horizon
                .operations(hash)?
                .iter()
                .any(|op| op.kind == "create_account" && op.account.as_deref() == Some(&account));
        let (kind, address) = if creates {
            ("G", account)
        } else {
            ("C", encode_string(Kind::Contract, memo))
        };
        let amount = record.amount.as_deref().ok_or("a payment without an amount")?;
        let price = parse_xlm(amount).map_err(|e| format!("{hash}: {e}"))?;
        let rate = self
            .oracle
            .rate(unix(&record.created_at)?, self.now)
            .map_err(|e| format!("{hash}: no rate: {e}"))?;
        let receipt = Receipt::new(price, site::SALE.vat_rate, Some(&rate));
        let eur = receipt.eur.ok_or("a receipt without EUR")?;
        Ok(Sale {
            operation: record.id.clone(),
            hash: hash.clone(),
            time: record.created_at.clone(),
            ledger: tx.ledger,
            kind: kind.into(),
            address,
            buyer: record.from.clone().unwrap_or_default(),
            price_xlm: format_xlm(receipt.price),
            net_xlm: format_xlm(receipt.net),
            vat_xlm: format_xlm(receipt.vat),
            vat_rate: receipt.vat_rate.text(),
            price_eur: eur_text(eur.price),
            net_eur: eur_text(eur.net),
            vat_eur: eur_text(eur.vat),
            eur_per_xlm: rate.text(),
            rate_source: match rate.source() {
                RateSource::Reflector => "reflector",
                RateSource::Kraken => "kraken",
            }
            .into(),
            rate_time: rfc3339(rate.timestamp()),
            config_version: site::CONFIG_VERSION,
        })
    }
}

/// A record that is not a sale, with the fields every payment type shares.
fn other(record: Record) -> Other {
    let (from, to, amount) = match record.kind.as_str() {
        "create_account" => (record.funder, record.account, record.starting_balance),
        "account_merge" => (record.account, record.into, None),
        _ => (record.from, record.to, record.amount),
    };
    let asset = if record.kind == "create_account" || record.asset_type.as_deref() == Some("native") {
        Some("native".to_string())
    } else {
        record
            .asset_code
            .map(|code| format!("{code}:{}", record.asset_issuer.unwrap_or_default()))
    };
    let tx = record.transaction;
    Other {
        id: record.id,
        hash: record.transaction_hash,
        time: record.created_at,
        ledger: tx.as_ref().map(|t| t.ledger),
        kind: record.kind,
        from,
        to,
        asset,
        amount,
        memo_type: tx.as_ref().map(|t| t.memo_type.clone()),
        memo: tx.and_then(|t| t.memo),
    }
}

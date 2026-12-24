//! `gaudy ledger`: the books of the sales, read from the chain.
//!
//! Every sale pays `PAY_TO` with a hash memo, so the chain is the sales
//! ledger. `sync` copies it into a directory, priced in EUR with the VAT
//! inside; `status`, `report` and `receipt` read only that directory:
//!
//! - `sales.jsonl`: one row per sale;
//! - `other.jsonl`: every other payment record of `PAY_TO`, so the books are
//!   complete;
//! - `voids.jsonl`: the sales taken out of the totals, each with its reason;
//! - `cursor.json`: where the last sync stopped;
//! - `synced`: when a sync last read to the end, the one file that changes on
//!   every run.
//!
//! The owner's guide is docs/bookkeeping.md.

mod books;
mod horizon;
mod http;
mod list;
mod oracle;
mod paper;
mod report;
mod rpc;
mod schedule;
mod sync;

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use clap::Subcommand;
use time::OffsetDateTime;
use time::format_description::well_known::Rfc3339;
use vanity::layout::{Kind, encode_string};
use vanity::site::Network;

use books::Books;

#[derive(Subcommand)]
pub enum Command {
    /// Append `PAY_TO`'s new payments: sales priced in EUR, the rest as they are.
    Sync {
        /// Commit the books to git when they changed, on `main` only.
        #[arg(long)]
        commit: bool,
        /// Push `main` to its upstream when its unpushed commits are the books' only.
        #[arg(long)]
        push: bool,
        /// Show a notification when the books are stale, or could not be committed or pushed.
        #[arg(long)]
        alert: bool,
    },
    /// The last sync and the totals. Fails when the last sync is over 12 h old.
    Status,
    /// A period's totals, and the year's gross for the OSS threshold.
    Report {
        /// `YYYY-MM`, `YYYY-Q1` to `YYYY-Q4`, or `YYYY`, in UTC.
        #[arg(long, alias = "month", value_parser = report::Period::parse)]
        period: report::Period,
        /// Also write its sales as a PDF, in German, for the accountant.
        #[arg(long, value_name = "FILE")]
        pdf: Option<PathBuf>,
    },
    /// One sale's receipt, the lines the page prints.
    Receipt { hash: String },
    /// Take a sale out of the totals, such as the owner's own test purchase.
    /// Its row stays as it was booked.
    Void {
        /// The sale's transaction hash.
        hash: String,
        #[arg(long)]
        reason: String,
    },
}

pub fn run(network: &'static Network, dir: &Path, command: Command) -> Result<(), String> {
    let books = Books::new(dir);
    match command {
        Command::Sync { commit, push, alert } => {
            let synced = sync::sync(network, &books);
            let committed = if commit { schedule::commit(dir) } else { Ok(()) };
            let pushed = if push { schedule::push(dir) } else { Ok(()) };
            if alert {
                match report::stale(&books) {
                    Ok(None) => {}
                    Ok(Some(why)) | Err(why) => schedule::alert("GAUDY books are stale", &why),
                }
                if let Err(why) = &committed {
                    schedule::alert("GAUDY books not committed", why);
                }
                if let Err(why) = &pushed {
                    schedule::alert("GAUDY books not pushed", why);
                }
            }
            let errors: Vec<String> = [synced, committed, pushed]
                .into_iter()
                .filter_map(Result::err)
                .collect();
            if errors.is_empty() {
                Ok(())
            } else {
                Err(errors.join("; "))
            }
        }
        Command::Status => report::status(network, &books),
        Command::Report { period, pdf } => report::period(network, &books, &period, pdf.as_deref()),
        Command::Receipt { hash } => report::receipt(network, &books, &hash),
        Command::Void { hash, reason } => {
            let _lock = books.lock()?;
            books.cursor(network.name, &pay_to(network))?;
            let sale = books.void(&hash, &reason, &rfc3339(now())?)?;
            println!(
                "void  {} {} {} XLM: {}",
                sale.kind,
                sale.address,
                sale.price_xlm,
                reason.trim()
            );
            Ok(())
        }
    }
}

/// The network's `PAY_TO` as a `G` address.
fn pay_to(network: &Network) -> String {
    encode_string(Kind::Account, &network.pay_to)
}

/// Unix seconds now.
fn now() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_secs())
}

/// Unix seconds of an RFC 3339 time, such as Horizon's `2026-11-26T12:40:33Z`.
fn unix(text: &str) -> Result<u64, String> {
    let time = OffsetDateTime::parse(text, &Rfc3339).map_err(|e| format!("not a time: '{text}': {e}"))?;
    u64::try_from(time.unix_timestamp()).map_err(|_| format!("a time before 1970: '{text}'"))
}

/// Unix seconds as RFC 3339 in UTC: `2026-11-26T12:40:33Z`.
fn rfc3339(secs: u64) -> Result<String, String> {
    i64::try_from(secs)
        .ok()
        .and_then(|s| OffsetDateTime::from_unix_timestamp(s).ok())
        .and_then(|t| t.format(&Rfc3339).ok())
        .ok_or_else(|| format!("not a time: {secs}"))
}

/// Cents as EUR text with two decimals: `0.46`.
fn eur_text(cents: i64) -> String {
    format!("{}.{:02}", cents / 100, cents % 100)
}

/// EUR text with two decimals, as [`eur_text`] writes it, in cents.
fn cents(text: &str) -> Result<i64, String> {
    let bad = || format!("not a EUR amount: '{text}'");
    let (whole, frac) = text.split_once('.').ok_or_else(bad)?;
    if whole.is_empty() || frac.len() != 2 || !whole.bytes().chain(frac.bytes()).all(|b| b.is_ascii_digit()) {
        return Err(bad());
    }
    whole
        .parse::<i64>()
        .ok()
        .and_then(|w| w.checked_mul(100)?.checked_add(frac.parse().ok()?))
        .ok_or_else(bad)
}

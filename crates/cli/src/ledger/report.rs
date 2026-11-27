//! `status`, `report` and `receipt`: read the ledger directory, never the
//! network. Totals add the rows' own amounts, each rounded when it was booked.

use std::collections::HashMap;

use vanity::amount::{format_xlm, parse_xlm};
use vanity::site::{self, Network};

use super::books::{Books, Sale, Void};
use super::{cents, eur_text, now, pay_to, unix};

/// The books are stale when the last finished sync is older than this.
const STALE_SECS: u64 = 12 * 3600;
/// The yearly EU cross-border B2C sales above which VAT is due where the
/// buyer lives (OSS), in cents.
const OSS_THRESHOLD: i64 = 10_000 * 100;
/// The page's consent line (`web/app.js`, `fillReceipt`).
const CONSENT: &str = "Before buying, you agreed to immediate delivery and acknowledged that you lose your right \
                       of withdrawal once the transaction confirms.";

pub fn status(network: &'static Network, books: &Books) -> Result<(), String> {
    let pay_to = pay_to(network)?;
    books.cursor(network.name, &pay_to)?;
    let (sales, voids) = counted(books)?;
    let totals = Totals::of(&sales)?;
    let others = books.others()?.len();
    println!("{} {pay_to}", network.name);
    match books.synced()? {
        Some(at) => println!("{:<13} {at}, {:.1} h ago", "last sync", hours(age(&at)?)),
        None => println!("{:<13} never", "last sync"),
    }
    totals.print();
    println!("{:<13} {}", "void", voids.len());
    println!("{:<13} {others}", "other");
    stale(books)?.map_or(Ok(()), Err)
}

/// Why the books are stale, if they are: no sync has read to the end for
/// over 12 hours, which means two scheduled runs in a row failed, or none
/// ever has.
pub fn stale(books: &Books) -> Result<Option<String>, String> {
    Ok(match books.synced()? {
        None => Some(format!("no sync of {} has finished", books.dir().display())),
        Some(at) => {
            let age = age(&at)?;
            (age > STALE_SECS).then(|| format!("the last sync is {:.1} h old", hours(age)))
        }
    })
}

/// Seconds since an RFC 3339 time.
fn age(time: &str) -> Result<u64, String> {
    Ok(now().saturating_sub(unix(time)?))
}

fn hours(secs: u64) -> f64 {
    secs as f64 / 3600.0
}

/// The sales the totals count, and the voids by the sale's hash.
fn counted(books: &Books) -> Result<(Vec<Sale>, HashMap<String, Void>), String> {
    let voids: HashMap<String, Void> = books.voids()?.into_iter().map(|v| (v.hash.clone(), v)).collect();
    let sales = books
        .sales()?
        .into_iter()
        .filter(|s| !voids.contains_key(&s.hash))
        .collect();
    Ok((sales, voids))
}

pub fn month(network: &'static Network, books: &Books, month: &str) -> Result<(), String> {
    let valid = month.len() == 7
        && month.as_bytes()[4] == b'-'
        && month[..4].bytes().all(|b| b.is_ascii_digit())
        && month[5..].bytes().all(|b| b.is_ascii_digit())
        && matches!(month[5..].parse::<u8>(), Ok(1..=12));
    if !valid {
        return Err(format!("--month is YYYY-MM, not '{month}'"));
    }
    books.cursor(network.name, &pay_to(network)?)?;
    let (sales, _) = counted(books)?;
    let of_month: Vec<Sale> = sales.iter().filter(|s| s.time.starts_with(month)).cloned().collect();
    let year = &month[..4];
    let to_date: Vec<Sale> = sales
        .iter()
        .filter(|s| s.time.starts_with(year) && s.time.get(..7).is_some_and(|m| m <= month))
        .cloned()
        .collect();
    let totals = Totals::of(&of_month)?;
    println!("{month} {}, UTC", network.name);
    totals.print();
    println!(
        "{:<13} {} reflector, {} kraken",
        "rates",
        totals.count - totals.kraken,
        totals.kraken
    );
    let gross = Totals::of(&to_date)?.gross_eur;
    println!(
        "{:<13} {} EUR gross from {year}-01 to {month}, of {} EUR: an upper bound, buyers are anonymous",
        format!("OSS {year}"),
        eur_text(gross),
        eur_text(OSS_THRESHOLD)
    );
    Ok(())
}

pub fn receipt(network: &'static Network, books: &Books, hash: &str) -> Result<(), String> {
    let pay_to = pay_to(network)?;
    books.cursor(network.name, &pay_to)?;
    let (sales, voids) = counted(books)?;
    if let Some(void) = voids.get(hash) {
        return Err(format!("sale {hash} is void since {}: {}", void.time, void.reason));
    }
    let sale = sales
        .into_iter()
        .find(|s| s.hash == hash)
        .ok_or_else(|| format!("no sale {hash} in {}", books.dir().display()))?;
    let seller = &site::SELLER;
    println!(
        "{}\n{}\nVAT ID {}\n{}\n",
        seller.name, seller.address, seller.vat_id, seller.email
    );
    let contract = sale.kind == "C";
    let source = match sale.rate_source.as_str() {
        "reflector" => "Reflector",
        "kraken" => "Kraken",
        other => other,
    };
    let lines = [
        ("Date", utc(&sale.time)),
        (
            "Item",
            if contract {
                "Vanity Stellar contract address (salt)"
            } else {
                "Vanity Stellar account"
            }
            .into(),
        ),
        (
            if contract { "Contract address" } else { "Account" },
            sale.address.clone(),
        ),
        ("Buyer wallet", sale.buyer.clone()),
        ("Price", format!("{} XLM  {} EUR", sale.price_xlm, sale.price_eur)),
        ("VAT rate", format!("{}%", sale.vat_rate)),
        ("VAT included", format!("{} XLM  {} EUR", sale.vat_xlm, sale.vat_eur)),
        ("Exchange rate", format!("{} EUR per XLM", sale.eur_per_xlm)),
        ("Rate source", format!("{source}, {}", utc(&sale.rate_time))),
        ("Paid to", pay_to),
        ("Network", format!("Stellar {}", network.name)),
        (
            "Transaction",
            format!("{}  {}/tx/{}", sale.hash, network.explorer, sale.hash),
        ),
        ("Consent", CONSENT.into()),
    ];
    for (term, value) in lines {
        println!("{term:<17}{value}");
    }
    Ok(())
}

/// `2026-11-26T12:40:33Z` as the page prints it: `2026-11-26 12:40:33 UTC`.
fn utc(time: &str) -> String {
    format!("{} UTC", time.trim_end_matches('Z').replacen('T', " ", 1))
}

/// Sums of sales: XLM in stroops, EUR in cents.
#[derive(Default)]
struct Totals {
    count: usize,
    g: usize,
    kraken: usize,
    gross: i64,
    net: i64,
    vat: i64,
    gross_eur: i64,
    net_eur: i64,
    vat_eur: i64,
}

impl Totals {
    fn of(sales: &[Sale]) -> Result<Self, String> {
        let mut t = Self::default();
        let xlm = |text: &str| parse_xlm(text).map_err(|e| e.to_string());
        for s in sales {
            t.count += 1;
            t.g += usize::from(s.kind == "G");
            t.kraken += usize::from(s.rate_source == "kraken");
            t.gross += xlm(&s.price_xlm)?;
            t.net += xlm(&s.net_xlm)?;
            t.vat += xlm(&s.vat_xlm)?;
            t.gross_eur += cents(&s.price_eur)?;
            t.net_eur += cents(&s.net_eur)?;
            t.vat_eur += cents(&s.vat_eur)?;
        }
        Ok(t)
    }

    fn print(&self) {
        println!(
            "{:<13} {} ({} G, {} C)",
            "sales",
            self.count,
            self.g,
            self.count - self.g
        );
        for (term, xlm, eur) in [
            ("gross", self.gross, self.gross_eur),
            ("net", self.net, self.net_eur),
            ("VAT", self.vat, self.vat_eur),
        ] {
            println!("{term:<13} {:>14} XLM {:>12} EUR", format_xlm(xlm), eur_text(eur));
        }
    }
}

//! `status`, `report` and `receipt`: read the ledger directory, never the
//! network. Totals add the rows' own amounts, each rounded when it was booked.

use std::collections::HashMap;
use std::fs;
use std::path::Path;

use time::{Month, util::days_in_month};
use vanity::amount::{format_xlm, parse_xlm};
use vanity::site::{self, Network};

use super::books::{Books, Sale, Void};
use super::{cents, eur_text, list, now, pay_to, unix};

/// The books are stale when the last finished sync is older than this.
const STALE_SECS: u64 = 12 * 3600;
/// The yearly EU cross-border B2C sales above which VAT is due where the
/// buyer lives (OSS), in cents.
pub const OSS_THRESHOLD: i64 = 10_000 * 100;
/// The page's consent line (`web/app.js`, `fillReceipt`).
const CONSENT: &str = "Before buying, you agreed to immediate delivery and acknowledged that you lose your right \
                       of withdrawal once the transaction confirms.";

pub fn status(network: &'static Network, books: &Books) -> Result<(), String> {
    let pay_to = pay_to(network);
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

/// A month, a quarter or a year in UTC, as its first and last month.
#[derive(Clone)]
pub struct Period {
    name: String,
    year: i32,
    first: u8,
    last: u8,
}

impl Period {
    /// `2026-12`, `2026-Q4` or `2026`.
    pub fn parse(text: &str) -> Result<Self, String> {
        let digits = |t: &str, len| (t.len() == len).then(|| t.parse::<u16>().ok()).flatten();
        let (year, part) = text.split_once('-').map_or((text, None), |(y, p)| (y, Some(p)));
        let months = match part {
            None => Some((1, 12)),
            Some("Q1") => Some((1, 3)),
            Some("Q2") => Some((4, 6)),
            Some("Q3") => Some((7, 9)),
            Some("Q4") => Some((10, 12)),
            Some(month) => digits(month, 2)
                .filter(|m| (1..=12).contains(m))
                .map(|m| (m as u8, m as u8)),
        };
        let bad = || "a period is YYYY-MM, YYYY-Q1 to YYYY-Q4, or YYYY".to_string();
        let (first, last) = months.ok_or_else(bad)?;
        Ok(Self {
            name: text.into(),
            year: digits(year, 4).ok_or_else(bad)?.into(),
            first,
            last,
        })
    }

    /// Its months, as `2026-12`.
    pub fn months(&self) -> Vec<String> {
        (self.first..=self.last).map(|m| self.month(m)).collect()
    }

    fn month(&self, month: u8) -> String {
        format!("{:04}-{month:02}", self.year)
    }

    /// Whether an RFC 3339 time in UTC falls in it.
    pub fn holds(&self, time: &str) -> bool {
        self.between(self.first, time)
    }

    /// Whether a time falls between the year's start and the period's end.
    pub fn year_to_date(&self, time: &str) -> bool {
        self.between(1, time)
    }

    fn between(&self, first: u8, time: &str) -> bool {
        time.get(..7)
            .is_some_and(|m| *self.month(first) <= *m && *m <= *self.month(self.last))
    }

    /// Whether the period was over at `time`.
    pub fn ended_by(&self, time: &str) -> bool {
        time.get(..7).is_some_and(|m| *m > *self.month(self.last))
    }

    /// Its first and last day, as `31.12.2026`.
    pub fn days(&self) -> Result<(String, String), String> {
        let month = Month::try_from(self.last).map_err(|e| e.to_string())?;
        let day = |day: u8, month: u8| format!("{day:02}.{month:02}.{:04}", self.year);
        Ok((day(1, self.first), day(days_in_month(month, self.year), self.last)))
    }

    /// `Dezember 2026`, `4. Quartal 2026` or `2026`.
    pub fn german(&self) -> String {
        const MONTHS: [&str; 12] = [
            "Jänner",
            "Februar",
            "März",
            "April",
            "Mai",
            "Juni",
            "Juli",
            "August",
            "September",
            "Oktober",
            "November",
            "Dezember",
        ];
        match self.last - self.first {
            0 => format!("{} {}", MONTHS[usize::from(self.first) - 1], self.year),
            2 => format!("{}. Quartal {}", self.last / 3, self.year),
            _ => self.year.to_string(),
        }
    }
}

/// The period's totals, and its sales as a PDF in `pdf` when one is asked for.
pub fn period(network: &'static Network, books: &Books, period: &Period, pdf: Option<&Path>) -> Result<(), String> {
    books.cursor(network.name, &pay_to(network))?;
    let (sales, _) = counted(books)?;
    let totals = Totals::of(sales.iter().filter(|s| period.holds(&s.time)))?;
    println!("{} {}, UTC", period.name, network.name);
    totals.print();
    println!(
        "{:<13} {} reflector, {} kraken",
        "rates",
        totals.count - totals.kraken,
        totals.kraken
    );
    let to_date = Totals::of(sales.iter().filter(|s| period.year_to_date(&s.time)))?;
    println!(
        "{:<13} {} EUR gross from {} to {}, of {} EUR: an upper bound, buyers are anonymous",
        format!("OSS {}", period.year),
        eur_text(to_date.gross_eur),
        period.month(1),
        period.month(period.last),
        eur_text(OSS_THRESHOLD)
    );
    let Some(file) = pdf else { return Ok(()) };
    outside(books.dir(), file)?;
    fs::write(file, list::pdf(network, books, period)?).map_err(|e| format!("{}: {e}", file.display()))?;
    println!("{:<13} {}", "pdf", file.display());
    Ok(())
}

/// Refuses a `file` in the books' directory: the schedule commits and
/// publishes everything there.
fn outside(dir: &Path, file: &Path) -> Result<(), String> {
    let real = |path: &Path| path.canonicalize().map_err(|e| format!("{}: {e}", path.display()));
    let parent = match file.parent() {
        Some(parent) if !parent.as_os_str().is_empty() => parent,
        _ => Path::new("."),
    };
    if real(parent)?.starts_with(real(dir)?) {
        return Err(format!(
            "{} is published with the books: write the PDF outside it",
            dir.display()
        ));
    }
    Ok(())
}

pub fn receipt(network: &'static Network, books: &Books, hash: &str) -> Result<(), String> {
    let pay_to = pay_to(network);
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
pub struct Totals {
    pub count: usize,
    g: usize,
    kraken: usize,
    pub gross: i64,
    net: i64,
    vat: i64,
    pub gross_eur: i64,
    pub net_eur: i64,
    pub vat_eur: i64,
}

impl Totals {
    pub fn of<'a>(sales: impl IntoIterator<Item = &'a Sale>) -> Result<Self, String> {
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

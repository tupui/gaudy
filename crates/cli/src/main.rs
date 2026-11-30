//! `gaudy`: the operator's command line.
//!
//! - `grind`: hunt a pattern on every core and print the finds with their price;
//! - `quote`: where a word can go in an address, its price and how long it takes;
//! - `rates`: how often each tier of listed words turns up at a given speed,
//!   to set the feed's bars in `config/gaudy.toml`;
//! - `ledger`: the books, every sale to `PAY_TO` priced in EUR with its VAT
//!   (docs/bookkeeping.md).

mod grinder;
mod ledger;

use std::path::PathBuf;
use std::sync::Arc;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::time::{Duration, Instant};

use clap::{Parser, Subcommand, ValueEnum};
use grinder::Grinder;
use vanity::amount::format_xlm;
use vanity::contract::{Deployer, SaltWalker};
use vanity::grind::{Hit, Matcher, Secret, Target};
use vanity::layout::{Kind, Pattern};
use vanity::quote::quote;
use vanity::site::{self, Network};
use vanity::words::{Grade, Tier, WordIndex};
use vanity_fast::FastWalker;

/// Keys per second of a laptop browser on the shipped build (docs/browser.md).
const BROWSER_KEYS_PER_SEC: f64 = 180e6;

#[derive(Parser)]
#[command(name = "gaudy", about = "GAUDY's command line: grind, quote, rates, ledger")]
struct Cli {
    #[command(subcommand)]
    command: Command,
}

#[derive(Clone, Copy, ValueEnum)]
enum KindArg {
    G,
    C,
}

impl From<KindArg> for Kind {
    fn from(kind: KindArg) -> Self {
        match kind {
            KindArg::G => Kind::Account,
            KindArg::C => Kind::Contract,
        }
    }
}

#[derive(Clone, Copy, ValueEnum)]
enum NetworkArg {
    Testnet,
    Mainnet,
}

impl NetworkArg {
    fn network(self) -> &'static Network {
        match self {
            NetworkArg::Testnet => &site::TESTNET,
            NetworkArg::Mainnet => &site::MAINNET,
        }
    }
}

#[derive(Subcommand)]
enum Command {
    /// Hunt a pattern on every core and print the finds with their price. A
    /// `G` find prints only its address: a walked key cannot be exported. A
    /// `C` find prints its salt.
    Grind {
        #[arg(long, value_enum)]
        kind: KindArg,
        #[arg(long, default_value = "")]
        prefix: String,
        #[arg(long, default_value = "")]
        suffix: String,
        /// The deployer (`G…` or `C…`), for `--kind c`.
        #[arg(long)]
        deployer: Option<String>,
        #[arg(long, value_enum, default_value = "testnet")]
        network: NetworkArg,
        /// Stop after this many finds; 0 keeps going.
        #[arg(long, default_value_t = 1)]
        count: usize,
        #[arg(long)]
        threads: Option<usize>,
    },
    /// Every placement of a word, with its price and the expected time.
    Quote {
        word: String,
        #[arg(long, value_enum, default_value = "g")]
        kind: KindArg,
        /// Character 1 for a word that doesn't start with A–D.
        #[arg(long, default_value = "A")]
        second: char,
        #[arg(long, default_value_t = BROWSER_KEYS_PER_SEC)]
        keys_per_sec: f64,
    },
    /// Finds per minute of the listed words, by tier and letters, at a speed.
    Rates {
        #[arg(long, value_enum, default_value = "g")]
        kind: KindArg,
        #[arg(long, default_value_t = BROWSER_KEYS_PER_SEC)]
        keys_per_sec: f64,
    },
    /// The books: every sale to `PAY_TO`, priced in EUR with its VAT.
    Ledger {
        #[arg(long, value_enum)]
        network: NetworkArg,
        /// The ledger directory.
        #[arg(long, default_value = "ledger")]
        dir: PathBuf,
        #[command(subcommand)]
        command: ledger::Command,
    },
}

fn main() {
    let result = match Cli::parse().command {
        Command::Grind {
            kind,
            prefix,
            suffix,
            deployer,
            network,
            count,
            threads,
        } => grind(
            kind.into(),
            &prefix,
            &suffix,
            deployer,
            network.network(),
            count,
            threads,
        ),
        Command::Quote {
            word,
            kind,
            second,
            keys_per_sec,
        } => quote_word(kind.into(), &word, second, keys_per_sec),
        Command::Rates { kind, keys_per_sec } => {
            rates(kind.into(), keys_per_sec);
            Ok(())
        }
        Command::Ledger { network, dir, command } => ledger::run(network.network(), &dir, command),
    };
    if let Err(e) = result {
        eprintln!("gaudy: {e}");
        std::process::exit(1);
    }
}

/// `2^bits` tries at `keys_per_sec`, in words: `3 s`, `12 min`, `2.5 h`.
fn eta(bits: u32, keys_per_sec: f64) -> String {
    let secs = 2f64.powi(bits as i32) / keys_per_sec;
    match secs {
        s if s < 60.0 => format!("{s:.0} s"),
        s if s < 3600.0 => format!("{:.0} min", s / 60.0),
        s if s < 86400.0 => format!("{:.1} h", s / 3600.0),
        s => format!("{:.1} days", s / 86400.0),
    }
}

fn grind(
    kind: Kind,
    prefix: &str,
    suffix: &str,
    deployer: Option<String>,
    network: &'static Network,
    count: usize,
    threads: Option<usize>,
) -> Result<(), String> {
    if site::denied(prefix) || site::denied(suffix) {
        return Err("the pattern holds a denied word".into());
    }
    let pattern = Pattern::new(kind, prefix, suffix).map_err(|e| e.to_string())?;
    eprintln!("looking for {} bits, about 2^{} tries", pattern.bits(), pattern.bits());
    let deployer = match kind {
        Kind::Account => None,
        Kind::Contract => Some(
            deployer
                .as_deref()
                .and_then(Deployer::parse)
                .ok_or("--deployer must be a G or C address")?,
        ),
    };
    // Listed words still price the finds, but only the hunt's are reported.
    let words = WordIndex::new(
        kind,
        site::words(),
        site::MIN_LEN,
        kind == Kind::Contract,
        [u32::MAX; 3],
    );
    let target: Arc<dyn Matcher> = Arc::new(Target {
        words: Some(words),
        hunts: vec![(1, pattern)],
        scope: deployer.map(|d| (d, network.id)),
        ..Default::default()
    });
    let found = Arc::new(AtomicUsize::new(0));
    let sink = {
        let found = found.clone();
        move |hit: Hit| {
            if count != 0 && found.load(Ordering::SeqCst) >= count {
                return false;
            }
            let price = format_xlm(hit.found.price);
            match &*hit.secret {
                Secret::Salt { salt, deployer, .. } => println!(
                    "{}  {price} XLM  salt={} deployer={}",
                    hit.address,
                    hex::encode(salt),
                    deployer.address()
                ),
                Secret::Scalar(_) => println!("{}  {price} XLM", hit.address),
            }
            found.fetch_add(1, Ordering::SeqCst);
            true
        }
    };
    let threads = threads.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    let started = Instant::now();
    let grinder = match deployer {
        None => Grinder::start(
            threads,
            target,
            || Box::new(FastWalker::new(vanity_fast::HALF_BATCH)),
            sink,
        ),
        Some(deployer) => {
            let id = network.id;
            Grinder::start(
                threads,
                target,
                move || Box::new(SaltWalker::new(id, deployer, 4096)),
                sink,
            )
        }
    };
    while !grinder.is_stopped() && (count == 0 || found.load(Ordering::SeqCst) < count) {
        std::thread::sleep(Duration::from_millis(100));
    }
    let secs = started.elapsed().as_secs_f64();
    eprintln!(
        "{} candidates in {secs:.1} s, {:.1} M/s",
        grinder.total(),
        grinder.total() as f64 / secs / 1e6
    );
    Ok(())
}

fn quote_word(kind: Kind, word: &str, second: char, keys_per_sec: f64) -> Result<(), String> {
    let second = second.to_ascii_uppercase();
    if !('A'..='D').contains(&second) {
        return Err("--second is A, B, C or D".into());
    }
    let target = Target {
        words: Some(site::index(kind)),
        ..Default::default()
    };
    let placements = quote(&target, kind, word, second as u8).map_err(|e| e.to_string())?;
    for p in placements {
        let shown = if p.prefix.is_empty() {
            format!("…{}", p.suffix)
        } else {
            format!("{}…", p.prefix)
        };
        println!(
            "{shown:<20} {:>6} XLM  {:>2} bits  {}",
            format_xlm(p.price),
            p.bits,
            eta(p.bits, keys_per_sec)
        );
    }
    Ok(())
}

/// The bits of each place the index puts a word (`words.rs`): right after
/// the kind letter, from character 1, from character 2, and for `C` at the end.
fn placements(kind: Kind, word: &str) -> Vec<u32> {
    let w = word.as_bytes();
    let len = w.len() as u32;
    let mut bits = Vec::new();
    if w[0] == kind.letter() && (b'A'..=b'D').contains(&w[1]) && w.len() > 4 {
        bits.push(2 + 5 * (len - 2));
    }
    if (b'A'..=b'D').contains(&w[0]) {
        bits.push(2 + 5 * (len - 1));
    }
    bits.push(5 * len);
    if kind == Kind::Contract {
        bits.push(5 * len);
    }
    bits
}

fn rates(kind: Kind, keys_per_sec: f64) {
    // Finds per minute by letters, then tier.
    let mut table = [[0f64; 3]; 21];
    for (word, grade) in site::words() {
        let Grade::Word(tier) = grade else { continue };
        for bits in placements(kind, word) {
            let letters = (vanity::layout::letters(bits) as usize).min(20);
            table[letters][tier as usize] += 60.0 * keys_per_sec / 2f64.powi(bits as i32);
        }
    }
    println!(
        "{} at {:.1} M keys/s, finds per minute",
        kind.letter() as char,
        keys_per_sec / 1e6
    );
    println!("{:>7} {:>12} {:>12} {:>12}", "letters", "plain", "cool", "legendary");
    let mut shown = 0.0;
    for (letters, row) in table.iter().enumerate() {
        let cells: Vec<String> = Tier::ALL
            .iter()
            .map(|&tier| {
                let rate = row[tier as usize];
                let on = site::FEED.shows(letters as u32, tier);
                if on {
                    shown += rate;
                }
                format!("{rate:>11.2}{}", if on { '*' } else { ' ' })
            })
            .collect();
        if (4..=10).contains(&letters) {
            println!("{letters:>7} {}", cells.join(" "));
        }
    }
    println!(
        "* shown in the feed: {shown:.1} finds per minute, before the {} ms window and the {} s cool-down",
        site::FEED.window_ms,
        site::FEED.cooldown_secs
    );
}

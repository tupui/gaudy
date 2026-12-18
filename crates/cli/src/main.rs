//! `gaudy`: the operator's command line.
//!
//! - `grind`: hunt a pattern on every core and print the finds with their price;
//! - `quote`: where a word can go in an address, its price and how long it takes;
//! - `rates`: how often each tier of listed words turns up at a given speed,
//!   to set the feed's bars in `config/gaudy.toml`;
//! - `ledger`: the books, every sale to `PAY_TO` priced in EUR with its VAT
//!   (docs/bookkeeping.md);
//! - `campaign`: the running campaign, the hash of its art's manifest, which
//!   the NFT contract stores (`set_manifest`), and the token a seed draws.

mod ledger;

use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, AtomicUsize, Ordering};
use std::time::Instant;

use clap::{Parser, Subcommand, ValueEnum};
use vanity::amount::format_xlm;
use vanity::claim::{Hunt, claim};
use vanity::contract::{Deployer, SaltWalker};
use vanity::grind::{Secret, Target, Walker, verify};
use vanity::layout::{self, Kind, LEN, Pattern};
use vanity::quote::quote;
use vanity::site::{self, Network};
use vanity::words::{self, Grade, Tier, WordIndex};
use vanity_fast::FastWalker;

/// Keys per second of a laptop browser on the shipped build (docs/browser.md).
const BROWSER_KEYS_PER_SEC: f64 = 180e6;

#[derive(Parser)]
#[command(
    name = "gaudy",
    about = "GAUDY's command line: grind, quote, rates, ledger, campaign"
)]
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
    /// The running campaign, its manifest's hash, and the token a seed draws.
    Campaign {
        /// A token's seed, 64 hex digits, to draw.
        #[arg(long)]
        seed: Option<String>,
        /// A session's seed, 64 hex digits: with --address, the token's seed
        /// is that address's in the session (nft::token_seed).
        #[arg(long, conflicts_with = "seed", requires = "address")]
        session: Option<String>,
        #[arg(long, value_enum, default_value = "g")]
        kind: KindArg,
        /// The letters the work fixed.
        #[arg(long, default_value_t = 4)]
        letters: u32,
        /// 0 plain, 1 cool, 2 legendary.
        #[arg(long, default_value_t = 0)]
        tier: u32,
        /// Print the manifest itself.
        #[arg(long)]
        manifest: bool,
        /// An address: what its token records, which then sets the kind,
        /// letters and tier of the draw.
        #[arg(long)]
        address: Option<String>,
        /// The typed word of the hunt that found the address, with the
        /// prefix or suffix its quote placed it as.
        #[arg(long, requires = "address")]
        hunt: Option<String>,
        #[arg(long, default_value = "", requires = "hunt")]
        prefix: String,
        #[arg(long, default_value = "", requires = "hunt")]
        suffix: String,
        /// Write the drawn token's picture (PNG) here, as the server pins it,
        /// and print its IPFS content id.
        #[arg(long)]
        picture: Option<PathBuf>,
        /// The word on the picture's patch; with --address, the claim's.
        #[arg(long, default_value = "GAUDY")]
        word: String,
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
        Command::Campaign {
            seed,
            session,
            kind,
            letters,
            tier,
            manifest,
            address,
            hunt,
            prefix,
            suffix,
            picture,
            word,
        } => {
            let hunt = hunt.as_deref().map(|word| Hunt {
                word,
                prefix: &prefix,
                suffix: &suffix,
            });
            let luck = match (seed.as_deref(), session.as_deref()) {
                (Some(seed), _) => Luck::Seed(seed),
                (_, Some(session)) => Luck::Session(session),
                _ => Luck::None,
            };
            let picture = picture.map(|path| Picture { path, word });
            campaign(
                luck,
                kind.into(),
                letters,
                tier,
                manifest,
                address.as_deref(),
                hunt,
                picture,
            )
        }
    };
    if let Err(e) = result {
        eprintln!("gaudy: {e}");
        std::process::exit(1);
    }
}

/// Where a drawn token's seed comes from: given, or a session's for the address.
enum Luck<'a> {
    None,
    Seed(&'a str),
    Session(&'a str),
}

/// Where to write a drawn token's picture, and the word on its patch.
struct Picture {
    path: PathBuf,
    word: String,
}

#[allow(clippy::too_many_arguments)]
fn campaign(
    luck: Luck<'_>,
    mut kind: Kind,
    mut letters: u32,
    mut tier: u32,
    manifest: bool,
    address: Option<&str>,
    hunt: Option<Hunt>,
    mut picture: Option<Picture>,
) -> Result<(), String> {
    let campaign = nft::CAMPAIGN.ok_or("no campaign runs: config/gaudy.toml has no [campaign] active")?;
    if manifest {
        println!("{}", campaign.manifest);
        return Ok(());
    }
    if let Some(address) = address {
        let (k, key) = layout::decode(address).ok_or("not an address")?;
        let target = Target {
            words: Some(site::index(k)),
            ..Default::default()
        };
        let c = claim(&target, &layout::encode(k, &key), hunt).map_err(|e| e.to_string())?;
        (kind, letters) = (k, c.letters);
        if let Some(p) = picture.as_mut() {
            p.word = c.word.clone();
        }
        tier = match c.tier {
            Tier::Plain => 0,
            Tier::Cool => 1,
            Tier::Legendary => 2,
        };
        println!(
            "{} ({}{}): {} letters, {:?}, level {}, {} XLM",
            c.word,
            campaign.prefix,
            c.word.to_ascii_lowercase(),
            c.letters,
            c.tier,
            campaign.levels[campaign.level(c.letters) as usize].0,
            format_xlm(c.price)
        );
        if matches!(luck, Luck::None) {
            return Ok(());
        }
    }
    let derived = match (&luck, address) {
        (Luck::Session(session), Some(address)) => {
            let session: [u8; 32] = hex::decode(session)
                .ok()
                .and_then(|s| s.try_into().ok())
                .ok_or("a session's seed is 64 hex digits")?;
            let seed = hex::encode(nft::token_seed(&session, address));
            println!("seed {seed}");
            Some(seed)
        }
        _ => None,
    };
    let given = match luck {
        Luck::Seed(seed) => Some(seed),
        _ => None,
    };
    let Some(seed) = derived.as_deref().or(given) else {
        println!(
            "{}, {} tokens, NFT contract {}",
            campaign.name, campaign.supply, campaign.nft
        );
        println!("manifest {}", hex::encode(campaign.manifest_hash));
        return Ok(());
    };
    let seed: [u8; 32] = hex::decode(seed)
        .ok()
        .and_then(|s| s.try_into().ok())
        .ok_or("a seed is 64 hex digits")?;
    let crew = campaign.crew(kind.letter()).ok_or("no crew")?;
    let level = campaign.level(letters);
    let draw = crew.draw(&seed, level, tier);
    println!(
        "{}, {}, background {}",
        crew.name, campaign.levels[level as usize].0, draw.background
    );
    for (name, value) in &draw.traits {
        println!("  {name}: {value}");
    }
    for layer in &draw.layers {
        match layer {
            nft::Layer::File(path) => println!("  layer {path}"),
            nft::Layer::Patch => println!("  layer (the word's patch)"),
        }
    }
    if let Some(Picture { path, word }) = picture {
        let patch = nft::render::Patch {
            word: &word,
            at: crew.patch.0,
            tier,
        };
        let started = std::time::Instant::now();
        let png = nft::render::picture(&draw, &patch, &|p| nft::render::layer(p), nft::FONT_TTF)?;
        let took = started.elapsed();
        std::fs::write(&path, &png).map_err(|e| format!("{}: {e}", path.display()))?;
        println!(
            "picture {} ({} bytes, {} ms), ipfs {}",
            path.display(),
            png.len(),
            took.as_millis(),
            nft::render::cid(&png)
        );
    }
    Ok(())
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
    let words = WordIndex::new(kind, site::words(), kind == Kind::Contract, [u32::MAX; 3]);
    let target = Target {
        words: Some(words),
        hunts: vec![(1, pattern)],
        scope: deployer.map(|d| (d, network.id)),
    };
    let (tried, found) = (AtomicU64::new(0), AtomicUsize::new(0));
    let run = || {
        let mut walker: Box<dyn Walker> = match deployer {
            None => Box::new(FastWalker::new(vanity_fast::HALF_BATCH)),
            Some(deployer) => Box::new(SaltWalker::new(network.id, deployer, 4096)),
        };
        let mut hits = Vec::new();
        while count == 0 || found.load(Ordering::Relaxed) < count {
            tried.fetch_add(walker.batch(&target, &mut hits), Ordering::Relaxed);
            for hit in hits.drain(..) {
                if !verify(&hit, &target) {
                    eprintln!(
                        "gaudy: the kernel reported {}, which fails re-derivation: dropped",
                        hit.address
                    );
                    continue;
                }
                if found.fetch_add(1, Ordering::Relaxed) >= count && count != 0 {
                    return;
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
            }
        }
    };
    let threads = threads.unwrap_or_else(|| std::thread::available_parallelism().map_or(1, |n| n.get()));
    let started = Instant::now();
    std::thread::scope(|scope| {
        for _ in 0..threads.max(1) {
            scope.spawn(run);
        }
    });
    let (tried, secs) = (tried.into_inner() as f64, started.elapsed().as_secs_f64());
    eprintln!("{tried} candidates in {secs:.1} s, {:.1} M/s", tried / secs / 1e6);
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

fn rates(kind: Kind, keys_per_sec: f64) {
    // Finds per minute by letters, then tier.
    let mut table = [[0f64; 3]; 21];
    for (word, grade) in site::words() {
        let Grade::Word(tier) = grade else { continue };
        // The feed shows words at the end of a `C` only.
        let end = (kind == Kind::Contract).then_some(LEN - word.len());
        for start in words::starts(kind, word).chain(end) {
            let bits = words::bits(start, word.len());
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

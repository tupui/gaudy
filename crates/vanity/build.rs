//! Compiles `config/gaudy.toml` and the word lists into `vanity::site`.
//!
//! Everything is checked here, so a bad config fails the build rather than a
//! sale: amounts and multipliers, strkeys, the escrow key, and every word.
//! Each word is kept in one list only, denied first, then the higher tier.
//! `GAUDY_NETWORK` (testnet unless set) picks `site::NETWORK`; a build for a
//! network without `pay_to` fails.

// The core's clippy.toml forbids I/O; reading the config is this script's job.
#![allow(clippy::disallowed_methods)]

use std::collections::{BTreeMap, HashSet};
use std::fmt::Write as _;
use std::path::{Path, PathBuf};
use std::{env, fs};

use serde::Deserialize;
use sha2::{Digest, Sha256};

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Config {
    version: u32,
    price: Price,
    words: Words,
    feed: Feed,
    sale: Sale,
    seller: Seller,
    escrow: Escrow,
    network: BTreeMap<String, Network>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Price {
    cap: String,
    top: String,
    letters: Vec<(u32, String)>,
    tier: Tiers,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Tiers {
    legendary: String,
    cool: String,
    plain: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Words {
    min_len: usize,
    legendary: String,
    cool: String,
    plain: String,
    deny: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Feed {
    legendary: u32,
    cool: u32,
    plain: u32,
    window_ms: u32,
    cooldown_secs: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Sale {
    fee_per_op: u32,
    starting_balance_margin: String,
    valid_secs: u64,
    vat_rate: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Seller {
    name: String,
    address: String,
    vat_id: String,
    email: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Escrow {
    key: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct Network {
    passphrase: String,
    pay_to: String,
    rpc: Vec<String>,
    horizon: String,
    explorer: String,
    oracle_xlm: String,
    oracle_fx: String,
}

fn fail(message: impl AsRef<str>) -> ! {
    panic!("config/gaudy.toml: {}", message.as_ref())
}

/// A decimal with at most `decimals` places, as an integer of that scale:
/// `fixed("1.5", 3) == 1500`.
fn fixed(text: &str, decimals: u32, what: &str) -> i64 {
    let (whole, frac) = text.trim().split_once('.').unwrap_or((text.trim(), ""));
    let digits = |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
    if !digits(whole) || !(frac.is_empty() || digits(frac)) || frac.len() > decimals as usize {
        fail(format!(
            "{what} '{text}' is not a decimal with at most {decimals} places"
        ));
    }
    let scale = 10i64.pow(decimals);
    let frac = format!("{frac:0<width$}", width = decimals as usize);
    let value = whole
        .parse::<i64>()
        .ok()
        .and_then(|w| w.checked_mul(scale))
        .and_then(|w| w.checked_add(frac.parse::<i64>().unwrap_or(0)));
    value.unwrap_or_else(|| fail(format!("{what} '{text}' is too large")))
}

fn stroops(text: &str, what: &str) -> i64 {
    fixed(text, 7, what)
}

fn thousandths(text: &str, what: &str) -> u32 {
    let value = fixed(text, 3, what);
    if value <= 0 || value > 1_000_000 {
        fail(format!("{what} '{text}' must be above 0 and at most 1000"));
    }
    value as u32
}

fn account(text: &str, what: &str) -> [u8; 32] {
    match stellar_strkey::Strkey::from_string(text) {
        Ok(stellar_strkey::Strkey::PublicKeyEd25519(key)) => key.0,
        _ => fail(format!("{what} '{text}' is not a G… address")),
    }
}

fn contract(text: &str, what: &str) -> [u8; 32] {
    match stellar_strkey::Strkey::from_string(text) {
        Ok(stellar_strkey::Strkey::Contract(id)) => id.0,
        _ => fail(format!("{what} '{text}' is not a C… address")),
    }
}

/// A word list: one word per line, upper case, A–Z and 2–7. `min_len` bounds
/// the listed tiers; the deny list may hold shorter words.
fn read_list(root: &Path, file: &str, min_len: usize) -> Vec<String> {
    let path = root.join(file);
    println!("cargo:rerun-if-changed={}", path.display());
    let text = fs::read_to_string(&path).unwrap_or_else(|e| fail(format!("{file}: {e}")));
    let mut seen = HashSet::new();
    let mut words = Vec::new();
    for (n, line) in text.lines().enumerate() {
        let word = line.trim().to_ascii_uppercase();
        if word.is_empty() {
            continue;
        }
        let ok = word
            .bytes()
            .all(|b| b.is_ascii_uppercase() || (b'2'..=b'7').contains(&b));
        if !ok || word.len() < min_len || word.len() > 20 {
            fail(format!(
                "{file}:{}: '{word}' is not {min_len}–20 characters of A–Z and 2–7",
                n + 1
            ));
        }
        if seen.insert(word.clone()) {
            words.push(word);
        }
    }
    words
}

fn main() {
    let manifest = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let root = manifest.join("../..");
    let config_path = root.join("config/gaudy.toml");
    println!("cargo:rerun-if-changed={}", config_path.display());
    println!("cargo:rerun-if-env-changed=GAUDY_NETWORK");

    let text = fs::read_to_string(&config_path).unwrap_or_else(|e| fail(e.to_string()));
    let config: Config = toml::from_str(&text).unwrap_or_else(|e| fail(e.to_string()));
    if config.version != 1 {
        fail(format!("version {} is not 1", config.version));
    }

    // Prices.
    let cap = stroops(&config.price.cap, "price.cap");
    let mut steps = Vec::new();
    for (letters, xlm) in &config.price.letters {
        let price = stroops(xlm, "price.letters");
        if price <= 0 || price > cap {
            fail(format!(
                "price for {letters} letters must be above 0 and at most the cap"
            ));
        }
        if steps.last().is_some_and(|&(l, p)| l >= *letters || p > price) {
            fail("price.letters must grow with the letters");
        }
        steps.push((*letters, price));
    }
    if steps.is_empty() {
        fail("price.letters is empty");
    }
    let tiers = [
        thousandths(&config.price.tier.plain, "price.tier.plain"),
        thousandths(&config.price.tier.cool, "price.tier.cool"),
        thousandths(&config.price.tier.legendary, "price.tier.legendary"),
    ];
    if !(tiers[0] <= tiers[1] && tiers[1] <= tiers[2]) {
        fail("price.tier must not fall from plain to cool to legendary");
    }
    let top = thousandths(&config.price.top, "price.top");

    // Words: deny first, then the higher tier keeps a word listed twice.
    let w = &config.words;
    if w.min_len < 4 {
        fail("words.min_len is at least 4: the index keys four characters");
    }
    let deny = read_list(&root, &w.deny, 3);
    let mut taken: HashSet<String> = deny.iter().cloned().collect();
    let mut tier = |file: &str| {
        let list: Vec<String> = read_list(&root, file, w.min_len)
            .into_iter()
            .filter(|word| !taken.contains(word))
            .collect();
        taken.extend(list.iter().cloned());
        list
    };
    let legendary = tier(&w.legendary);
    let cool = tier(&w.cool);
    let plain = tier(&w.plain);

    // Sale and seller.
    let vat = fixed(&config.sale.vat_rate, 2, "sale.vat_rate");
    if vat > 10_000 {
        fail("sale.vat_rate is above 100");
    }
    if config.sale.fee_per_op < 100 || config.sale.valid_secs == 0 {
        fail("sale.fee_per_op is at least 100 stroops and sale.valid_secs above 0");
    }
    let margin = stroops(&config.sale.starting_balance_margin, "sale.starting_balance_margin");
    let key = &config.escrow.key;
    if key.len() != 64 || !key.bytes().all(|b| b.is_ascii_hexdigit()) {
        fail("escrow.key is 32 bytes in hex");
    }
    let escrow: Vec<u8> = (0..32)
        .map(|i| u8::from_str_radix(&key[2 * i..2 * i + 2], 16).unwrap())
        .collect();

    // Networks.
    // Unset or empty (make exports it empty when .env lacks it) is testnet.
    let selected = env::var("GAUDY_NETWORK")
        .ok()
        .filter(|network| !network.is_empty())
        .unwrap_or_else(|| "testnet".into());
    let mut out = String::new();
    for name in ["testnet", "mainnet"] {
        let n = config
            .network
            .get(name)
            .unwrap_or_else(|| fail(format!("[network.{name}] is missing")));
        if n.rpc.is_empty()
            || n.rpc
                .iter()
                .chain([&n.horizon, &n.explorer])
                .any(|u| !u.starts_with("https://"))
        {
            fail(format!(
                "network.{name}: rpc, horizon and explorer are https URLs, at least one rpc"
            ));
        }
        let pay_to = (!n.pay_to.is_empty()).then(|| account(&n.pay_to, "pay_to"));
        if name == selected && pay_to.is_none() {
            fail(format!("GAUDY_NETWORK={name} but network.{name}.pay_to is not set"));
        }
        let id: [u8; 32] = Sha256::digest(n.passphrase.as_bytes()).into();
        writeln!(
            out,
            "pub const {}: Network = Network {{ name: {name:?}, passphrase: {:?}, id: {id:?}, pay_to: {pay_to:?}, \
             rpc: &{:?}, horizon: {:?}, explorer: {:?}, oracle_xlm: {:?}, oracle_fx: {:?} }};",
            name.to_uppercase(),
            n.passphrase,
            n.rpc,
            n.horizon,
            n.explorer,
            contract(&n.oracle_xlm, "oracle_xlm"),
            contract(&n.oracle_fx, "oracle_fx"),
        )
        .unwrap();
    }
    let network = match selected.as_str() {
        "testnet" | "mainnet" => selected.to_uppercase(),
        other => fail(format!("GAUDY_NETWORK '{other}' is neither testnet nor mainnet")),
    };

    let f = &config.feed;
    let s = &config.seller;
    writeln!(out, "pub const NETWORK: Network = {network};").unwrap();
    writeln!(out, "pub const CONFIG_VERSION: u32 = {};", config.version).unwrap();
    writeln!(
        out,
        "pub const PRICES: Prices = Prices {{ steps: &{steps:?}, cap: {cap}, top: {top}, tiers: {tiers:?} }};"
    )
    .unwrap();
    writeln!(
        out,
        "pub const FEED: Feed = Feed {{ bars: [{}, {}, {}], window_ms: {}, cooldown_secs: {} }};",
        f.plain, f.cool, f.legendary, f.window_ms, f.cooldown_secs
    )
    .unwrap();
    writeln!(
        out,
        "pub const SALE: Sale = Sale {{ fee_per_op: {}, starting_balance_margin: {margin}, valid_secs: {}, \
         vat_rate: VatRate::from_hundredths({vat}) }};",
        config.sale.fee_per_op, config.sale.valid_secs
    )
    .unwrap();
    writeln!(
        out,
        "pub const SELLER: Seller = Seller {{ name: {:?}, address: {:?}, vat_id: {:?}, email: {:?} }};",
        s.name, s.address, s.vat_id, s.email
    )
    .unwrap();
    writeln!(out, "pub const ESCROW_KEY: [u8; 32] = {escrow:?};").unwrap();
    writeln!(out, "pub const MIN_LEN: usize = {};", w.min_len).unwrap();
    // One string per list, a word per line: far smaller in the WASM module
    // than an array of string slices.
    for (name, list) in [
        ("LEGENDARY", &legendary),
        ("COOL", &cool),
        ("PLAIN", &plain),
        ("DENY", &deny),
    ] {
        writeln!(out, "pub const {name}: &str = {:?};", list.join("\n")).unwrap();
    }

    let dest = PathBuf::from(env::var("OUT_DIR").expect("cargo sets it")).join("site.rs");
    fs::write(dest, out).expect("OUT_DIR is writable");
}

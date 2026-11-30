//! The site's configuration, compiled in.
//!
//! `build.rs` reads `config/gaudy.toml` and the word lists, refuses anything
//! malformed, and generates the constants below, so the page, the module and
//! the CLI read the same values and the browser ships no TOML parser.
//! [`NETWORK`] is the network of this build, from `GAUDY_NETWORK` (testnet
//! unless set); a build for a network without `pay_to` fails.

use crate::layout::Kind;
use crate::pricing::Prices;
use crate::vat::VatRate;
use crate::words::{Grade, Tier, WordIndex};

pub struct Network {
    pub name: &'static str,
    pub passphrase: &'static str,
    /// `sha256(passphrase)`.
    pub id: [u8; 32],
    /// Receives every price. `None` until the config sets it.
    pub pay_to: Option<[u8; 32]>,
    /// Stellar RPC endpoints, tried in order.
    pub rpc: &'static [&'static str],
    pub horizon: &'static str,
    pub explorer: &'static str,
    /// Reflector's oracles: XLM in USD, and EUR in USD.
    pub oracle_xlm: [u8; 32],
    pub oracle_fx: [u8; 32],
}

/// What the feed shows.
pub struct Feed {
    /// The fewest letters a word needs to show, by [`Tier`] order.
    pub bars: [u32; 3],
    /// One find per window: the priciest.
    pub window_ms: u32,
    /// How long a word waits before it shows again.
    pub cooldown_secs: u32,
}

impl Feed {
    pub fn shows(&self, letters: u32, tier: Tier) -> bool {
        letters >= self.bars[tier as usize]
    }
}

pub struct Sale {
    /// Stroops per operation.
    pub fee_per_op: u32,
    /// Stroops a new account gets on top of 3 base reserves, so it can pay
    /// its own fees: at its minimum balance it cannot.
    pub starting_balance_margin: i64,
    /// The transaction's max time, in seconds from when it is built.
    pub valid_secs: u64,
    /// Included in every price.
    pub vat_rate: VatRate,
}

pub struct Seller {
    pub name: &'static str,
    pub address: &'static str,
    pub vat_id: &'static str,
    pub email: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/site.rs"));

/// Every listed word with its grade. `build.rs` has already kept each word in
/// one list only: denied first, then the higher tier.
pub fn words() -> impl Iterator<Item = (&'static str, Grade)> {
    let tier = |list: &'static str, tier| list.lines().map(move |w| (w, Grade::Word(tier)));
    tier(LEGENDARY, Tier::Legendary)
        .chain(tier(COOL, Tier::Cool))
        .chain(tier(PLAIN, Tier::Plain))
        .chain(DENY.lines().map(|w| (w, Grade::Denied)))
}

/// The index of every listed word for addresses of `kind`. `C` also indexes
/// suffixes, which the salt kernel filters cheaply. Its words show in the
/// feed from [`FEED`]'s bars.
pub fn index(kind: Kind) -> WordIndex {
    WordIndex::new(kind, words(), MIN_LEN, kind == Kind::Contract, FEED.bars)
}

/// Whether `text` holds a denied word anywhere: such a pattern is never hunted.
pub fn denied(text: &str) -> bool {
    let text = text.to_ascii_uppercase();
    DENY.lines().any(|word| text.contains(word))
}

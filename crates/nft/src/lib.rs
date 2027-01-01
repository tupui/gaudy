//! The running campaign (`campaigns/<name>/`, `[campaign] active` in
//! config/gaudy.toml), compiled from its folder by build.rs, and the one draw
//! of a token's traits. The page shows a draw on the card, the server mints
//! it, and anyone can draw it again from the chain: its inputs are only what
//! a token stores (crew, level, tier, seed) and the manifest, whose hash the
//! contract keeps. No I/O, no clock, no randomness of its own: the seed is.

use sha2::{Digest, Sha256};

/// A campaign, as its folder says.
pub struct Campaign {
    pub name: &'static str,
    /// The closing screen's message.
    pub end: &'static str,
    /// The painter's and the crews' story, a paragraph per blank line.
    pub story: &'static str,
    pub supply: u32,
    /// `(name, from letters)`, from 0 and rising.
    pub levels: &'static [(&'static str, u32)],
    /// The lore's stops, from the top.
    pub descent: &'static [Stop],
    /// The registry the names go to, and the prefix of each.
    pub registry_name: &'static str,
    pub prefix: &'static str,
    /// The NFT contract, deployer of every campaign `C` address, and the
    /// registry's contract, on the build's network.
    pub nft: &'static str,
    pub registry: &'static str,
    /// The campaign's server (worker/), which delivers each sale's token on every network.
    pub server: &'static str,
    /// The IPFS gateway a token's links go through: `https://…/ipfs/`.
    pub gateway: &'static str,
    /// The `G` crew, then the `C` crew.
    pub crews: [Crew; 2],
    /// The art, as canonical JSON, and its SHA-256: the hash the contract keeps.
    pub manifest: &'static str,
    pub manifest_hash: [u8; 32],
}

/// What the page opens on, on every network: the campaign's headline and pitch
/// (empty where it does not run yet), its line (`soon` there) and its levels' names.
pub struct Landing {
    pub title: &'static str,
    pub pitch: &'static str,
    pub line: &'static str,
    pub levels: &'static [&'static str],
}

/// A stop of the lore's way down, `at` metres over the sea. `slot` and `piece`
/// are empty at a crew's own member; `level` and `tier` are what the piece needs.
pub struct Stop {
    pub at: i32,
    pub kind: &'static str,
    pub name: &'static str,
    pub text: &'static str,
    pub slot: &'static str,
    pub piece: &'static str,
    pub level: u32,
    pub tier: u32,
}

pub struct Crew {
    pub id: &'static str,
    pub name: &'static str,
    /// Its story, on its card in the gallery.
    pub lore: &'static str,
    /// The word's patch: centre x, y and rotation in degrees on a
    /// 1000-wide canvas, and the slot number it is drawn after.
    pub patch: ([i32; 3], u32),
    /// `(from level, colours)`.
    pub background: &'static [(u32, &'static [&'static str])],
    pub traits: &'static [Trait],
    /// In drawing order.
    pub slots: &'static [Slot],
}

/// Drawn by luck and shown only through the slots that follow it.
pub struct Trait {
    pub name: &'static str,
    pub options: &'static [Opt],
    /// `(from level, value)`: the value from that level on, whatever luck says.
    pub overrides: &'static [(u32, &'static str)],
}

pub struct Slot {
    pub name: &'static str,
    pub order: u32,
    /// The trait or earlier slot whose value this slot shows, rather than luck.
    pub follows: Option<&'static str>,
    pub from_level: u32,
    /// The weight of drawing nothing.
    pub none: u32,
    pub options: &'static [Opt],
}

pub struct Opt {
    pub name: &'static str,
    pub weight: u32,
    /// The level and tier a token needs to draw it.
    pub level: u32,
    pub tier: u32,
    /// By level, rising: each from its level until the next.
    pub files: &'static [File],
}

pub struct File {
    pub level: u32,
    /// From the campaign folder: `art/<crew>/<NN-slot>/<file>`.
    pub path: &'static str,
}

include!(concat!(env!("OUT_DIR"), "/campaign.rs"));

/// The render rule, which the manifest holds: see [`render`].
pub mod rule {
    include!("../rule.rs");
}

#[cfg(feature = "render")]
pub mod render;

/// What a slot or trait drew: an option, or nothing.
pub const NONE: &str = "none";

/// One layer of a token's picture, bottom first.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Layer {
    File(&'static str),
    /// The word's patch, at the crew's placement.
    Patch,
}

/// A token's traits and picture.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Draw {
    pub background: &'static str,
    /// `(trait or slot, value)`, the hidden traits first, then the slots
    /// drawn at this level, in order; a slot that drew nothing says [`NONE`].
    pub traits: Vec<(&'static str, &'static str)>,
    /// How many draws of such a token, of its level and its word's tier, each
    /// piece luck drew takes on average.
    pub odds: Vec<(&'static str, u32)>,
    /// The slots that drew a piece only some tokens can, for their level or
    /// their word's tier.
    pub rare: Vec<&'static str>,
    pub layers: Vec<Layer>,
}

impl Campaign {
    /// The level a match fixing `letters` letters reaches.
    pub fn level(&self, letters: u32) -> u32 {
        self.levels.iter().rposition(|&(_, from)| from <= letters).unwrap_or(0) as u32
    }

    /// The crew of an address whose strkey starts with `kind`: `G` or `C`.
    pub fn crew(&self, kind: u8) -> Option<&Crew> {
        match kind {
            b'G' => Some(&self.crews[0]),
            b'C' => Some(&self.crews[1]),
            _ => None,
        }
    }
}

/// Whether the registry takes `name` (stellar-registry-contracts, `is_valid`):
/// a lowercase letter, then lowercase letters, digits, `-` and `_`, at most 64
/// in all, and no Rust keyword.
pub fn nameable(name: &str) -> bool {
    const KEYWORDS: &[&str] = &[
        "as", "async", "await", "break", "const", "continue", "crate", "dyn", "else", "enum", "extern", "false", "fn",
        "for", "if", "impl", "in", "let", "loop", "match", "mod", "move", "mut", "pub", "ref", "return", "self",
        "static", "struct", "super", "trait", "true", "type", "unsafe", "use", "where", "while", "abstract", "become",
        "box", "do", "final", "macro", "override", "priv", "typeof", "unsized", "virtual", "yield", "try", "gen",
    ];
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_lowercase())
        && name.len() <= 64
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-' || c == '_')
        && !KEYWORDS.contains(&name)
}

/// The seed the token of `address` draws from, in the session whose seed is
/// `session`: every address its own luck, and the same address the same luck
/// for as long as the session lasts. The token stores this seed and the
/// hash of its session's nonce, which the session's seed is the HMAC of, so
/// anyone holding the luck key can check it.
pub fn token_seed(session: &[u8; 32], address: &str) -> [u8; 32] {
    Sha256::new()
        .chain_update(b"gaudy token seed")
        .chain_update([0])
        .chain_update(session)
        .chain_update(address)
        .finalize()
        .into()
}

/// A number from `seed` for the trait or slot `name`: each has its own, so
/// a new slot changes no other's draw. A change here, or in [`pick`] or
/// [`Crew::draw`], must raise `DRAW` in folder.rs, which the manifest carries.
fn roll(seed: &[u8; 32], name: &str) -> u64 {
    let digest = Sha256::new()
        .chain_update(seed)
        .chain_update([0])
        .chain_update(name)
        .finalize();
    u64::from_be_bytes(digest[..8].try_into().expect("8 bytes"))
}

/// The weights of `options` and of drawing nothing, together.
fn total<'a>(options: impl Iterator<Item = &'a Opt>, none: u32) -> u64 {
    options.map(|o| u64::from(o.weight)).sum::<u64>() + u64::from(none)
}

/// The draws it takes on average to get `option` of `options`, rounded.
fn draws<'a>(option: &Opt, options: impl Iterator<Item = &'a Opt>, none: u32) -> u32 {
    let weight = u64::from(option.weight);
    ((total(options, none) + weight / 2) / weight) as u32
}

/// One of `options` by weight, or `None` by `none`'s weight.
fn pick<'a>(options: impl Iterator<Item = &'a Opt> + Clone, none: u32, roll: u64) -> Option<&'a Opt> {
    let total = total(options.clone(), none);
    if total == 0 {
        return None;
    }
    let mut at = roll % total;
    for option in options {
        if at < u64::from(option.weight) {
            return Some(option);
        }
        at -= u64::from(option.weight);
    }
    None
}

impl Crew {
    /// The token a `seed` draws at `level` for a word of `tier` (0 plain, 1
    /// cool, 2 legendary).
    pub fn draw(&self, seed: &[u8; 32], level: u32, tier: u32) -> Draw {
        let colours = self
            .background
            .iter()
            .rev()
            .find(|(from, _)| *from <= level)
            .map_or(&[][..], |(_, c)| c);
        let background = colours
            .get((roll(seed, "background") % colours.len().max(1) as u64) as usize)
            .copied()
            .unwrap_or("#000000");
        let mut traits = Vec::new();
        let mut odds = Vec::new();
        for t in self.traits {
            let value = match t.overrides.iter().rev().find(|(from, _)| *from <= level) {
                Some((_, value)) => value,
                None => {
                    let drawable = t.options.iter().filter(|o| o.weight > 0);
                    let option = pick(drawable.clone(), 0, roll(seed, t.name));
                    odds.extend(option.map(|o| (t.name, draws(o, drawable, 0))));
                    option.map_or(NONE, |o| o.name)
                }
            };
            traits.push((t.name, value));
        }
        let mut rare = Vec::new();
        let mut layers = Vec::new();
        let (_, patch_after) = self.patch;
        let mut patched = false;
        for slot in self.slots {
            if !patched && slot.order > patch_after {
                layers.push(Layer::Patch);
                patched = true;
            }
            if level < slot.from_level {
                continue;
            }
            let option = match slot.follows {
                Some(followed) => {
                    let value = traits
                        .iter()
                        .find(|(name, _)| *name == followed)
                        .map_or(NONE, |(_, v)| *v);
                    slot.options.iter().find(|o| o.name == value)
                }
                None => {
                    let drawable = slot
                        .options
                        .iter()
                        .filter(|o| o.weight > 0 && o.level <= level && o.tier <= tier);
                    let option = pick(drawable.clone(), slot.none, roll(seed, slot.name));
                    odds.extend(option.map(|o| (slot.name, draws(o, drawable, slot.none))));
                    if option.is_some_and(|o| o.level > 0 || o.tier > 0) {
                        rare.push(slot.name);
                    }
                    option
                }
            };
            traits.push((slot.name, option.map_or(NONE, |o| o.name)));
            if let Some(file) = option.and_then(|o| o.files.iter().rfind(|f| f.level <= level)) {
                layers.push(Layer::File(file.path));
            }
        }
        if !patched {
            layers.push(Layer::Patch);
        }
        Draw {
            background,
            traits,
            odds,
            rare,
            layers,
        }
    }
}

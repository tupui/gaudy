//! Reads a campaign folder and checks it, for build.rs, which compiles it, and
//! for tests/folder.rs, which shows it refuses a broken one. Everything the
//! art is reaches the manifest, whose hash the NFT contract freezes at its
//! first mint, so the manifest is a function of the folder alone: names,
//! weights, gates, placements and each file's SHA-256, in a fixed order.

use std::collections::BTreeMap;
use std::fs;
use std::path::Path;

use serde::Deserialize;
use sha2::{Digest, Sha256};

include!("rule.rs");

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct CampaignToml {
    name: String,
    #[allow(dead_code)] // build.rs reads these four for the landing
    title: String,
    #[allow(dead_code)]
    pitch: String,
    #[allow(dead_code)]
    line: String,
    #[allow(dead_code)]
    soon: String,
    end: String,
    story: String,
    supply: u32,
    /// The campaign's server (worker/): an https URL, or http on localhost.
    server: String,
    /// The IPFS gateway a token's links go through: `https://…/ipfs/`.
    gateway: String,
    crews: BTreeMap<String, String>,
    lore: BTreeMap<String, String>,
    descent: Vec<StopToml>,
    levels: Vec<LevelToml>,
    names: NamesToml,
    #[serde(default)]
    network: BTreeMap<String, NetworkToml>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct LevelToml {
    name: String,
    from: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct StopToml {
    at: i32,
    crew: String,
    name: String,
    text: String,
    #[serde(default)]
    slot: String,
    #[serde(default)]
    piece: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NamesToml {
    registry: String,
    #[serde(default)]
    prefix: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct NetworkToml {
    nft: String,
    registry: String,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct ArtToml {
    name: String,
    patch: PatchToml,
    background: BTreeMap<String, Vec<String>>,
    #[serde(default)]
    traits: BTreeMap<String, TraitToml>,
    #[serde(default)]
    slots: BTreeMap<String, SlotToml>,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct PatchToml {
    at: [i32; 3],
    order: u32,
}

#[derive(Deserialize)]
#[serde(deny_unknown_fields)]
struct TraitToml {
    options: Vec<String>,
    #[serde(default)]
    weights: BTreeMap<String, u32>,
    #[serde(default)]
    from_level: BTreeMap<String, String>,
}

#[derive(Deserialize, Default)]
#[serde(deny_unknown_fields)]
struct SlotToml {
    follows: Option<String>,
    #[serde(default)]
    from_level: u32,
    #[serde(default)]
    none: u32,
    #[serde(default)]
    weights: BTreeMap<String, u32>,
    #[serde(default)]
    needs: BTreeMap<String, NeedsToml>,
}

#[derive(Deserialize, Clone, Copy, Default)]
#[serde(deny_unknown_fields)]
struct NeedsToml {
    #[serde(default)]
    level: u32,
    #[serde(default)]
    tier: u32,
}

/// A checked campaign.
pub struct Folder {
    pub name: String,
    pub end: String,
    pub story: String,
    pub supply: u32,
    /// `(name, from letters)`, from 0 and rising.
    pub levels: Vec<(String, u32)>,
    pub descent: Vec<Stop>,
    pub registry_name: String,
    pub prefix: String,
    /// The NFT contract and the registry on the build's network.
    pub nft: String,
    pub registry: String,
    /// Every network the campaign runs on: `(name, NFT contract, registry)`.
    pub networks: Vec<(String, String, String)>,
    /// The campaign's server, one for every network.
    pub server: String,
    /// The IPFS gateway a token's links go through.
    pub gateway: String,
    /// The `G` crew, then the `C` crew.
    pub crews: [Crew; 2],
    /// The SHA-256 of the patch's font (rule.rs's FONT).
    pub font_sha256: [u8; 32],
}

/// A stop of the lore: `slot` and `piece` are empty at a crew's own member,
/// and `level` and `tier` what the piece needs.
pub struct Stop {
    pub at: i32,
    pub kind: String,
    pub name: String,
    pub text: String,
    pub slot: String,
    pub piece: String,
    pub level: u32,
    pub tier: u32,
}

pub struct Crew {
    /// Its folder in art/.
    pub id: String,
    pub name: String,
    pub lore: String,
    pub patch: ([i32; 3], u32),
    /// `(from level, colours)`.
    pub background: Vec<(u32, Vec<String>)>,
    pub traits: Vec<Trait>,
    /// In drawing order.
    pub slots: Vec<Slot>,
}

pub struct Trait {
    pub name: String,
    pub options: Vec<Opt>,
    /// `(from level, value)`: the value from that level on, whatever luck says.
    pub overrides: Vec<(u32, String)>,
}

pub struct Slot {
    pub name: String,
    pub order: u32,
    pub follows: Option<String>,
    pub from_level: u32,
    /// The weight of drawing nothing.
    pub none: u32,
    pub options: Vec<Opt>,
}

pub struct Opt {
    pub name: String,
    pub weight: u32,
    pub level: u32,
    pub tier: u32,
    /// By level, rising; none for a trait.
    pub files: Vec<File>,
}

pub struct File {
    pub level: u32,
    /// From the campaign folder.
    pub path: String,
    pub sha256: [u8; 32],
    pub size: u64,
}

/// The highest tier, legendary.
const TOP_TIER: u32 = 2;

/// The rule `nft::Crew::draw` follows, in the manifest: a change to it would
/// redraw every token under the same art, so it changes this number, and
/// with it the hash the contract keeps.
pub const DRAW: u32 = 1;

/// Names the draw rolls for itself, which no slot or trait may take.
const RESERVED: [&str; 2] = ["background", "none"];

fn clean(name: &str) -> bool {
    let mut chars = name.chars();
    chars
        .next()
        .is_some_and(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        && chars.all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '-')
}

/// Whether a WebP image is lossless: a VP8L bitstream and no lossy one. Only
/// lossless layers decode to the same pixels with any decoder.
fn webp_lossless(bytes: &[u8]) -> bool {
    let (mut at, mut vp8l) = (12, false);
    while at + 8 <= bytes.len() {
        let id = &bytes[at..at + 4];
        let len = u32::from_le_bytes([bytes[at + 4], bytes[at + 5], bytes[at + 6], bytes[at + 7]]) as usize;
        if id == b"VP8 " {
            return false;
        }
        vp8l |= id == b"VP8L";
        at += 8 + len + (len & 1);
    }
    vp8l
}

/// The width and height of a WebP image, from its header.
fn webp_size(bytes: &[u8]) -> Option<(u32, u32)> {
    if bytes.len() < 30 || &bytes[0..4] != b"RIFF" || &bytes[8..12] != b"WEBP" {
        return None;
    }
    let le24 = |b: &[u8]| u32::from(b[0]) | u32::from(b[1]) << 8 | u32::from(b[2]) << 16;
    match &bytes[12..16] {
        b"VP8X" => Some((le24(&bytes[24..27]) + 1, le24(&bytes[27..30]) + 1)),
        b"VP8 " => Some((
            u32::from(u16::from_le_bytes([bytes[26], bytes[27]]) & 0x3fff),
            u32::from(u16::from_le_bytes([bytes[28], bytes[29]]) & 0x3fff),
        )),
        b"VP8L" => {
            let b = u32::from_le_bytes([bytes[21], bytes[22], bytes[23], bytes[24]]);
            Some(((b & 0x3fff) + 1, ((b >> 14) & 0x3fff) + 1))
        }
        _ => None,
    }
}

/// The options luck can draw in `slot` at `level` for `tier`.
fn drawable(slot: &Slot, level: u32, tier: u32) -> impl Iterator<Item = &Opt> {
    slot.options
        .iter()
        .filter(move |o| o.weight > 0 && o.level <= level && o.tier <= tier)
}

/// Reads `campaigns/<active>` under `root` for `network`, refusing anything
/// broken: a missing file, layers of different sizes, a name on `deny`.
pub fn read(root: &Path, active: &str, network: &str, deny: &[String]) -> Result<Folder, String> {
    let dir = root.join("campaigns").join(active);
    let read_text = |path: &Path, what: &str| fs::read_to_string(path).map_err(|e| format!("{what}: {e}"));

    let campaign: CampaignToml = toml::from_str(&read_text(&dir.join("campaign.toml"), "campaign.toml")?)
        .map_err(|e| format!("campaign.toml: {e}"))?;
    if campaign.supply == 0 {
        return Err("campaign.toml: the supply is 0".into());
    }
    let mut levels: Vec<(String, u32)> = Vec::new();
    for (i, level) in campaign.levels.iter().enumerate() {
        let rises = levels.last().is_none_or(|&(_, from)| level.from > from);
        if level.name.is_empty() || (i == 0 && level.from != 0) || !rises {
            return Err("campaign.toml: levels must start from 0 and rise".into());
        }
        levels.push((level.name.clone(), level.from));
    }
    if levels.is_empty() {
        return Err("campaign.toml: no levels".into());
    }
    let count = levels.len() as u32;
    let net = campaign
        .network
        .get(network)
        .ok_or_else(|| format!("campaign.toml: no [network.{network}]: the campaign has no contracts there"))?;
    for id in campaign.network.values().flat_map(|n| [&n.nft, &n.registry]) {
        if id.len() != 56 || !id.starts_with('C') {
            return Err(format!("campaign.toml: '{id}' is not a contract id"));
        }
    }
    let local = ["http://localhost:", "http://127.0.0.1:"]
        .iter()
        .any(|p| campaign.server.starts_with(p));
    if !(campaign.server.starts_with("https://") || local)
        || campaign.server.ends_with('/')
        || campaign.server.contains(char::is_whitespace)
    {
        return Err(format!(
            "campaign.toml: the server '{}' is no https URL, nor http on localhost, without a trailing /",
            campaign.server
        ));
    }
    if !campaign.gateway.starts_with("https://")
        || !campaign.gateway.ends_with("/ipfs/")
        || campaign.gateway.contains(char::is_whitespace)
    {
        return Err(format!(
            "campaign.toml: the gateway '{}' is no https URL ending in /ipfs/",
            campaign.gateway
        ));
    }
    if campaign.crews.keys().map(String::as_str).ne(["C", "G"]) {
        return Err("campaign.toml: [crews] names one crew for G and one for C".into());
    }
    if campaign.lore.keys().ne(campaign.crews.keys()) {
        return Err("campaign.toml: [lore] has one line for G and one for C".into());
    }

    let mut size: Option<((u32, u32), String)> = None;
    let mut crews = Vec::new();
    for kind in ["G", "C"] {
        let id = &campaign.crews[kind];
        let crew_dir = dir.join("art").join(id);
        let art_path = crew_dir.join("art.toml");
        let here = |what: String| format!("art/{id}: {what}");
        let art: ArtToml = toml::from_str(&read_text(&art_path, &format!("art/{id}/art.toml"))?)
            .map_err(|e| format!("art/{id}/art.toml: {e}"))?;

        // The slots and their files.
        let mut slots = Vec::new();
        let mut entries: Vec<String> = fs::read_dir(&crew_dir)
            .map_err(|e| here(e.to_string()))?
            .filter_map(|e| e.ok())
            .map(|e| e.file_name().to_string_lossy().into_owned())
            .collect();
        entries.sort();
        for entry in entries {
            if entry == "art.toml" || entry.starts_with('.') {
                continue;
            }
            let (order, name) = entry
                .split_once('-')
                .filter(|(_, s)| !RESERVED.contains(s))
                .and_then(|(n, s)| Some((n.parse::<u32>().ok().filter(|_| n.len() == 2)?, s.to_string())))
                .filter(|(_, s)| clean(s))
                .ok_or_else(|| here(format!("'{entry}' is not a slot folder, NN-name")))?;
            let slot_dir = crew_dir.join(&entry);
            let mut files: Vec<String> = fs::read_dir(&slot_dir)
                .map_err(|e| here(format!("{entry}: {e}")))?
                .filter_map(|e| e.ok())
                .map(|e| e.file_name().to_string_lossy().into_owned())
                .collect();
            files.sort();
            let mut options: BTreeMap<String, Vec<File>> = BTreeMap::new();
            for file in files {
                if file.starts_with('.') {
                    continue;
                }
                let stem = file
                    .strip_suffix(".webp")
                    .ok_or_else(|| here(format!("{entry}/{file} is not a .webp")))?;
                let (option, level) = match stem.split_once('@') {
                    Some((o, l)) => (o, l.parse::<u32>().ok().filter(|&l| l < count)),
                    None => (stem, Some(0)),
                };
                let level = level.ok_or_else(|| here(format!("{entry}/{file}: no such level")))?;
                if !clean(option) {
                    return Err(here(format!(
                        "{entry}/{file}: an option is lowercase letters, digits and -"
                    )));
                }
                let path = slot_dir.join(&file);
                let bytes = fs::read(&path).map_err(|e| here(format!("{entry}/{file}: {e}")))?;
                let dims = webp_size(&bytes).ok_or_else(|| here(format!("{entry}/{file} is not a WebP image")))?;
                if !webp_lossless(&bytes) {
                    return Err(here(format!("{entry}/{file} is lossy: every layer is a lossless WebP")));
                }
                if dims != (SIZE, SIZE) {
                    return Err(here(format!(
                        "{entry}/{file} is {}×{}: every layer is {SIZE}×{SIZE}",
                        dims.0, dims.1
                    )));
                }
                let rel = format!("art/{id}/{entry}/{file}");
                match &size {
                    None => size = Some((dims, rel.clone())),
                    Some((first, of)) if *first != dims => {
                        return Err(here(format!(
                            "{entry}/{file} is {}×{}, {of} is {}×{}: every layer shares one size",
                            dims.0, dims.1, first.0, first.1
                        )));
                    }
                    _ => {}
                }
                options.entry(option.to_string()).or_default().push(File {
                    level,
                    path: rel,
                    sha256: Sha256::digest(&bytes).into(),
                    size: bytes.len() as u64,
                });
            }
            if options.is_empty() {
                return Err(here(format!("{entry} is empty")));
            }
            let empty = SlotToml::default();
            let toml = art.slots.get(&name).unwrap_or(&empty);
            for key in toml.weights.keys().chain(toml.needs.keys()) {
                if !options.contains_key(key) {
                    return Err(here(format!("{name}: art.toml names '{key}', which has no file")));
                }
            }
            if toml.from_level >= count {
                return Err(here(format!("{name}: no level {}", toml.from_level)));
            }
            slots.push(Slot {
                order,
                follows: toml.follows.clone(),
                from_level: toml.from_level,
                none: toml.none,
                options: options
                    .into_iter()
                    .map(|(option, files)| {
                        let needs = toml.needs.get(&option).copied().unwrap_or_default();
                        Opt {
                            weight: toml.weights.get(&option).copied().unwrap_or(1),
                            level: needs.level,
                            tier: needs.tier,
                            name: option,
                            files,
                        }
                    })
                    .collect(),
                name,
            });
        }
        slots.sort_by_key(|s| s.order);
        if slots.windows(2).any(|w| w[0].order == w[1].order) {
            return Err(here("two slots share a number".into()));
        }
        for (i, slot) in slots.iter().enumerate() {
            if slots[..i].iter().any(|s| s.name == slot.name) {
                return Err(here(format!("two slots are called '{}'", slot.name)));
            }
        }
        for name in art.slots.keys() {
            if !slots.iter().any(|s| &s.name == name) {
                return Err(here(format!("art.toml sets slot '{name}', which has no folder")));
            }
        }

        // The hidden traits.
        let mut traits = Vec::new();
        for (name, t) in &art.traits {
            if !clean(name)
                || RESERVED.contains(&name.as_str())
                || slots.iter().any(|s| &s.name == name)
                || t.options.is_empty()
            {
                return Err(here(format!(
                    "trait '{name}' needs a clean name of its own and options"
                )));
            }
            let mut overrides = Vec::new();
            for (level, value) in &t.from_level {
                let level = level
                    .parse::<u32>()
                    .ok()
                    .filter(|&l| l < count)
                    .ok_or_else(|| here(format!("trait '{name}': no level {level}")))?;
                if !clean(value) {
                    return Err(here(format!("trait '{name}': '{value}' is not a clean name")));
                }
                overrides.push((level, value.clone()));
            }
            overrides.sort();
            for option in t.options.iter().chain(t.weights.keys()) {
                if !clean(option) || !t.options.contains(option) {
                    return Err(here(format!(
                        "trait '{name}': '{option}' is not one of its clean options"
                    )));
                }
            }
            if t.options.iter().all(|o| t.weights.get(o) == Some(&0)) {
                return Err(here(format!("trait '{name}': every weight is 0")));
            }
            traits.push(Trait {
                name: name.clone(),
                options: t
                    .options
                    .iter()
                    .map(|o| Opt {
                        name: o.clone(),
                        weight: t.weights.get(o).copied().unwrap_or(1),
                        level: 0,
                        tier: 0,
                        files: Vec::new(),
                    })
                    .collect(),
                overrides,
            });
        }

        // Every value a slot can be asked to show, at every level it shows,
        // has a file, and luck always has something to draw.
        for slot in &slots {
            for level in slot.from_level..count {
                let values: Vec<&str> = match &slot.follows {
                    Some(f) => {
                        if let Some(t) = traits.iter().find(|t| &t.name == f) {
                            match t.overrides.iter().rev().find(|(from, _)| *from <= level) {
                                Some((_, v)) => vec![v.as_str()],
                                None => t
                                    .options
                                    .iter()
                                    .filter(|o| o.weight > 0)
                                    .map(|o| o.name.as_str())
                                    .collect(),
                            }
                        } else if let Some(s) = slots.iter().find(|s| &s.name == f && s.order < slot.order) {
                            (0..=TOP_TIER)
                                .flat_map(|tier| drawable(s, level, tier))
                                .map(|o| o.name.as_str())
                                .collect()
                        } else {
                            return Err(here(format!(
                                "{}: follows '{f}', which is no trait or earlier slot",
                                slot.name
                            )));
                        }
                    }
                    None => {
                        for tier in 0..=TOP_TIER {
                            if slot.none == 0 && drawable(slot, level, tier).next().is_none() {
                                return Err(here(format!(
                                    "{}: nothing to draw at level {level}, tier {tier}",
                                    slot.name
                                )));
                            }
                        }
                        drawable(slot, level, TOP_TIER).map(|o| o.name.as_str()).collect()
                    }
                };
                for value in values {
                    let found = slot
                        .options
                        .iter()
                        .find(|o| o.name == value)
                        .and_then(|o| o.files.iter().rfind(|f| f.level <= level));
                    if found.is_none() {
                        return Err(here(format!("{}: no file for '{value}' at level {level}", slot.name)));
                    }
                }
            }
        }

        let mut background = Vec::new();
        for (level, colours) in &art.background {
            let level = level
                .parse::<u32>()
                .ok()
                .filter(|&l| l < count)
                .ok_or_else(|| here(format!("background: no level {level}")))?;
            let colour =
                |c: &String| c.len() == 7 && c.starts_with('#') && c[1..].chars().all(|h| h.is_ascii_hexdigit());
            if colours.is_empty() || !colours.iter().all(colour) {
                return Err(here(format!("background {level}: colours are #rrggbb")));
            }
            background.push((level, colours.clone()));
        }
        background.sort();
        if background.first().is_none_or(|(l, _)| *l != 0) {
            return Err(here("background: none from level 0".into()));
        }

        // Nothing named after another collection.
        let mut named: Vec<&str> = vec![id, &art.name];
        for slot in &slots {
            named.push(&slot.name);
            named.extend(slot.options.iter().map(|o| o.name.as_str()));
        }
        for t in &traits {
            named.push(&t.name);
            named.extend(t.options.iter().map(|o| o.name.as_str()));
            named.extend(t.overrides.iter().map(|(_, v)| v.as_str()));
        }
        for name in named {
            let lower = name.to_ascii_lowercase();
            if let Some(word) = deny.iter().find(|w| lower.contains(w.as_str())) {
                return Err(here(format!(
                    "'{name}' holds '{word}', which campaigns/deny.txt denies"
                )));
            }
        }

        crews.push(Crew {
            id: id.clone(),
            name: art.name,
            lore: campaign.lore[kind].clone(),
            patch: (art.patch.at, art.patch.order),
            background,
            traits,
            slots,
        });
    }

    let Ok([g, c]) = <[Crew; 2]>::try_from(crews) else {
        unreachable!("one crew per kind")
    };
    let mut descent: Vec<Stop> = Vec::new();
    for s in campaign.descent {
        let here = |what: &str| format!("campaign.toml: the descent's '{}' {what}", s.name);
        if descent.last().is_some_and(|above| above.at <= s.at) {
            return Err(here("is not under the one before it"));
        }
        let crew = match s.crew.as_str() {
            "G" => &g,
            "C" => &c,
            _ => return Err(here("names no crew: G or C")),
        };
        let (level, tier) = if s.slot.is_empty() && s.piece.is_empty() {
            (0, 0)
        } else {
            let slot = crew
                .slots
                .iter()
                .find(|slot| slot.name == s.slot && slot.follows.is_none());
            slot.and_then(|slot| slot.options.iter().find(|o| o.name == s.piece && o.weight > 0))
                .map(|o| (o.level, o.tier))
                .ok_or_else(|| here("wears a piece its crew never draws"))?
        };
        descent.push(Stop {
            at: s.at,
            kind: s.crew,
            name: s.name,
            text: s.text,
            slot: s.slot,
            piece: s.piece,
            level,
            tier,
        });
    }
    Ok(Folder {
        name: campaign.name,
        end: campaign.end,
        story: campaign.story.trim().into(),
        supply: campaign.supply,
        levels,
        descent,
        registry_name: campaign.names.registry,
        prefix: campaign.names.prefix,
        networks: campaign
            .network
            .iter()
            .map(|(name, n)| (name.clone(), n.nft.clone(), n.registry.clone()))
            .collect(),
        nft: net.nft.clone(),
        registry: net.registry.clone(),
        server: campaign.server,
        gateway: campaign.gateway,
        font_sha256: Sha256::digest(
            fs::read(root.join("crates/nft").join(FONT)).map_err(|e| format!("the patch's font, {FONT}: {e}"))?,
        )
        .into(),
        crews: [g, c],
    })
}

/// The campaign's art as canonical JSON: the manifest whose hash the NFT
/// contract stores.
pub fn manifest(folder: &Folder) -> String {
    let q = |s: &str| format!("\"{}\"", s.replace('\\', "\\\\").replace('"', "\\\""));
    let opt = |o: &Opt| {
        let files: Vec<String> = o
            .files
            .iter()
            .map(|f| {
                let hex: String = f.sha256.iter().map(|b| format!("{b:02x}")).collect();
                format!(
                    "{{\"level\":{},\"path\":{},\"sha256\":\"{hex}\",\"size\":{}}}",
                    f.level,
                    q(&f.path),
                    f.size
                )
            })
            .collect();
        format!(
            "{{\"name\":{},\"weight\":{},\"level\":{},\"tier\":{},\"files\":[{}]}}",
            q(&o.name),
            o.weight,
            o.level,
            o.tier,
            files.join(",")
        )
    };
    let crews: Vec<String> = ["G", "C"]
        .iter()
        .zip(&folder.crews)
        .map(|(kind, c)| {
            let background: Vec<String> = c
                .background
                .iter()
                .map(|(l, cs)| format!("[{l},[{}]]", cs.iter().map(|c| q(c)).collect::<Vec<_>>().join(",")))
                .collect();
            let traits: Vec<String> = c
                .traits
                .iter()
                .map(|t| {
                    let overrides: Vec<String> = t.overrides.iter().map(|(l, v)| format!("[{l},{}]", q(v))).collect();
                    format!(
                        "{{\"name\":{},\"options\":[{}],\"from_level\":[{}]}}",
                        q(&t.name),
                        t.options.iter().map(opt).collect::<Vec<_>>().join(","),
                        overrides.join(",")
                    )
                })
                .collect();
            let slots: Vec<String> = c
                .slots
                .iter()
                .map(|s| {
                    format!(
                        "{{\"name\":{},\"order\":{},\"follows\":{},\"from_level\":{},\"none\":{},\"options\":[{}]}}",
                        q(&s.name),
                        s.order,
                        s.follows.as_deref().map_or("null".into(), q),
                        s.from_level,
                        s.none,
                        s.options.iter().map(opt).collect::<Vec<_>>().join(",")
                    )
                })
                .collect();
            let ([x, y, r], order) = c.patch;
            format!(
                "{{\"kind\":\"{kind}\",\"crew\":{},\"name\":{},\"patch\":{{\"at\":[{x},{y},{r}],\"order\":{order}}},\"background\":[{}],\"traits\":[{}],\"slots\":[{}]}}",
                q(&c.id),
                q(&c.name),
                background.join(","),
                traits.join(","),
                slots.join(",")
            )
        })
        .collect();
    let levels: Vec<String> = folder.levels.iter().map(|(n, f)| format!("[{},{f}]", q(n))).collect();
    let font: String = folder.font_sha256.iter().map(|b| format!("{b:02x}")).collect();
    let threads: Vec<String> = THREADS.iter().map(|t| q(t)).collect();
    let render = format!(
        "{{\"version\":{RENDER},\"size\":{SIZE},\"frame\":{FRAME},\"cloth\":{},\"threads\":[{}],\"font\":\"{font}\"}}",
        q(CLOTH),
        threads.join(",")
    );
    format!(
        "{{\"draw\":{DRAW},\"render\":{render},\"campaign\":{},\"supply\":{},\"levels\":[{}],\"crews\":[{}]}}",
        q(&folder.name),
        folder.supply,
        levels.join(","),
        crews.join(",")
    )
}

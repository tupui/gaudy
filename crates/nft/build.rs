//! Compiles the running campaign into `nft::CAMPAIGN`: config/gaudy.toml's
//! `[campaign] active` names its folder in campaigns/, which folder.rs reads
//! and checks. Without that line, `CAMPAIGN` is `None`: plain addresses.
//! `GAUDY_NETWORK` (testnet unless set) picks the campaign's contracts; on a
//! network it has none on, no campaign runs.
// The build reads the folder; the crate it builds does no I/O.
#![allow(clippy::disallowed_methods)]

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::{Path, PathBuf};

#[path = "folder.rs"]
mod folder;

fn fail(message: impl AsRef<str>) -> ! {
    panic!("campaign: {}", message.as_ref())
}

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").expect("cargo sets it"));
    let root = manifest_dir.join("../..");
    let config_path = root.join("config/gaudy.toml");
    println!("cargo:rerun-if-changed={}", config_path.display());
    println!("cargo:rerun-if-changed=folder.rs");
    println!("cargo:rerun-if-env-changed=GAUDY_NETWORK");
    println!("cargo:rerun-if-env-changed=GAUDY_CAMPAIGN_SERVER");
    println!("cargo:rerun-if-env-changed=GAUDY_CAMPAIGN");
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets it")).join("campaign.rs");

    let config: toml::Table = toml::from_str(&fs::read_to_string(&config_path).unwrap_or_else(|e| fail(e.to_string())))
        .unwrap_or_else(|e| fail(format!("config/gaudy.toml: {e}")));
    let active = config
        .get("campaign")
        .and_then(|c| c.get("active"))
        .and_then(|a| a.as_str());
    // GAUDY_CAMPAIGN=off builds without a campaign whatever the config runs: what
    // the e2e stories of a plain sale run on testnet.
    let off = env::var("GAUDY_CAMPAIGN").is_ok_and(|v| v == "off");
    let Some(active) = active.filter(|_| !off) else {
        return no_campaign(&out, "No campaign runs.", "None");
    };
    let network = env::var("GAUDY_NETWORK")
        .ok()
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "testnet".into());
    let dir = root.join("campaigns").join(active);
    println!("cargo:rerun-if-changed={}", dir.join("campaign.toml").display());
    // A campaign runs only on the networks it has contracts on: a build for
    // another sells plain addresses.
    let settings: toml::Table = toml::from_str(
        &fs::read_to_string(dir.join("campaign.toml"))
            .unwrap_or_else(|e| fail(format!("campaigns/{active}/campaign.toml: {e}"))),
    )
    .unwrap_or_else(|e| fail(format!("campaigns/{active}/campaign.toml: {e}")));
    if settings.get("network").and_then(|n| n.get(&network)).is_none() {
        return no_campaign(
            &out,
            &format!("No campaign runs: `{active}` has no contracts on {network}."),
            &landing(&settings, false),
        );
    }
    println!("cargo:rerun-if-changed={}", dir.join("art").display());
    let deny_path = root.join("campaigns/deny.txt");
    println!("cargo:rerun-if-changed={}", deny_path.display());
    let deny: Vec<String> = fs::read_to_string(&deny_path)
        .unwrap_or_else(|e| fail(format!("campaigns/deny.txt: {e}")))
        .lines()
        .map(|l| l.trim().to_ascii_lowercase())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    let mut campaign =
        folder::read(&root, active, &network, &deny).unwrap_or_else(|e| fail(format!("campaigns/{active}/{e}")));
    // Local work points the page at the server on this machine
    // (GAUDY_CAMPAIGN_SERVER=http://localhost:8645); the manifest does not hold it.
    if let Some(server) = env::var("GAUDY_CAMPAIGN_SERVER").ok().filter(|s| !s.is_empty()) {
        campaign.server = server;
    }
    println!("cargo:rerun-if-changed={}", root.join("crates/nft/fonts").display());
    let manifest = folder::manifest(&campaign);
    let hash: [u8; 32] = <sha2::Sha256 as sha2::Digest>::digest(manifest.as_bytes()).into();

    let mut rs = format!(
        "/// The campaign's landing.\npub static LANDING: Option<&Landing> = {};\n",
        landing(&settings, true)
    );
    let opts = |options: &[folder::Opt]| {
        let mut s = String::from("&[");
        for o in options {
            let files: Vec<String> = o
                .files
                .iter()
                .map(|f| format!("File {{ level: {}, path: {:?} }}", f.level, f.path))
                .collect();
            let _ = write!(
                s,
                "Opt {{ name: {:?}, weight: {}, level: {}, tier: {}, files: &[{}] }},",
                o.name,
                o.weight,
                o.level,
                o.tier,
                files.join(", ")
            );
        }
        s.push(']');
        s
    };
    let crews: Vec<String> = campaign
        .crews
        .iter()
        .map(|c| {
            let background: Vec<String> = c.background.iter().map(|(l, cs)| format!("({l}, &{cs:?})")).collect();
            let traits: Vec<String> = c
                .traits
                .iter()
                .map(|t| format!("Trait {{ name: {:?}, options: {}, overrides: &{:?} }}", t.name, opts(&t.options), t.overrides))
                .collect();
            let slots: Vec<String> = c
                .slots
                .iter()
                .map(|s| {
                    format!(
                        "Slot {{ name: {:?}, order: {}, follows: {:?}, from_level: {}, none: {}, options: {} }}",
                        s.name,
                        s.order,
                        s.follows,
                        s.from_level,
                        s.none,
                        opts(&s.options)
                    )
                })
                .collect();
            let ([x, y, r], order) = c.patch;
            format!(
                "Crew {{ id: {:?}, name: {:?}, lore: {:?}, patch: ([{x}, {y}, {r}], {order}), background: &[{}], traits: &[{}], slots: &[{}] }}",
                c.id,
                c.name,
                c.lore,
                background.join(", "),
                traits.join(", "),
                slots.join(", ")
            )
        })
        .collect();
    let descent: Vec<String> = campaign
        .descent
        .iter()
        .map(|s| {
            format!(
                "Stop {{ at: {}, kind: {:?}, name: {:?}, text: {:?}, slot: {:?}, piece: {:?}, level: {}, tier: {} }}",
                s.at, s.kind, s.name, s.text, s.slot, s.piece, s.level, s.tier
            )
        })
        .collect();
    let levels: Vec<String> = campaign.levels.iter().map(|(n, f)| format!("({n:?}, {f})")).collect();
    let _ = writeln!(
        rs,
        "/// The running campaign, `{active}`, on {network}.\npub static CAMPAIGN: Option<&Campaign> = Some(&Campaign {{\n    \
         name: {:?},\n    end: {:?},\n    story: {:?},\n    supply: {},\n    levels: &[{}],\n    descent: &[{}],\n    \
         registry_name: {:?},\n    prefix: {:?},\n    nft: {:?},\n    registry: {:?},\n    server: {:?},\n    gateway: {:?},\n    crews: [{}],\n    manifest: {:?},\n    \
         manifest_hash: {:?},\n}});",
        campaign.name,
        campaign.end,
        campaign.story,
        campaign.supply,
        levels.join(", "),
        descent.join(", "),
        campaign.registry_name,
        campaign.prefix,
        campaign.nft,
        campaign.registry,
        campaign.server,
        campaign.gateway,
        crews.join(",\n        "),
        manifest,
        hash,
    );
    // The worker's build (feature `art`) serves every network the campaign runs
    // on, and carries every layer and the font, to render a token without
    // asking anyone for them.
    if env::var_os("CARGO_FEATURE_ART").is_some() {
        let _ = writeln!(
            rs,
            "/// Every network the campaign runs on: its name, NFT contract and registry.\npub static NETWORKS: &[(&str, &str, &str)] = &{:?};",
            campaign.networks
        );
        let mut files: Vec<&str> = Vec::new();
        for crew in &campaign.crews {
            let options = crew
                .traits
                .iter()
                .flat_map(|t| &t.options)
                .chain(crew.slots.iter().flat_map(|s| &s.options));
            files.extend(options.flat_map(|o| o.files.iter().map(|f| f.path.as_str())));
        }
        files.sort_unstable();
        files.dedup();
        let _ = writeln!(
            rs,
            "/// Every layer of the art, by its path in the manifest.\npub static ART: &[(&str, &[u8])] = &["
        );
        for f in files {
            let _ = writeln!(
                rs,
                "    ({f:?}, include_bytes!({:?})),",
                dir.join(f).display().to_string()
            );
        }
        let _ = writeln!(
            rs,
            "];\n/// The patch's font.\npub static FONT_TTF: &[u8] = include_bytes!({:?});",
            root.join("crates/nft").join(folder::FONT).display().to_string()
        );
    }
    fs::write(out, rs).expect("OUT_DIR is writable");
}

/// No campaign, and no art for the builds that carry it.
fn no_campaign(out: &Path, why: &str, landing: &str) {
    let mut rs = format!(
        "/// {why}\npub static CAMPAIGN: Option<&Campaign> = None;\n/// The page's landing.\npub static LANDING: Option<&Landing> = {landing};\n"
    );
    if env::var_os("CARGO_FEATURE_ART").is_some() {
        rs += "pub static NETWORKS: &[(&str, &str, &str)] = &[];\npub static ART: &[(&str, &[u8])] = &[];\npub static FONT_TTF: &[u8] = &[];\n";
    }
    fs::write(out, rs).expect("OUT_DIR is writable");
}

/// The campaign's landing as source: every network opens on it, also one the
/// campaign does not run on yet, which gets the line `soon` alone.
fn landing(settings: &toml::Table, runs: bool) -> String {
    let text = |key: &str| {
        settings
            .get(key)
            .and_then(|v| v.as_str())
            .unwrap_or_else(|| fail(format!("campaign.toml: no `{key}`")))
    };
    let levels: Vec<&str> = settings
        .get("levels")
        .and_then(|l| l.as_array())
        .into_iter()
        .flatten()
        .filter_map(|l| l.get("name").and_then(|n| n.as_str()))
        .collect();
    let (title, pitch, line) = if runs {
        (text("title"), text("pitch"), text("line"))
    } else {
        ("", "", text("soon"))
    };
    format!("Some(&Landing {{ title: {title:?}, pitch: {pitch:?}, line: {line:?}, levels: &{levels:?} }})")
}

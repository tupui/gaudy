//! Compiles the running campaign into `nft::CAMPAIGN`: config/gaudy.toml's
//! `[campaign] active` names its folder in campaigns/, which folder.rs reads
//! and checks. Without that line, `CAMPAIGN` is `None`: today's Gaudy.
//! `GAUDY_NETWORK` (testnet unless set) picks the campaign's contracts.
// The build reads the folder; the crate it builds does no I/O.
#![allow(clippy::disallowed_methods)]

use std::env;
use std::fmt::Write as _;
use std::fs;
use std::path::PathBuf;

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
    let out = PathBuf::from(env::var("OUT_DIR").expect("cargo sets it")).join("campaign.rs");

    let config: toml::Table = toml::from_str(&fs::read_to_string(&config_path).unwrap_or_else(|e| fail(e.to_string())))
        .unwrap_or_else(|e| fail(format!("config/gaudy.toml: {e}")));
    let active = config
        .get("campaign")
        .and_then(|c| c.get("active"))
        .and_then(|a| a.as_str());
    let Some(active) = active else {
        fs::write(
            out,
            "/// No campaign runs.\npub static CAMPAIGN: Option<&Campaign> = None;\n",
        )
        .expect("OUT_DIR is writable");
        return;
    };
    let network = env::var("GAUDY_NETWORK")
        .ok()
        .filter(|n| !n.is_empty())
        .unwrap_or_else(|| "testnet".into());
    let dir = root.join("campaigns").join(active);
    println!("cargo:rerun-if-changed={}", dir.join("campaign.toml").display());
    println!("cargo:rerun-if-changed={}", dir.join("art").display());
    let deny_path = root.join("campaigns/deny.txt");
    println!("cargo:rerun-if-changed={}", deny_path.display());
    let deny: Vec<String> = fs::read_to_string(&deny_path)
        .unwrap_or_else(|e| fail(format!("campaigns/deny.txt: {e}")))
        .lines()
        .map(|l| l.trim().to_ascii_lowercase())
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .collect();
    let campaign =
        folder::read(&root, active, &network, &deny).unwrap_or_else(|e| fail(format!("campaigns/{active}/{e}")));
    let manifest = folder::manifest(&campaign);
    let hash: [u8; 32] = <sha2::Sha256 as sha2::Digest>::digest(manifest.as_bytes()).into();

    let mut rs = String::new();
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
                "Crew {{ id: {:?}, name: {:?}, patch: ([{x}, {y}, {r}], {order}), background: &[{}], traits: &[{}], slots: &[{}] }}",
                c.id,
                c.name,
                background.join(", "),
                traits.join(", "),
                slots.join(", ")
            )
        })
        .collect();
    let levels: Vec<String> = campaign.levels.iter().map(|(n, f)| format!("({n:?}, {f})")).collect();
    let _ = writeln!(
        rs,
        "/// The running campaign, `{active}`, on {network}.\npub static CAMPAIGN: Option<&Campaign> = Some(&Campaign {{\n    \
         name: {:?},\n    line: {:?},\n    end: {:?},\n    lore: &{:?},\n    supply: {},\n    levels: &[{}],\n    \
         registry_name: {:?},\n    prefix: {:?},\n    nft: {:?},\n    registry: {:?},\n    server: {:?},\n    crews: [{}],\n    manifest: {:?},\n    \
         manifest_hash: {:?},\n}});",
        campaign.name,
        campaign.line,
        campaign.end,
        campaign.lore,
        campaign.supply,
        levels.join(", "),
        campaign.registry_name,
        campaign.prefix,
        campaign.nft,
        campaign.registry,
        campaign.server,
        crews.join(",\n        "),
        manifest,
        hash,
    );
    fs::write(out, rs).expect("OUT_DIR is writable");
}

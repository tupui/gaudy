//! The campaign's build refuses a folder whose art is broken, rather than
//! ship a token that cannot be drawn or that borrows another collection's
//! names: a missing file, layers of different sizes, a denied name. Each
//! story breaks a copy of the running campaign, which itself passes.
#![allow(clippy::disallowed_methods)]

use std::fs;
use std::path::{Path, PathBuf};

#[path = "../folder.rs"]
#[allow(dead_code)]
mod folder;

const CAMPAIGN: &str = "dripped";

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn deny() -> Vec<String> {
    fs::read_to_string(root().join("campaigns/deny.txt"))
        .unwrap()
        .lines()
        .map(|l| l.trim().to_ascii_lowercase())
        .filter(|l| !l.is_empty())
        .collect()
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        let target = to.join(entry.file_name());
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &target);
        } else {
            fs::copy(entry.path(), target).unwrap();
        }
    }
}

/// A copy of the running campaign's art and settings under a root of its
/// own, for `story` to break.
fn copy_of(story: &str) -> PathBuf {
    let root = std::env::temp_dir().join(format!("gaudy-campaign-{}-{story}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    let (from, to) = (
        self::root().join("campaigns").join(CAMPAIGN),
        root.join("campaigns").join(CAMPAIGN),
    );
    copy(&from.join("art"), &to.join("art"));
    fs::copy(from.join("campaign.toml"), to.join("campaign.toml")).unwrap();
    // The patch's font, whose hash the manifest holds.
    copy(&self::root().join("crates/nft/fonts"), &root.join("crates/nft/fonts"));
    root
}

fn read(root: &Path) -> Result<(), String> {
    folder::read(root, CAMPAIGN, "testnet", &deny()).map(drop)
}

#[test]
fn the_running_campaign_passes() {
    read(&copy_of("passes")).unwrap();
}

#[test]
fn a_collar_missing_for_an_outfit_is_refused() {
    let root = copy_of("missing");
    fs::remove_file(root.join("campaigns/dripped/art/ibex/50-collar/rope.webp")).unwrap();
    let error = read(&root).unwrap_err();
    assert!(error.contains("collar") && error.contains("rope"), "{error}");
}

#[test]
fn a_layer_of_another_size_is_refused() {
    let root = copy_of("size");
    // A lossless WebP header of 64×64.
    let mut small = b"RIFF\0\0\0\0WEBPVP8L\0\0\0\0\x2f".to_vec();
    small.extend_from_slice(&(63u32 | 63 << 14).to_le_bytes());
    small.resize(40, 0);
    fs::write(root.join("campaigns/dripped/art/ibex/70-headwear/cap.webp"), small).unwrap();
    let error = read(&root).unwrap_err();
    assert!(error.contains("cap.webp") && error.contains("64×64"), "{error}");
}

#[test]
fn a_name_on_the_deny_list_is_refused() {
    let root = copy_of("deny");
    let hats = root.join("campaigns/dripped/art/ibex/70-headwear");
    fs::copy(hats.join("felt.webp"), hats.join("bored-cap.webp")).unwrap();
    let error = read(&root).unwrap_err();
    assert!(error.contains("bored-cap") && error.contains("bored"), "{error}");
}

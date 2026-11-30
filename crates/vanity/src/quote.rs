//! Where a typed word can go in an address, and what each placement costs.
//!
//! A placement is priced by [`Target::appraise`] on an address that shows the
//! placement and nothing else, the same code that prices a find. A find shows
//! at least what was hunted, so it never costs less than its quote.

use thiserror::Error;

use crate::grind::Target;
use crate::layout::{ANY, Kind, LEN, Pattern, PatternError};
use crate::site;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Placement {
    pub prefix: String,
    pub suffix: String,
    /// Where the typed word starts in the address.
    pub from: usize,
    /// Character 1 was picked, not typed: the word doesn't start with A–D,
    /// so it can only sit on top behind one of them.
    pub picked: bool,
    /// Expected tries are `2^bits`.
    pub bits: u32,
    /// Stroops.
    pub price: i64,
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum QuoteError {
    #[error(transparent)]
    Pattern(#[from] PatternError),
    #[error("not for sale")]
    Denied,
}

/// Every placement of `word` in an address of `kind`, priced by `target`.
///
/// A word typed with its kind letter and character 1 (`GDEGEN`, `G?MOON`) is
/// one prefix, as typed. Any other word can go on top (behind `second`, one of
/// A–D, when it doesn't start with one), at character 2, or at the end. Too
/// long placements are left out.
pub fn quote(target: &Target, kind: Kind, word: &str, second: u8) -> Result<Vec<Placement>, QuoteError> {
    let word = word.trim().to_ascii_uppercase();
    if site::denied(&word) {
        return Err(QuoteError::Denied);
    }
    let k = kind.letter() as char;
    let typed_prefix = word.len() >= 2 && word.as_bytes()[0] == kind.letter() && b"ABCD?".contains(&word.as_bytes()[1]);
    let candidates: Vec<(String, String, usize, bool)> = if typed_prefix {
        vec![(word.clone(), String::new(), 2, false)]
    } else {
        let starts_low = word.as_bytes().first().is_some_and(|c| (b'A'..=b'D').contains(c));
        let top = if starts_low {
            (format!("{k}{word}"), String::new(), 1, false)
        } else {
            (format!("{k}{}{word}", second as char), String::new(), 1, true)
        };
        vec![
            top,
            (format!("{k}?{word}"), String::new(), 2, false),
            (String::new(), word.clone(), 0, false),
        ]
    };

    let mut placements = Vec::new();
    for (prefix, suffix, from, picked) in candidates {
        let pattern = match Pattern::new(kind, &prefix, &suffix) {
            Ok(pattern) => pattern,
            Err(PatternError::TooLong) => continue,
            Err(e) => return Err(e.into()),
        };
        let appraisal = target
            .appraise(&sample(kind, &pattern), Some(&pattern))
            .ok_or(QuoteError::Denied)?;
        placements.push(Placement {
            prefix,
            suffix,
            from,
            picked,
            bits: pattern.bits(),
            price: appraisal.price,
        });
    }
    Ok(placements)
}

/// An address showing `pattern` and nothing else: the rest is `0`, which is
/// outside the alphabet, so no listed word can sit there.
fn sample(kind: Kind, pattern: &Pattern) -> [u8; LEN] {
    let mut address = [b'0'; LEN];
    address[0] = kind.letter();
    for (i, c) in pattern.prefix().bytes().enumerate().filter(|(_, c)| *c != ANY) {
        address[i] = c;
    }
    let suffix = pattern.suffix().as_bytes();
    for (i, &c) in suffix.iter().enumerate().filter(|(_, c)| **c != ANY) {
        address[LEN - suffix.len() + i] = c;
    }
    address
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::amount::XLM;
    use crate::grind::Matcher;
    use crate::layout::{ALPHABET, encode};
    use crate::words::{Grade, Tier, WordIndex};

    /// A real address of `kind` showing `text` from character `at`, the rest
    /// fixed noise: the bits are set in the payload, so the checksum is real.
    fn address_with(kind: Kind, at: usize, text: &str) -> [u8; LEN] {
        let mut raw = [0x5au8; 35];
        raw[0] = kind.version();
        for (k, ch) in text.bytes().enumerate() {
            let value = ALPHABET.iter().position(|&a| a == ch).unwrap();
            for bit in 0..5 {
                let pos = 5 * (at + k) + bit;
                let mask = 0x80u8 >> (pos % 8);
                if value >> (4 - bit) & 1 == 1 {
                    raw[pos / 8] |= mask;
                } else {
                    raw[pos / 8] &= !mask;
                }
            }
        }
        encode(kind, &raw[1..33].try_into().unwrap())
    }

    fn listing(words: &[(&'static str, Tier)]) -> Target {
        let words = words.iter().map(|(w, t)| (*w, Grade::Word(*t)));
        Target {
            words: Some(WordIndex::new(Kind::Account, words, false, site::FEED.bars)),
            ..Default::default()
        }
    }

    #[test]
    fn a_quote_prices_like_a_find() {
        let target = listing(&[
            ("DEGEN", Tier::Legendary),
            ("ROCKET", Tier::Cool),
            ("OCEAN", Tier::Plain),
        ]);
        for (word, second) in [
            ("degen", b'A'),
            ("rocket", b'B'),
            ("ocean", b'D'),
            ("zzqx", b'C'),
            ("GD?GEN", b'A'),
        ] {
            for placement in quote(&target, Kind::Account, word, second).unwrap() {
                if placement.prefix.is_empty() {
                    continue; // a suffix sits on the checksum; it cannot be laid out by hand
                }
                let shown = placement.prefix.replace('?', "B");
                let address = address_with(Kind::Account, 1, &shown[1..]);
                let pattern = Pattern::new(Kind::Account, &placement.prefix, "").unwrap();
                let hunting = Target {
                    hunts: vec![(1, pattern)],
                    ..listing(&[
                        ("DEGEN", Tier::Legendary),
                        ("ROCKET", Tier::Cool),
                        ("OCEAN", Tier::Plain),
                    ])
                };
                let found = hunting.check(&address).expect("the hunt matches");
                assert_eq!(found.price, placement.price, "{word} as {}", placement.prefix);
            }
        }
        // The prices themselves: DEGEN legendary 5 letters from the top is 24 XLM.
        let degen = quote(&target, Kind::Account, "degen", b'A').unwrap();
        assert_eq!(degen[0].price, 24 * XLM);
        assert_eq!(degen[1].price, 12 * XLM);
        assert_eq!(degen[2].price, 12 * XLM);
    }

    #[test]
    fn a_hunt_never_lowers_a_price() {
        // Hunting GA (one letter) and finding GALPHA… sells ALPHA, a legendary
        // word from the top, at its own price.
        let hunting = Target {
            hunts: vec![(7, Pattern::new(Kind::Account, "GA", "").unwrap())],
            ..listing(&[("ALPHA", Tier::Legendary)])
        };
        let found = hunting.check(&address_with(Kind::Account, 1, "ALPHA")).unwrap();
        assert_eq!(found.hunt, Some(7));
        assert_eq!(found.price, 24 * XLM);
        assert!(found.spans.iter().any(|s| s.word == "ALPHA"));
        // A find with nothing else to show costs the hunt.
        let found = hunting.check(&address_with(Kind::Account, 1, "AZZZZ")).unwrap();
        assert_eq!(found.price, 4 * XLM);
    }

    #[test]
    fn denied_words_never_sell() {
        let target = listing(&[("MOON", Tier::Legendary)]);
        assert_eq!(quote(&target, Kind::Account, "elon", b'A'), Err(QuoteError::Denied));
        assert_eq!(
            quote(&target, Kind::Account, "moonbinance", b'A'),
            Err(QuoteError::Denied)
        );
        // A find showing a denied word is never reported, even for a hunt.
        let mut words: Vec<(&'static str, Grade)> = vec![("MOON", Grade::Word(Tier::Legendary))];
        words.extend(site::DENY.lines().map(|w| (w, Grade::Denied)));
        let hunting = Target {
            words: Some(WordIndex::new(Kind::Account, words, false, site::FEED.bars)),
            hunts: vec![(1, Pattern::new(Kind::Account, "GB", "").unwrap())],
            ..Default::default()
        };
        assert!(hunting.check(&address_with(Kind::Account, 1, "BELON")).is_none());
        assert!(hunting.check(&address_with(Kind::Account, 1, "BMOON")).is_some());
        // A `?` cannot spell one either: the address the hunt shows is checked too.
        let wildcard = Target {
            hunts: vec![(1, Pattern::new(Kind::Account, "GBEL?N", "").unwrap())],
            ..Default::default()
        };
        assert!(wildcard.check(&address_with(Kind::Account, 1, "BELON")).is_none());
        assert!(wildcard.check(&address_with(Kind::Account, 1, "BELAN")).is_some());
    }
}

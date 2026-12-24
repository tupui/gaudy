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
/// A word can go on top (behind `second`, one of A–D, when it doesn't start
/// with one), at character 2, or at the end. One that starts as an address of
/// `kind` does (`CAMO` on a `C`, `GDEGEN` on a `G`) can also be the address's
/// own first letters, which is less work. With a wildcard there
/// (`G?MOON`), it is that prefix alone, as typed. The letters in front can
/// spell a denied word with it, as A does with QUANTUM: on top, it then goes
/// behind the next of A–D that doesn't. Placements that are too long, or
/// denied behind any letter, are left out.
pub fn quote(target: &Target, kind: Kind, word: &str, second: u8) -> Result<Vec<Placement>, QuoteError> {
    let word = word.trim().to_ascii_uppercase();
    if site::denied(&word) {
        return Err(QuoteError::Denied);
    }
    let k = kind.letter() as char;
    let first = word.len() >= 2 && word.as_bytes()[0] == kind.letter() && b"ABCD?".contains(&word.as_bytes()[1]);
    let mut candidates: Vec<(String, String, usize, bool)> = Vec::new();
    if first {
        candidates.push((word.clone(), String::new(), 0, false));
    }
    if !(first && word.as_bytes()[1] == ANY) {
        let starts_low = word.as_bytes().first().is_some_and(|c| (b'A'..=b'D').contains(c));
        let tops = if starts_low {
            vec![format!("{k}{word}")]
        } else {
            let seconds = (second..=b'D').chain(b'A'..second);
            seconds.map(|c| format!("{k}{}{word}", c as char)).collect()
        };
        let top = tops.into_iter().find(|prefix| !site::denied(prefix));
        candidates.extend(top.map(|prefix| (prefix, String::new(), 1, !starts_low)));
        candidates.push((format!("{k}?{word}"), String::new(), 2, false));
        candidates.push((String::new(), word.clone(), 0, false));
    }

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
pub(crate) fn sample(kind: Kind, pattern: &Pattern) -> [u8; LEN] {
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
pub(crate) mod tests {
    use super::*;
    use crate::amount::XLM;
    use crate::layout::{ALPHABET, encode};
    use crate::words::{Grade, Tier, WordIndex};

    /// A real address of `kind` showing `text` from character `at`, the rest
    /// fixed noise: the bits are set in the payload, so the checksum is real.
    pub(crate) fn address_with(kind: Kind, at: usize, text: &str) -> [u8; LEN] {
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

    pub(crate) fn listing(words: &[(&'static str, Tier)]) -> Target {
        let words = words.iter().map(|(w, t)| (*w, Grade::Word(*t)));
        Target {
            words: Some(WordIndex::new(Kind::Account, words, false, site::FEED.bars)),
            ..Default::default()
        }
    }

    /// A word costs the same on a `G` and a `C`, whatever letter it starts
    /// with: one that starts as the kind's addresses do is only offered one more
    /// way, as their first letters.
    #[test]
    fn both_kinds_offer_a_word_alike() {
        let target = Target::default();
        let offers = |kind, word| {
            let placed = quote(&target, kind, word, b'A').unwrap();
            placed
                .into_iter()
                .map(|p| (format!("{}…{}", p.prefix, p.suffix), p.price / XLM))
                .collect::<Vec<_>>()
        };
        let own = |text: &str, price| (text.to_string(), price);
        let on_g = [own("GCAMO2…", 8), own("G?CAMO2…", 4), own("…CAMO2", 4)];
        let on_c = [own("CCAMO2…", 8), own("C?CAMO2…", 4), own("…CAMO2", 4)];
        assert_eq!(offers(Kind::Account, "camo2"), on_g);
        assert_eq!(
            offers(Kind::Contract, "camo2"),
            [&[own("CAMO2…", 4)], &on_c[..]].concat()
        );
        // A wildcard after the kind letter is the prefix, as typed.
        assert_eq!(offers(Kind::Contract, "c?camo2"), [own("C?CAMO2…", 4)]);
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
        // So does a word at the end, whatever a `?` or a letter in front of it hides.
        let target = listing(&[("DEGEN", Tier::Legendary)]);
        for word in ["degen", "?degen", "xdegen", "??degen"] {
            let at_end = quote(&target, Kind::Account, word, b'A').unwrap().pop().unwrap();
            assert_eq!((at_end.prefix.as_str(), at_end.price), ("", 12 * XLM), "{word}");
        }
        let hunt = |suffix| Pattern::new(Kind::Account, "", suffix).unwrap();
        let shows_degen = sample(Kind::Account, &hunt("DEGEN"));
        let found = target.appraise(&shows_degen, Some(&hunt("D?GEN"))).unwrap();
        assert_eq!(found.price, 12 * XLM);
        // A find with nothing else to show costs the hunt.
        let found = hunting.check(&address_with(Kind::Account, 1, "AZZZZ")).unwrap();
        assert_eq!(found.price, 4 * XLM);
    }

    #[test]
    fn denied_words_never_sell() {
        let target = listing(&[("MOON", Tier::Legendary)]);
        assert_eq!(quote(&target, Kind::Account, "elon", b'A'), Err(QuoteError::Denied));
        // A letter in front spells one (AQUA): the next letter, and the rest as usual.
        for (second, top) in [(b'A', "GBQUANTUM"), (b'C', "GCQUANTUM")] {
            let offered = quote(&target, Kind::Account, "quantum", second).unwrap();
            let shown: Vec<&str> = offered.iter().map(|p| p.prefix.as_str()).collect();
            assert_eq!(shown, [top, "G?QUANTUM", ""]);
        }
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

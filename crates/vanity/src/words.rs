//! Which addresses look like words, and what each word is.
//!
//! A word can sit right after the version letter (`GALAXY…`, second letter
//! A–D), at character 1 (`GDEGEN…`), at character 2 (`GAMOON…`) or at the
//! end. The kernels only ask [`WordIndex::head`], a probe of two 2²⁰-bit
//! bitmaps of the first four characters at 1 and 2, or for suffix words
//! [`WordIndex::tail`], a bitmap of the last four. [`WordIndex::find`] runs on
//! the few candidates that pass.
//!
//! Every listed word has a [`Grade`]: a [`Tier`] to price it by, or denied.
//! A denied word is never sold, hunted or shown, whatever else the address
//! shows.

use std::collections::HashMap;

use crate::layout::{ALPHABET, ANY, Kind, LEN, Pattern, key4};

/// Bundled list for the server, which reads it until it is retired.
pub const DEGEN: &str = include_str!("../../../words/degen.txt");

/// How much a listed word is worth, lowest first.
#[derive(Clone, Copy, Debug, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Tier {
    /// Ordinary words (the EFF list), and any custom string.
    Plain,
    Cool,
    Legendary,
}

impl Tier {
    pub const ALL: [Tier; 3] = [Tier::Plain, Tier::Cool, Tier::Legendary];
}

/// What a listed word is.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Grade {
    Word(Tier),
    /// Never sold, hunted or shown.
    Denied,
}

impl Grade {
    /// When a word is listed twice, the higher rank wins: denied over every
    /// tier, then the higher tier.
    fn rank(self) -> u8 {
        match self {
            Grade::Word(tier) => tier as u8,
            Grade::Denied => u8::MAX,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordSpan {
    pub start: usize,
    pub len: usize,
    pub word: String,
    /// Bits the span fixes: the expected tries to find it are `2^bits`.
    pub bits: u32,
    pub grade: Grade,
}

struct Entry {
    start: usize,
    word: String,
    bits: u32,
    grade: Grade,
}

pub struct WordIndex {
    heads: [Vec<u64>; 2],
    at: [HashMap<Vec<u8>, Entry>; 2],
    tails: Vec<u64>,
    suffix: HashMap<Vec<u8>, (String, Grade)>,
    /// Every listed word, for hunts ([`WordIndex::grade_of`]).
    listed: HashMap<Vec<u8>, Grade>,
    max_len: usize,
    use_suffix: bool,
}

const KEY_BITS: usize = 20;

fn bitmap() -> Vec<u64> {
    vec![0; (1 << KEY_BITS) / 64]
}

fn set(bitmap: &mut [u64], key: u32) {
    bitmap[key as usize >> 6] |= 1 << (key & 63);
}

#[inline(always)]
fn get(bitmap: &[u64], key: u32) -> bool {
    bitmap[key as usize >> 6] >> (key & 63) & 1 == 1
}

impl WordIndex {
    /// Index `words` of at least `min_len` letters for addresses of `kind`.
    /// `use_suffix` also looks at the end. For `C` the salt kernel filters
    /// suffixes with [`WordIndex::tail`]; the `G` kernels have no tail before
    /// encoding, so for them every candidate is checked in full.
    pub fn new<'a>(
        kind: Kind,
        words: impl IntoIterator<Item = (&'a str, Grade)>,
        min_len: usize,
        use_suffix: bool,
    ) -> Self {
        let mut index = Self {
            heads: [bitmap(), bitmap()],
            at: [HashMap::new(), HashMap::new()],
            tails: bitmap(),
            suffix: HashMap::new(),
            listed: HashMap::new(),
            max_len: 0,
            use_suffix,
        };
        let min_len = min_len.max(4);
        for (word, grade) in words {
            let word = word.trim().to_ascii_uppercase();
            let w = word.as_bytes();
            if w.len() < min_len || w.len() > 20 || !w.iter().all(|c| ALPHABET.contains(c)) {
                continue;
            }
            // Right after the letter: the address reads the whole word from 0.
            if w[0] == kind.letter() && matches!(w[1], b'A'..=b'D') && w.len() > 4 {
                let bits = 2 + 5 * (w.len() as u32 - 2);
                index.add(0, &w[1..], 0, &word, bits, grade);
            }
            if matches!(w[0], b'A'..=b'D') {
                index.add(0, w, 1, &word, 2 + 5 * (w.len() as u32 - 1), grade);
            }
            index.add(1, w, 2, &word, 5 * w.len() as u32, grade);
            if use_suffix {
                set(&mut index.tails, key4(&w[w.len() - 4..]).expect("alphabet"));
                match index.suffix.get(w) {
                    Some((_, old)) if old.rank() >= grade.rank() => {}
                    _ => {
                        index.suffix.insert(w.to_vec(), (word.clone(), grade));
                    }
                }
            }
            match index.listed.get(w) {
                Some(old) if old.rank() >= grade.rank() => {}
                _ => {
                    index.listed.insert(w.to_vec(), grade);
                }
            }
            index.max_len = index.max_len.max(w.len());
        }
        index
    }

    fn add(&mut self, slot: usize, text: &[u8], start: usize, word: &str, bits: u32, grade: Grade) {
        set(&mut self.heads[slot], key4(text).expect("alphabet"));
        match self.at[slot].get(text) {
            Some(old) if (old.grade.rank(), old.bits) >= (grade.rank(), bits) => {}
            _ => {
                let entry = Entry {
                    start,
                    word: word.to_string(),
                    bits,
                    grade,
                };
                self.at[slot].insert(text.to_vec(), entry);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.max_len == 0
    }

    /// Whether suffix words are indexed.
    pub fn use_suffix(&self) -> bool {
        self.use_suffix
    }

    /// `false` means no word can start an address with this head.
    #[inline(always)]
    pub fn head(&self, head: u64) -> bool {
        get(&self.heads[0], ((head >> 39) & 0xF_FFFF) as u32) || get(&self.heads[1], ((head >> 34) & 0xF_FFFF) as u32)
    }

    /// `false` means no suffix word can end an address with this tail
    /// ([`crate::layout::tail`]).
    #[inline(always)]
    pub fn tail(&self, tail: u32) -> bool {
        self.use_suffix && get(&self.tails, tail)
    }

    /// The highest grade among the listed words a hunt spells out: its whole
    /// prefix (`GALAXY`), its prefix from character 1 (`GDEGEN`) or 2
    /// (`G?MOON`, `GBROCKET`), or its suffix. A `G` index has no suffix
    /// words, so this is how a word hunted at the end gets its tier.
    pub fn grade_of(&self, pattern: &Pattern) -> Option<Grade> {
        let prefix = pattern.prefix().as_bytes();
        let texts = [
            prefix,
            prefix.get(1..).unwrap_or_default(),
            prefix.get(2..).unwrap_or_default(),
            pattern.suffix().as_bytes(),
        ];
        texts
            .into_iter()
            .filter(|text| !text.contains(&ANY))
            .filter_map(|text| self.listed.get(text).copied())
            .max_by_key(|grade| grade.rank())
    }

    /// Every listed word the address shows at characters 1 and 2, and at the
    /// end when suffix words are on. Longer words hold shorter ones (MOONBAG,
    /// MOON); each is reported, as each may be priced differently.
    pub fn find(&self, address: &[u8; LEN]) -> Vec<WordSpan> {
        let mut spans = Vec::new();
        for (slot, from) in [(0usize, 1usize), (1, 2)] {
            for len in 4..=self.max_len.min(LEN - from) {
                if let Some(e) = self.at[slot].get(&address[from..from + len]) {
                    spans.push(WordSpan {
                        start: e.start,
                        len: len + from - e.start,
                        word: e.word.clone(),
                        bits: e.bits,
                        grade: e.grade,
                    });
                }
            }
        }
        if self.use_suffix {
            for len in 4..=self.max_len {
                if let Some((word, grade)) = self.suffix.get(&address[LEN - len..]) {
                    spans.push(WordSpan {
                        start: LEN - len,
                        len,
                        word: word.clone(),
                        bits: 5 * len as u32,
                        grade: *grade,
                    });
                }
            }
        }
        spans
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::layout::{encode, head};

    const COOL: Grade = Grade::Word(Tier::Cool);

    fn cool<'a>(words: &[&'a str]) -> Vec<(&'a str, Grade)> {
        words.iter().map(|w| (*w, COOL)).collect()
    }

    fn with_text(kind: Kind, at: usize, text: &str) -> [u8; LEN] {
        let mut address = encode(kind, &[0u8; 32]);
        address[at..at + text.len()].copy_from_slice(text.as_bytes());
        address
    }

    #[test]
    fn finds_words_at_each_offset() {
        let index = WordIndex::new(Kind::Account, cool(&["galaxy", "degen", "moon", "pump"]), 4, true);
        let a = with_text(Kind::Account, 0, "GALAXY");
        let found = index.find(&a);
        assert!(found.iter().any(|s| s.word == "GALAXY" && (s.start, s.len) == (0, 6)));
        let b = with_text(Kind::Account, 1, "DEGEN");
        assert!(index.find(&b).iter().any(|s| s.word == "DEGEN"));
        let c = with_text(Kind::Account, 2, "MOON");
        assert!(index.find(&c).iter().any(|s| (s.start, s.bits) == (2, 20)));
        let mut d = encode(Kind::Account, &[0u8; 32]);
        d[LEN - 4..].copy_from_slice(b"PUMP");
        assert!(index.find(&d).iter().any(|s| s.word == "PUMP" && s.start == LEN - 4));
    }

    #[test]
    fn a_denied_listing_wins() {
        let words = [
            ("elon", Grade::Word(Tier::Legendary)),
            ("elon", Grade::Denied),
            ("moon", COOL),
        ];
        let index = WordIndex::new(Kind::Account, words, 4, false);
        let found = index.find(&with_text(Kind::Account, 2, "ELON"));
        assert!(found.iter().all(|s| s.grade == Grade::Denied));
    }

    /// A payload whose address shows `text` from character `at`.
    fn payload_with(kind: Kind, at: usize, text: &str, noise: u8) -> [u8; 32] {
        let mut raw = [noise; 35];
        raw[0] = kind.version();
        for (k, ch) in text.bytes().enumerate() {
            let value = ALPHABET.iter().position(|&a| a == ch).unwrap() as u32;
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
        raw[1..33].try_into().unwrap()
    }

    #[test]
    fn filters_never_miss_a_word() {
        let words = ["moon", "abba", "galaxy", "dead", "pump", "zzzz", "cobra"];
        let index = WordIndex::new(Kind::Account, cool(&words), 4, false);
        let cases = [
            (0, "GALAXY"),
            (1, "ABBA"),
            (1, "DEAD"),
            (2, "MOON"),
            (2, "PUMP"),
            (2, "ZZZZ"),
            (2, "COBRA"),
        ];
        for noise in [0x00, 0x5a, 0xff] {
            for (at, text) in cases {
                let text = if at == 0 { &text[1..] } else { text };
                let at = at.max(1);
                let payload = payload_with(Kind::Account, at, text, noise);
                let address = encode(Kind::Account, &payload);
                assert!(!index.find(&address).is_empty(), "{text} at {at}");
                assert!(index.head(head(Kind::Account, &payload)), "{text} at {at}");
            }
        }
        // Suffixes: an address ending in a word has that word's tail key
        // (layout tests that `tail` keys the last four characters).
        let index = WordIndex::new(Kind::Contract, cool(&["pump", "moonbag"]), 4, true);
        for word in [&b"PUMP"[..], b"NBAG"] {
            assert!(index.tail(key4(word).unwrap()));
        }
        assert!(!index.tail(key4(b"PUMA").unwrap()));
    }
}

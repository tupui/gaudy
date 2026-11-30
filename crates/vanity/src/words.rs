//! Which addresses look like words, and what each word is.
//!
//! A word can sit right after the version letter (`GALAXY…`, second letter
//! A–D), at character 1 (`GDEGEN…`), at character 2 (`GAMOON…`) or at the
//! end. The kernels only ask [`WordIndex::head`], a probe of two 2²⁰-bit
//! bitmaps of the first four characters at 1 and 2 and, for the few that
//! pass, of a third of their first five or six, hashed; or for suffix words
//! [`WordIndex::end`] and then [`WordIndex::tail`], bitmaps of the payload's
//! last 14 bits and of the last four characters. The bitmaps only hold
//! words long enough for their tier to show in the feed
//! ([`WordIndex::shows`]): a shorter one prices a find but never makes one.
//! [`WordIndex::find`] runs on the few candidates that pass, and sees every word.
//!
//! Every listed word has a [`Grade`]: a [`Tier`] to price it by, or denied.
//! A denied word is never sold, hunted or shown, whatever else the address
//! shows.

use std::collections::HashMap;

use crate::layout::{self, ANY, Kind, LEN, Pattern, key};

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
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Grade {
    Word(Tier),
    /// Never sold, hunted or shown.
    Denied,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordSpan {
    pub start: usize,
    pub len: usize,
    pub word: String,
    /// Bits the span fixes: the expected tries to find it are `2^bits`.
    pub bits: u32,
    pub tier: Tier,
}

/// The starts of an address of `kind` where `word` fits: 0, the version
/// letter being its first (a four-letter word would only fix three more), 1
/// and 2. It may also sit at the end.
pub fn starts(kind: Kind, word: &str) -> impl Iterator<Item = usize> {
    let low = |c: u8| matches!(c, b'A'..=b'D');
    let w = word.as_bytes();
    let fits = [w[0] == kind.letter() && low(w[1]) && w.len() > 4, low(w[0]), true];
    (0..3).filter(move |&start| fits[start])
}

/// The bits `len` letters fix from `start`: five each, but none for the
/// version letter and two for the character after it.
pub const fn bits(start: usize, len: usize) -> u32 {
    let free = match start {
        0 => 8,
        1 => 3,
        _ => 0,
    };
    5 * len as u32 - free
}

pub struct WordIndex {
    words: HashMap<&'static [u8], Grade>,
    max_len: usize,
    use_suffix: bool,
    /// The fewest letters a word of each tier needs to show, by [`Tier`] order.
    bars: [u32; 3],
    /// The first four characters from 1, and from 2.
    heads: [Vec<u64>; 2],
    /// The first five characters of a five-letter text and the first six of
    /// a longer one, hashed ([`long`]), from either.
    longs: Vec<u64>,
    tails: Vec<u64>,
    ends: Vec<u64>,
}

/// Bits of a four-character key, and of [`layout::end`].
const KEY_BITS: usize = 20;
const END_BITS: usize = 14;

fn bitmap(bits: usize) -> Vec<u64> {
    vec![0; (1 << bits) / 64]
}

fn set(bitmap: &mut [u64], key: u32) {
    bitmap[key as usize >> 6] |= 1 << (key & 63);
}

#[inline(always)]
fn get(bitmap: &[u64], key: u32) -> bool {
    bitmap[key as usize >> 6] >> (key & 63) & 1 == 1
}

/// Where `longs` keeps `chars` characters (five or six) of a text, from
/// their key of five bits each. The GPU's kernel hashes alike
/// (web/src/grind/shader.js).
#[inline(always)]
const fn long(key: u32, chars: u32) -> u32 {
    (key | 1 << (25 + chars)).wrapping_mul(0x9e37_79b1) >> 12
}

impl WordIndex {
    /// Indexes `words`, each listed once, of 4 to 20 letters in upper case,
    /// as `build.rs` checks, for addresses of `kind`. `use_suffix` also looks
    /// at the end, which the kernels filter with [`WordIndex::tail`]. The site
    /// indexes suffixes for `C` only ([`crate::site::index`]). `bars` are the
    /// fewest letters a word of each tier needs to show.
    pub fn new(
        kind: Kind,
        words: impl IntoIterator<Item = (&'static str, Grade)>,
        use_suffix: bool,
        bars: [u32; 3],
    ) -> Self {
        let mut index = Self {
            words: HashMap::new(),
            max_len: 0,
            use_suffix,
            bars,
            heads: [bitmap(KEY_BITS), bitmap(KEY_BITS)],
            longs: bitmap(KEY_BITS),
            tails: bitmap(KEY_BITS),
            ends: bitmap(END_BITS),
        };
        for (word, grade) in words {
            let w = word.as_bytes();
            index.words.insert(w, grade);
            index.max_len = index.max_len.max(w.len());
            let Grade::Word(tier) = grade else { continue };
            for start in starts(kind, word) {
                if index.shows(layout::letters(bits(start, w.len())), tier) {
                    // From character 1 or 2: the version letter is known.
                    let from = start.max(1);
                    index.add_start(from - 1, &w[from - start..]);
                }
            }
            if use_suffix && index.shows(w.len() as u32, tier) {
                index.add_end(w);
            }
        }
        index
    }

    /// Whether the feed shows a word of `tier` of that many letters.
    pub fn shows(&self, letters: u32, tier: Tier) -> bool {
        letters >= self.bars[tier as usize]
    }

    fn add_start(&mut self, slot: usize, text: &[u8]) {
        let four = key(&text[..4]);
        set(&mut self.heads[slot], four);
        match text.len() {
            // Any fifth character.
            4 => (0..32).for_each(|fifth| set(&mut self.longs, long(four << 5 | fifth, 5))),
            5 => set(&mut self.longs, long(key(text), 5)),
            _ => set(&mut self.longs, long(key(&text[..6]), 6)),
        }
    }

    /// `w` at the end, in both bitmaps. A word of four or five letters says
    /// nothing about the characters before it, so every value of them passes.
    fn add_end(&mut self, w: &[u8]) {
        set(&mut self.tails, key(&w[w.len() - 4..]));
        let (mask, value) = w
            .iter()
            .rev()
            .enumerate()
            .map(|(k, &ch)| layout::end_bits(k, ch))
            .fold((0, 0), |(m, v), (mask, bits)| (m | mask, v | bits));
        // What it says is the lowest bits.
        for end in (value..1 << END_BITS).step_by(mask as usize + 1) {
            set(&mut self.ends, end);
        }
    }

    /// Whether suffix words are indexed.
    pub fn use_suffix(&self) -> bool {
        self.use_suffix
    }

    /// `false` means no word that shows can start an address with this head,
    /// which [`layout::front`] is enough for.
    #[inline(always)]
    pub fn head(&self, head: u64) -> bool {
        self.start(0, (head >> 29) as u32 & 0x3fff_ffff) || self.start(1, (head >> 24) as u32 & 0x3fff_ffff)
    }

    /// Whether `six`, the six characters at a slot's start, may be a word's.
    #[inline(always)]
    fn start(&self, slot: usize, six: u32) -> bool {
        get(&self.heads[slot], six >> 10) && (get(&self.longs, long(six >> 5, 5)) || get(&self.longs, long(six, 6)))
    }

    /// What [`WordIndex::head`] reads, for the GPU's kernel: the bitmaps of
    /// the two starts, then the hashed one.
    pub fn head_bitmaps(&self) -> impl Iterator<Item = u32> {
        let [a, b] = &self.heads;
        a.iter()
            .chain(b)
            .chain(&self.longs)
            .flat_map(|&bits| [bits as u32, (bits >> 32) as u32])
    }

    /// `false` means no suffix word that shows can end an address whose
    /// payload ends so ([`layout::end`]).
    #[inline(always)]
    pub fn end(&self, end: u32) -> bool {
        self.use_suffix && get(&self.ends, end)
    }

    /// `false` means no suffix word that shows can end an address with this
    /// tail ([`layout::tail`]).
    #[inline(always)]
    pub fn tail(&self, tail: u32) -> bool {
        self.use_suffix && get(&self.tails, tail)
    }

    /// The highest tier among the listed words a hunt spells out: its whole
    /// prefix (`GALAXY`), its prefix from character 1 (`GDEGEN`) or 2
    /// (`G?MOON`, `GBROCKET`), or its suffix. A `G` index has no suffix
    /// words, so this is how a word hunted at the end gets its tier.
    pub fn tier_of(&self, pattern: &Pattern) -> Tier {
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
            .filter_map(|text| match self.words.get(text) {
                Some(Grade::Word(tier)) => Some(*tier),
                _ => None,
            })
            .max()
            .unwrap_or(Tier::Plain)
    }

    /// Every listed word the address shows at its start, and at its end when
    /// suffix words are on, or `None` if one is denied. Longer words hold
    /// shorter ones (MOONBAG, MOON); each is reported, as each may be priced
    /// differently.
    pub fn find(&self, address: &[u8; LEN]) -> Option<Vec<WordSpan>> {
        let mut spans = Vec::new();
        for len in 4..=self.max_len {
            // Where `starts` puts it: what the address shows tells the rest.
            let first = usize::from(len == 4);
            let end = self.use_suffix.then_some(LEN - len);
            for start in (first..3).chain(end) {
                let text = &address[start..start + len];
                match self.words.get(text) {
                    Some(Grade::Word(tier)) => spans.push(WordSpan {
                        start,
                        len,
                        word: String::from_utf8_lossy(text).into_owned(),
                        bits: bits(start, len),
                        tier: *tier,
                    }),
                    Some(Grade::Denied) => return None,
                    None => {}
                }
            }
        }
        Some(spans)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grind::{Matcher, Target};
    use crate::layout::{ALPHABET, encode, head};
    use crate::site;

    /// Bars every indexed word clears.
    const ALL: [u32; 3] = [4; 3];

    fn cool(words: &[&'static str]) -> Vec<(&'static str, Grade)> {
        words.iter().map(|w| (*w, Grade::Word(Tier::Cool))).collect()
    }

    fn with_text(kind: Kind, at: usize, text: &str) -> [u8; LEN] {
        let mut address = encode(kind, &[0u8; 32]);
        address[at..at + text.len()].copy_from_slice(text.as_bytes());
        address
    }

    #[test]
    fn finds_words_at_each_offset() {
        let index = WordIndex::new(Kind::Account, cool(&["GALAXY", "DEGEN", "MOON", "PUMP"]), true, ALL);
        let a = with_text(Kind::Account, 0, "GALAXY");
        let found = index.find(&a).unwrap();
        assert!(found.iter().any(|s| s.word == "GALAXY" && (s.start, s.len) == (0, 6)));
        let b = with_text(Kind::Account, 1, "DEGEN");
        assert!(index.find(&b).unwrap().iter().any(|s| s.word == "DEGEN"));
        let c = with_text(Kind::Account, 2, "MOON");
        assert!(index.find(&c).unwrap().iter().any(|s| (s.start, s.bits) == (2, 20)));
        let mut d = encode(Kind::Account, &[0u8; 32]);
        d[LEN - 4..].copy_from_slice(b"PUMP");
        assert!(
            index
                .find(&d)
                .unwrap()
                .iter()
                .any(|s| s.word == "PUMP" && s.start == LEN - 4)
        );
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
        let words = ["MOON", "ABBA", "GALAXY", "DEAD", "PUMP", "ZZZZ", "COBRA"];
        let index = WordIndex::new(Kind::Account, cool(&words), false, ALL);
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
                assert!(!index.find(&address).unwrap().is_empty(), "{text} at {at}");
                assert!(index.head(head(Kind::Account, &payload)), "{text} at {at}");
            }
        }
        // Suffixes: an address ending in a word has that word's tail key
        // (layout tests that `tail` keys the last four characters).
        let index = WordIndex::new(Kind::Contract, cool(&["PUMP", "MOONBAG"]), true, ALL);
        for word in [&b"PUMP"[..], b"NBAG"] {
            assert!(index.tail(key(word)));
        }
        assert!(!index.tail(key(b"PUMA")));
    }

    /// Nothing after a filter sees what it drops. So every word the feed
    /// shows, under the site's own bars, must be found everywhere it fits,
    /// whatever surrounds it, and pass each filter a kernel asks.
    #[test]
    fn filters_pass_every_word_the_feed_shows() {
        for kind in [Kind::Account, Kind::Contract] {
            let target = Target {
                words: Some(WordIndex::new(kind, site::words(), true, site::FEED.bars)),
                ..Default::default()
            };
            let index = target.words.as_ref().unwrap();
            let mut placed = [0; 4];
            for (word, grade) in site::words() {
                let Grade::Word(tier) = grade else { continue };
                let len = word.len();
                for noise in [0x00, 0xff] {
                    for at in starts(kind, word) {
                        if !index.shows(layout::letters(bits(at, len)), tier) {
                            continue;
                        }
                        let payload = payload_with(kind, at, word, noise);
                        let address = encode(kind, &payload);
                        let Some(words) = index.find(&address) else {
                            let shown = String::from_utf8_lossy(&address);
                            assert!(site::denied(&shown), "{word} at {at}");
                            continue;
                        };
                        assert!(words.iter().any(|s| (s.start, s.len) == (at, len)), "{word} at {at}");
                        assert!(target.check(&address).is_some(), "{word} at {at}");
                        let first = u32::from_be_bytes(payload[..4].try_into().unwrap());
                        assert!(target.may(first, Some(layout::end(&payload))), "{word} at {at}");
                        let tail = layout::tail(kind, &payload);
                        assert!(target.want(head(kind, &payload), Some(tail)), "{word} at {at}");
                        placed[at] += 1;
                    }
                    // The checksum cannot be laid out: the payload's part of
                    // the word and its last four letters, each to its filter.
                    if index.shows(len as u32, tier) {
                        let payload = payload_with(kind, LEN - len, &word[..len - 3], noise);
                        assert!(target.may(0, Some(layout::end(&payload))), "{word} at the end");
                        assert!(index.tail(key(&word.as_bytes()[len - 4..])), "{word} at the end");
                        placed[3] += 1;
                    }
                }
            }
            let [whole, top, second, end] = placed;
            assert!(whole > 20 && top > 1000 && second > 5000 && end > 5000, "{placed:?}");
        }
    }
}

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

use crate::layout::{self, ALPHABET, ANY, Kind, LEN, Pattern, key4};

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
    /// The first five characters of a five-letter text and the first six of
    /// a longer one, hashed ([`long`]), at either start.
    longs: Vec<u64>,
    at: [HashMap<Vec<u8>, Entry>; 2],
    tails: Vec<u64>,
    ends: Vec<u64>,
    suffix: HashMap<Vec<u8>, (String, Grade)>,
    /// Every listed word, for hunts ([`WordIndex::grade_of`]).
    listed: HashMap<Vec<u8>, Grade>,
    max_len: usize,
    use_suffix: bool,
    /// The fewest letters a word of each tier needs to show, by [`Tier`] order.
    bars: [u32; 3],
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
    /// Index `words` of at least `min_len` letters for addresses of `kind`.
    /// `use_suffix` also looks at the end, which the salt kernel and the fast
    /// `G` kernel filter with [`WordIndex::tail`]; the reference `G` kernel
    /// has no tail before encoding and checks every candidate in full. The
    /// site indexes suffixes for `C` only ([`crate::site::index`]). `bars`
    /// are the fewest letters a word of each tier needs to show.
    pub fn new<'a>(
        kind: Kind,
        words: impl IntoIterator<Item = (&'a str, Grade)>,
        min_len: usize,
        use_suffix: bool,
        bars: [u32; 3],
    ) -> Self {
        let mut index = Self {
            heads: [bitmap(KEY_BITS), bitmap(KEY_BITS)],
            longs: bitmap(KEY_BITS),
            at: [HashMap::new(), HashMap::new()],
            tails: bitmap(KEY_BITS),
            ends: bitmap(END_BITS),
            suffix: HashMap::new(),
            listed: HashMap::new(),
            max_len: 0,
            use_suffix,
            bars,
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
                if index.can_show(5 * w.len() as u32, grade) {
                    index.add_end(w);
                }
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

    /// Whether the feed shows a word of `tier` of that many letters.
    pub fn shows(&self, letters: u32, tier: Tier) -> bool {
        letters >= self.bars[tier as usize]
    }

    fn can_show(&self, bits: u32, grade: Grade) -> bool {
        matches!(grade, Grade::Word(tier) if self.shows(layout::letters(bits), tier))
    }

    /// `w` at the end, in both bitmaps. A word of four or five letters says
    /// nothing about the characters before it, so every value of them passes.
    fn add_end(&mut self, w: &[u8]) {
        set(&mut self.tails, key4(&w[w.len() - 4..]).expect("alphabet"));
        let (mask, value) = w
            .iter()
            .rev()
            .enumerate()
            .map(|(k, &ch)| layout::end_bits(k, ch))
            .fold((0, 0), |(m, v), (mask, bits)| (m | mask, v | bits));
        for end in (0..1u32 << END_BITS).filter(|end| end & mask == value) {
            set(&mut self.ends, end);
        }
    }

    fn add(&mut self, slot: usize, text: &[u8], start: usize, word: &str, bits: u32, grade: Grade) {
        if self.can_show(bits, grade) {
            let four = key4(text).expect("alphabet");
            set(&mut self.heads[slot], four);
            match text.len() {
                // Any fifth character.
                4 => (0..32).for_each(|fifth| set(&mut self.longs, long(four << 5 | fifth, 5))),
                5 => set(&mut self.longs, long(layout::key(text), 5)),
                _ => set(&mut self.longs, long(layout::key(&text[..6]), 6)),
            }
        }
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
    use crate::grind::{Matcher, Target};
    use crate::layout::{encode, head};
    use crate::site;

    const COOL: Grade = Grade::Word(Tier::Cool);
    /// Bars every indexed word clears.
    const ALL: [u32; 3] = [4; 3];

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
        let index = WordIndex::new(Kind::Account, cool(&["galaxy", "degen", "moon", "pump"]), 4, true, ALL);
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
        let index = WordIndex::new(Kind::Account, words, 4, false, ALL);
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
        let index = WordIndex::new(Kind::Account, cool(&words), 4, false, ALL);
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
        let index = WordIndex::new(Kind::Contract, cool(&["pump", "moonbag"]), 4, true, ALL);
        for word in [&b"PUMP"[..], b"NBAG"] {
            assert!(index.tail(key4(word).unwrap()));
        }
        assert!(!index.tail(key4(b"PUMA").unwrap()));
    }

    /// Nothing after a filter sees what it drops, so for every listed word,
    /// at every placement, under the site's own bars: if the feed shows it
    /// there, each filter a kernel asks passes it, whatever surrounds it.
    #[test]
    fn filters_pass_every_word_the_feed_shows() {
        for kind in [Kind::Account, Kind::Contract] {
            let target = Target {
                words: Some(WordIndex::new(
                    kind,
                    site::words(),
                    site::MIN_LEN,
                    true,
                    site::FEED.bars,
                )),
                ..Default::default()
            };
            let index = target.words.as_ref().unwrap();
            let (mut starts, mut ends) = (0, 0);
            for (word, grade) in site::words() {
                let w = word.to_ascii_uppercase();
                let Grade::Word(tier) = grade else { continue };
                if w.len() < site::MIN_LEN || w.len() > 20 || !w.bytes().all(|c| ALPHABET.contains(&c)) {
                    continue;
                }
                for noise in [0x00, 0xff] {
                    for at in 0..=2 {
                        let fits = match at {
                            0 => w.as_bytes()[0] == kind.letter() && matches!(w.as_bytes()[1], b'A'..=b'D'),
                            1 => matches!(w.as_bytes()[0], b'A'..=b'D'),
                            _ => true,
                        };
                        if !fits {
                            continue;
                        }
                        let payload = payload_with(kind, at, &w, noise);
                        let Some(found) = target.check(&encode(kind, &payload)) else {
                            continue;
                        };
                        let first = u32::from_be_bytes(payload[..4].try_into().unwrap());
                        assert!(target.may(first, Some(layout::end(&payload))), "{found:?}");
                        assert!(
                            target.want(head(kind, &payload), Some(layout::tail(kind, &payload))),
                            "{found:?}"
                        );
                        starts += 1;
                    }
                    // The checksum cannot be laid out: the payload's part of
                    // the word and its last four letters, each to its filter.
                    if index.shows(w.len() as u32, tier) {
                        let payload = payload_with(kind, LEN - w.len(), &w[..w.len() - 3], noise);
                        assert!(target.may(0, Some(layout::end(&payload))), "{w} at the end");
                        assert!(
                            index.tail(key4(&w.as_bytes()[w.len() - 4..]).unwrap()),
                            "{w} at the end"
                        );
                        ends += 1;
                    }
                }
            }
            assert!(starts > 1000 && ends > 1000, "{starts} and {ends} placements");
        }
    }
}

//! Which addresses look like words.
//!
//! A word can sit right after the version letter (`GALAXY…`, second letter
//! A–D), at character 1 (`GDEGEN…`), at character 2 (`GAMOON…`) or at the
//! end. The kernels only ask [`WordIndex::head`], a probe of two 2²⁰-bit
//! bitmaps of the first four characters at 1 and 2; [`WordIndex::find`] runs
//! on the few heads that pass.

use std::collections::HashMap;

use crate::layout::{ALPHABET, Kind, LEN};

/// Bundled list: degen slang and strong words.
pub const DEGEN: &str = include_str!("../../../words/degen.txt");

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct WordSpan {
    pub start: usize,
    pub len: usize,
    pub word: String,
    /// Bits the span fixes: the expected tries to find it are `2^bits`.
    pub bits: u32,
}

struct Entry {
    start: usize,
    word: String,
    bits: u32,
}

pub struct WordIndex {
    heads: [Vec<u64>; 2],
    at: [HashMap<Vec<u8>, Entry>; 2],
    suffix: HashMap<Vec<u8>, String>,
    max_len: usize,
    use_suffix: bool,
}

const HEAD_BITS: usize = 20;

fn head_key(chars: &[u8]) -> usize {
    chars[..4].iter().fold(0usize, |k, &c| {
        let i = ALPHABET.iter().position(|&a| a == c).expect("alphabet");
        (k << 5) | i
    })
}

fn set(bitmap: &mut [u64], key: usize) {
    bitmap[key >> 6] |= 1 << (key & 63);
}

#[inline(always)]
fn get(bitmap: &[u64], key: usize) -> bool {
    bitmap[key >> 6] >> (key & 63) & 1 == 1
}

impl WordIndex {
    /// Index `words` of at least `min_len` letters for addresses of `kind`.
    /// `use_suffix` also looks at the end, which needs every candidate's full
    /// encoding: cheap for `C`, costly for `G`.
    pub fn new<'a>(kind: Kind, words: impl IntoIterator<Item = &'a str>, min_len: usize, use_suffix: bool) -> Self {
        let mut index = Self {
            heads: [vec![0; (1 << HEAD_BITS) / 64], vec![0; (1 << HEAD_BITS) / 64]],
            at: [HashMap::new(), HashMap::new()],
            suffix: HashMap::new(),
            max_len: 0,
            use_suffix,
        };
        let min_len = min_len.max(4);
        for word in words {
            let word = word.trim().to_ascii_uppercase();
            let w = word.as_bytes();
            if w.len() < min_len || w.len() > 20 || !w.iter().all(|c| ALPHABET.contains(c)) {
                continue;
            }
            // Right after the letter: the address reads the whole word from 0.
            if w[0] == kind.letter() && matches!(w[1], b'A'..=b'D') && w.len() > 4 {
                let bits = 2 + 5 * (w.len() as u32 - 2);
                index.add(0, &w[1..], 0, &word, bits);
            }
            if matches!(w[0], b'A'..=b'D') {
                index.add(0, w, 1, &word, 2 + 5 * (w.len() as u32 - 1));
            }
            index.add(1, w, 2, &word, 5 * w.len() as u32);
            if use_suffix {
                index.suffix.insert(w.to_vec(), word.clone());
            }
            index.max_len = index.max_len.max(w.len());
        }
        index
    }

    fn add(&mut self, slot: usize, text: &[u8], start: usize, word: &str, bits: u32) {
        set(&mut self.heads[slot], head_key(text));
        let entry = Entry {
            start,
            word: word.to_string(),
            bits,
        };
        match self.at[slot].get(text) {
            Some(old) if old.bits >= bits => {}
            _ => {
                self.at[slot].insert(text.to_vec(), entry);
            }
        }
    }

    pub fn is_empty(&self) -> bool {
        self.max_len == 0
    }

    /// `false` means no word can be in an address with this head.
    #[inline(always)]
    pub fn head(&self, head: u64) -> bool {
        self.use_suffix
            || get(&self.heads[0], ((head >> 39) & 0xF_FFFF) as usize)
            || get(&self.heads[1], ((head >> 34) & 0xF_FFFF) as usize)
    }

    /// The best word at the start and the best at the end, if any.
    pub fn find(&self, address: &[u8; LEN]) -> Vec<WordSpan> {
        let mut best: Option<WordSpan> = None;
        for (slot, from) in [(0usize, 1usize), (1, 2)] {
            for len in (4..=self.max_len.min(LEN - from)).rev() {
                if let Some(e) = self.at[slot].get(&address[from..from + len]) {
                    if best.as_ref().is_none_or(|b| e.bits > b.bits) {
                        let shown = len + from - e.start;
                        best = Some(WordSpan {
                            start: e.start,
                            len: shown,
                            word: e.word.clone(),
                            bits: e.bits,
                        });
                    }
                    break;
                }
            }
        }
        let mut spans: Vec<WordSpan> = best.into_iter().collect();
        if self.use_suffix {
            for len in (4..=self.max_len).rev() {
                if let Some(word) = self.suffix.get(&address[LEN - len..]) {
                    spans.push(WordSpan {
                        start: LEN - len,
                        len,
                        word: word.clone(),
                        bits: 5 * len as u32,
                    });
                    break;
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

    fn with_text(kind: Kind, at: usize, text: &str) -> [u8; LEN] {
        // Brute force a payload whose address carries `text` at `at`: cheap
        // for 1-2 characters, used to place a known word head below.
        let mut address = encode(kind, &[0u8; 32]);
        address[at..at + text.len()].copy_from_slice(text.as_bytes());
        address
    }

    #[test]
    fn finds_words_at_each_offset() {
        let index = WordIndex::new(Kind::Account, ["galaxy", "degen", "moon", "pump"], 4, true);
        let a = with_text(Kind::Account, 0, "GALAXY");
        assert_eq!(index.find(&a)[0].word, "GALAXY");
        assert_eq!((index.find(&a)[0].start, index.find(&a)[0].len), (0, 6));
        let b = with_text(Kind::Account, 1, "DEGEN");
        assert_eq!(index.find(&b)[0].word, "DEGEN");
        let c = with_text(Kind::Account, 2, "MOON");
        assert_eq!((index.find(&c)[0].start, index.find(&c)[0].bits), (2, 20));
        let mut d = encode(Kind::Account, &[0u8; 32]);
        d[LEN - 4..].copy_from_slice(b"PUMP");
        assert!(index.find(&d).iter().any(|s| s.word == "PUMP" && s.start == LEN - 4));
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
    fn head_never_misses_a_prefix_word() {
        let words = ["moon", "abba", "galaxy", "dead", "pump", "zzzz", "cobra"];
        let index = WordIndex::new(Kind::Account, words, 4, false);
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
    }

    #[test]
    fn bundled_list_loads() {
        let index = WordIndex::new(Kind::Account, DEGEN.lines(), 4, false);
        assert!(!index.is_empty());
    }
}

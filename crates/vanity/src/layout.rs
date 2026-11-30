//! The strkey layout of `G…` and `C…` addresses, and patterns over it.
//!
//! An address is base32 of 35 bytes: version byte ‖ 32-byte payload ‖
//! CRC16-XModem of the first 33 bytes, little-endian. That is 280 bits,
//! exactly 56 characters, and character `i` covers bits `[5i, 5i+5)`.
//!
//! - Character 1 is `000` plus the top two payload bits, so it is A–D.
//! - Characters 0–50 depend on the payload alone. For a `G` the payload is the
//!   compressed Edwards `y` with the sign of `x` in its last bit, which lands
//!   in character 51; character 52 holds the last 4 payload bits and the
//!   first CRC bit, and characters 53–55 are CRC alone.
//! - So a prefix never needs `x`; a suffix needs its sign and the CRC.

use thiserror::Error;

pub const ALPHABET: &[u8; 32] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZ234567";
pub const LEN: usize = 56;
pub const MAX_PREFIX: usize = 16;
pub const MAX_SUFFIX: usize = 12;
/// Wildcard accepted in patterns: any character.
pub const ANY: u8 = b'?';

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Kind {
    Account,
    Contract,
}

impl Kind {
    pub const fn version(self) -> u8 {
        match self {
            Kind::Account => 6 << 3,
            Kind::Contract => 2 << 3,
        }
    }

    pub const fn letter(self) -> u8 {
        match self {
            Kind::Account => b'G',
            Kind::Contract => b'C',
        }
    }
}

const CRC_TABLE: [u16; 256] = {
    let mut table = [0u16; 256];
    let mut i = 0;
    while i < 256 {
        let mut crc = (i as u16) << 8;
        let mut bit = 0;
        while bit < 8 {
            crc = if crc & 0x8000 != 0 {
                (crc << 1) ^ 0x1021
            } else {
                crc << 1
            };
            bit += 1;
        }
        table[i] = crc;
        i += 1;
    }
    table
};

/// CRC16-XModem, as strkey uses it.
pub fn crc16(data: &[u8]) -> u16 {
    data.iter()
        .fold(0u16, |crc, &b| (crc << 8) ^ CRC_TABLE[((crc >> 8) as u8 ^ b) as usize])
}

/// `CRC_AT[i][b]`: what payload byte `i` set to `b` adds to the checksum.
/// The CRC starts at zero, so it is linear: the checksum of an address is
/// that of its version byte followed by zeros, XORed with one entry per
/// payload byte. The 32 lookups are independent, where [`crc16`] chains them.
static CRC_AT: [[u16; 256]; 32] = {
    let mut table = [[0u16; 256]; 32];
    let mut b = 0;
    while b < 256 {
        // The last byte adds its table entry; each byte after it shifts that on by eight bits.
        let mut crc = CRC_TABLE[b];
        let mut i = 32;
        while i > 0 {
            i -= 1;
            table[i][b] = crc;
            crc = (crc << 8) ^ CRC_TABLE[(crc >> 8) as usize];
        }
        b += 1;
    }
    table
};

/// The checksum of the version byte followed by 32 zero bytes.
const fn crc_of_version(kind: Kind) -> u16 {
    let mut crc = CRC_TABLE[kind.version() as usize];
    let mut i = 0;
    while i < 32 {
        crc = (crc << 8) ^ CRC_TABLE[(crc >> 8) as usize];
        i += 1;
    }
    crc
}

/// [`crc16`] of `version ‖ payload`, the strkey checksum, by table.
#[inline(always)]
pub fn checksum(kind: Kind, payload: &[u8; 32]) -> u16 {
    let base = match kind {
        Kind::Account => const { crc_of_version(Kind::Account) },
        Kind::Contract => const { crc_of_version(Kind::Contract) },
    };
    payload
        .iter()
        .zip(&CRC_AT)
        .fold(base, |crc, (&b, table)| crc ^ table[b as usize])
}

/// The 35 raw bytes behind an address.
pub fn raw(kind: Kind, payload: &[u8; 32]) -> [u8; 35] {
    let mut raw = [0u8; 35];
    raw[0] = kind.version();
    raw[1..33].copy_from_slice(payload);
    let crc = crc16(&raw[..33]);
    raw[33..35].copy_from_slice(&crc.to_le_bytes());
    raw
}

/// The 56 characters of an address, as ASCII bytes.
pub fn encode(kind: Kind, payload: &[u8; 32]) -> [u8; LEN] {
    let raw = raw(kind, payload);
    let mut out = [0u8; LEN];
    let (mut acc, mut bits, mut o) = (0u64, 0u32, 0usize);
    for &b in &raw {
        acc = (acc << 8) | b as u64;
        bits += 8;
        while bits >= 5 {
            bits -= 5;
            out[o] = ALPHABET[((acc >> bits) & 31) as usize];
            o += 1;
        }
    }
    out
}

pub fn encode_string(kind: Kind, payload: &[u8; 32]) -> String {
    String::from_utf8(encode(kind, payload).to_vec()).expect("base32 is ASCII")
}

/// The payload of a `G…` or `C…` address, checked by `stellar-strkey`.
pub fn decode(address: &str) -> Option<(Kind, [u8; 32])> {
    match stellar_strkey::Strkey::from_string(address).ok()? {
        stellar_strkey::Strkey::PublicKeyEd25519(k) => Some((Kind::Account, k.0)),
        stellar_strkey::Strkey::Contract(c) => Some((Kind::Contract, c.0)),
        _ => None,
    }
}

/// The first 64 bits of the address bit stream: version byte and the first
/// seven payload bytes. Characters 0–11 are read from it with [`head_char`].
#[inline(always)]
pub fn head(kind: Kind, payload: &[u8; 32]) -> u64 {
    let mut bytes = [0u8; 8];
    bytes[0] = kind.version();
    bytes[1..8].copy_from_slice(&payload[..7]);
    u64::from_be_bytes(bytes)
}

/// The bits of [`head`] that the payload's first 32 bits fill.
pub const FRONT: u64 = u64::MAX << 24;

/// [`head`] from the payload's first 32 bits alone, zero past [`FRONT`]. It
/// leaves the version byte out: of its bits, filters only read the last
/// three, in character 1, and they are zero for both kinds.
#[inline(always)]
pub const fn front(first: u32) -> u64 {
    (first as u64) << 24
}

/// The payload's last 14 bits: characters 50 and 51, and the four bits of
/// character 52 that come before the checksum. What a word or a hunt of five
/// letters or more at the end can be told by without the checksum.
#[inline(always)]
pub fn end(payload: &[u8; 32]) -> u32 {
    u32::from(payload[30] & 0x3f) << 8 | u32::from(payload[31])
}

/// [`end`]'s bits for a suffix character, `k` characters from the last, as
/// `(mask, value)`: none for the last three, which are checksum alone, nor
/// past the sixth.
pub(crate) fn end_bits(k: usize, ch: u8) -> (u32, u32) {
    let value = u32::from(index(ch).expect("alphabet"));
    match k {
        3 => (0xf, value >> 1),
        4 => (0x1f << 4, value << 4),
        5 => (0x1f << 9, value << 9),
        _ => (0, 0),
    }
}

/// The last four characters of the address as a 20-bit key, five bits per
/// character, the first of them highest: the key [`crate::words`] builds from
/// a word's last four letters. It needs the whole payload and its checksum.
#[inline(always)]
pub fn tail(kind: Kind, payload: &[u8; 32]) -> u32 {
    let crc = checksum(kind, payload);
    u32::from(payload[31] & 0x0f) << 16 | u32::from(crc.swap_bytes())
}

/// What flipping the payload's top bit, the sign of `x` in a `G`, does to
/// its [`tail`]: the checksum is linear, so it XORs a constant. A `G`
/// kernel gets the tails of `P` and `-P`, which share `y`, from one checksum.
pub const TOP_BIT_TAIL: u32 = CRC_AT[31][0x80].swap_bytes() as u32;

/// [`CRC_AT`] for a `G`, one entry per word and the version's share in the
/// first byte's, so the XOR of 32 entries is the checksum: the GPU's table.
pub fn account_checksums() -> impl Iterator<Item = u32> {
    let base = crc_of_version(Kind::Account);
    CRC_AT.iter().enumerate().flat_map(move |(i, table)| {
        table
            .iter()
            .map(move |&crc| (if i == 0 { crc ^ base } else { crc }).into())
    })
}

/// The 20-bit key of four address characters, as [`tail`] and the word index
/// build it. `None` if one is outside the alphabet.
pub fn key4(chars: &[u8]) -> Option<u32> {
    chars[..4]
        .iter()
        .try_fold(0u32, |k, &c| Some(k << 5 | u32::from(index(c)?)))
}

/// The key of up to six alphabet characters, five bits each.
pub(crate) fn key(chars: &[u8]) -> u32 {
    chars
        .iter()
        .fold(0, |k, &c| k << 5 | u32::from(index(c).expect("alphabet")))
}

/// The letters a match of `bits` fixes after the version letter. Every
/// character carries 5 bits except character 1, which carries 2 (it is always
/// A–D), and a match fixes it at most once: so it is `bits / 5` rounded up,
/// with character 1 counted as a full letter.
pub const fn letters(bits: u32) -> u32 {
    bits.div_ceil(5)
}

/// Character `c` (0–11) of the address as an alphabet index, from its head.
#[inline(always)]
pub const fn head_char(head: u64, c: usize) -> u8 {
    ((head >> (59 - 5 * c)) & 31) as u8
}

fn index(ch: u8) -> Option<u8> {
    ALPHABET.iter().position(|&a| a == ch).map(|i| i as u8)
}

#[derive(Debug, Error, PartialEq, Eq)]
pub enum PatternError {
    #[error("nothing to look for")]
    Empty,
    #[error("'{0}' is not in the alphabet A-Z 2-7")]
    BadChar(char),
    #[error("a prefix starts with {0}")]
    BadStart(char),
    #[error("the second character is always A, B, C or D")]
    BadSecond,
    #[error("too long")]
    TooLong,
}

/// A prefix (from character 0) and a suffix, with `?` as a wildcard.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Pattern {
    pub kind: Kind,
    prefix: Vec<u8>,
    suffix: Vec<u8>,
    head_mask: u64,
    head_value: u64,
    tail_mask: u32,
    tail_value: u32,
    end_mask: u32,
    end_value: u32,
    bits: u32,
}

impl Pattern {
    pub fn new(kind: Kind, prefix: &str, suffix: &str) -> Result<Self, PatternError> {
        let prefix: Vec<u8> = prefix.trim().to_ascii_uppercase().into_bytes();
        let suffix: Vec<u8> = suffix.trim().to_ascii_uppercase().into_bytes();
        if prefix.len() > MAX_PREFIX || suffix.len() > MAX_SUFFIX {
            return Err(PatternError::TooLong);
        }
        for &ch in prefix.iter().chain(&suffix) {
            if ch != ANY && index(ch).is_none() {
                return Err(PatternError::BadChar(ch as char));
            }
        }
        if let Some(&first) = prefix.first()
            && first != kind.letter()
            && first != ANY
        {
            return Err(PatternError::BadStart(kind.letter() as char));
        }
        if let Some(&second) = prefix.get(1)
            && !matches!(second, b'A'..=b'D' | ANY)
        {
            return Err(PatternError::BadSecond);
        }

        let (mut head_mask, mut head_value, mut bits) = (0u64, 0u64, 0u32);
        for (i, &ch) in prefix.iter().enumerate().skip(1) {
            if ch == ANY {
                continue;
            }
            bits += if i == 1 { 2 } else { 5 };
            if i < 12 {
                let shift = 59 - 5 * i;
                head_mask |= 31 << shift;
                head_value |= (index(ch).expect("checked") as u64) << shift;
            }
        }
        bits += 5 * suffix.iter().filter(|&&c| c != ANY).count() as u32;
        if bits == 0 {
            return Err(PatternError::Empty);
        }
        // The last four characters, last one lowest, as `tail` keys them.
        let (mut tail_mask, mut tail_value) = (0u32, 0u32);
        for (k, &ch) in suffix.iter().rev().take(4).enumerate() {
            if ch != ANY {
                tail_mask |= 31 << (5 * k);
                tail_value |= u32::from(index(ch).expect("checked")) << (5 * k);
            }
        }
        let (end_mask, end_value) = suffix
            .iter()
            .rev()
            .enumerate()
            .filter(|(_, ch)| **ch != ANY)
            .map(|(k, &ch)| end_bits(k, ch))
            .fold((0, 0), |(m, v), (mask, value)| (m | mask, v | value));
        Ok(Self {
            kind,
            prefix,
            suffix,
            head_mask,
            head_value,
            tail_mask,
            tail_value,
            end_mask,
            end_value,
            bits,
        })
    }

    /// Bits fixed by the pattern: the expected number of tries is `2^bits`.
    pub fn bits(&self) -> u32 {
        self.bits
    }

    pub fn prefix(&self) -> &str {
        std::str::from_utf8(&self.prefix).expect("ASCII")
    }

    pub fn suffix(&self) -> &str {
        std::str::from_utf8(&self.suffix).expect("ASCII")
    }

    /// The match starts from the first character: the prefix fixes the
    /// character right after the version letter. Priced at a premium.
    pub fn anchored(&self) -> bool {
        self.prefix.len() >= 2 && self.prefix[1] != ANY
    }

    /// `false` means no address with this head can match.
    #[inline(always)]
    pub fn head(&self, head: u64) -> bool {
        head & self.head_mask == self.head_value
    }

    /// [`Pattern::head`] on [`front`]: the characters past it are not read.
    #[inline(always)]
    pub fn front(&self, front: u64) -> bool {
        (front ^ self.head_value) & self.head_mask & FRONT == 0
    }

    /// `false` means no address whose payload ends so ([`end`]) can match.
    #[inline(always)]
    pub fn end(&self, end: u32) -> bool {
        end & self.end_mask == self.end_value
    }

    /// `false` means no address with this tail ([`tail`]) can match.
    #[inline(always)]
    pub fn tail(&self, tail: u32) -> bool {
        tail & self.tail_mask == self.tail_value
    }

    /// The pattern as the GPU's kernel tests it: a mask and a value for the
    /// payload's first 32 bits, and for its [`tail`]. `None` when they test
    /// under 10 of its bits, unless it has no more: so many keys would pass
    /// that a job could not report them all. The other workers hunt it.
    pub fn gpu(&self) -> Option<[u32; 4]> {
        let front = |head: u64| (head >> FRONT.trailing_zeros()) as u32;
        let mask = front(self.head_mask);
        let told = mask.count_ones() + self.tail_mask.count_ones();
        (told >= self.bits.min(10)).then_some([mask, front(self.head_value), self.tail_mask, self.tail_value])
    }

    pub fn has_suffix(&self) -> bool {
        !self.suffix.is_empty()
    }

    pub fn matches(&self, address: &[u8; LEN]) -> bool {
        if address[0] != self.kind.letter() {
            return false;
        }
        let fits = |pat: &[u8], text: &[u8]| pat.iter().zip(text).all(|(&p, &t)| p == ANY || p == t);
        fits(&self.prefix, address) && fits(&self.suffix, &address[LEN - self.suffix.len()..])
    }

    /// The span the pattern lights up in an address, for display.
    pub fn spans(&self) -> Vec<(usize, usize)> {
        let mut spans = Vec::new();
        if self.prefix.len() > 1 {
            spans.push((0, self.prefix.len()));
        }
        if !self.suffix.is_empty() {
            spans.push((LEN - self.suffix.len(), self.suffix.len()));
        }
        spans
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn encodes_like_strkey() {
        for seed in 0u8..50 {
            let payload: [u8; 32] = core::array::from_fn(|i| seed.wrapping_mul(31).wrapping_add(i as u8 * 7));
            let ours = encode_string(Kind::Account, &payload);
            assert_eq!(ours, stellar_strkey::ed25519::PublicKey(payload).to_string().as_str());
            let ours = encode_string(Kind::Contract, &payload);
            assert_eq!(ours, stellar_strkey::Contract(payload).to_string().as_str());
            assert_eq!(decode(&ours), Some((Kind::Contract, payload)));
        }
    }

    #[test]
    fn second_char_is_a_to_d() {
        for top in 0u8..=255 {
            let mut payload = [0u8; 32];
            payload[0] = top;
            let a = encode(Kind::Account, &payload);
            let c = encode(Kind::Contract, &payload);
            assert_eq!((a[0], c[0]), (b'G', b'C'));
            assert!(matches!(a[1], b'A'..=b'D'));
            assert_eq!(a[1], c[1]);
        }
    }

    #[test]
    fn chars_up_to_50_ignore_the_sign_bit() {
        let mut payload = [0x5au8; 32];
        let before = encode(Kind::Account, &payload);
        payload[31] ^= 0x80;
        let after = encode(Kind::Account, &payload);
        assert_eq!(before[..51], after[..51]);
        assert_ne!(before[51], after[51]);
    }

    #[test]
    fn head_chars_match_encoding() {
        let payload: [u8; 32] = core::array::from_fn(|i| (i as u8).wrapping_mul(37) ^ 0xa5);
        let address = encode(Kind::Account, &payload);
        let h = head(Kind::Account, &payload);
        for c in 0..12 {
            assert_eq!(ALPHABET[head_char(h, c) as usize], address[c]);
        }
    }

    #[test]
    fn pattern_rules() {
        assert_eq!(Pattern::new(Kind::Account, "GXX", ""), Err(PatternError::BadSecond));
        assert_eq!(Pattern::new(Kind::Account, "CA", ""), Err(PatternError::BadStart('G')));
        assert_eq!(Pattern::new(Kind::Account, "GA1", ""), Err(PatternError::BadChar('1')));
        assert_eq!(Pattern::new(Kind::Account, "G", ""), Err(PatternError::Empty));
        assert_eq!(Pattern::new(Kind::Account, "G?", ""), Err(PatternError::Empty));
        assert_eq!(Pattern::new(Kind::Account, "GA", "").unwrap().bits(), 2);
        assert_eq!(Pattern::new(Kind::Account, "g?moon", "").unwrap().bits(), 20);
        assert_eq!(Pattern::new(Kind::Contract, "", "xlm").unwrap().bits(), 15);
        assert!(Pattern::new(Kind::Account, "GALAXY", "").unwrap().anchored());
        assert!(!Pattern::new(Kind::Account, "G?MOON", "").unwrap().anchored());
        assert!(!Pattern::new(Kind::Account, "", "MOON").unwrap().anchored());
    }

    #[test]
    fn letters_count_character_1_as_a_full_letter() {
        let count = |prefix: &str, suffix: &str| letters(Pattern::new(Kind::Account, prefix, suffix).unwrap().bits());
        assert_eq!(count("GDEGEN", ""), 5);
        assert_eq!(count("G?DEGEN", ""), 5);
        assert_eq!(count("GALAXY", ""), 5);
        assert_eq!(count("GA", ""), 1);
        assert_eq!(count("GD?GEN", ""), 4);
        assert_eq!(count("", "MOON"), 4);
        assert_eq!(count("GA", "MOON"), 5);
    }

    #[test]
    fn tail_keys_the_last_four_characters() {
        for seed in 0u8..50 {
            let mut payload: [u8; 32] = core::array::from_fn(|i| seed.wrapping_mul(29) ^ (i as u8).wrapping_mul(11));
            for kind in [Kind::Account, Kind::Contract] {
                let address = encode(kind, &payload);
                assert_eq!(Some(tail(kind, &payload)), key4(&address[LEN - 4..]));
                let pattern = Pattern::new(kind, "", std::str::from_utf8(&address[LEN - 3..]).unwrap()).unwrap();
                assert!(pattern.tail(tail(kind, &payload)));
            }
            // The other sign of x: one XOR away.
            let before = tail(Kind::Account, &payload);
            payload[31] ^= 0x80;
            assert_eq!(tail(Kind::Account, &payload), before ^ TOP_BIT_TAIL);
        }
    }

    #[test]
    fn pattern_head_agrees_with_full_match() {
        let pattern = Pattern::new(Kind::Account, "G?AB", "").unwrap();
        for seed in 0u32..20_000 {
            let payload: [u8; 32] =
                core::array::from_fn(|i| (seed.wrapping_mul(2654435761) >> (i % 24)) as u8 ^ i as u8);
            let address = encode(Kind::Account, &payload);
            let full = pattern.matches(&address);
            assert_eq!(pattern.head(head(Kind::Account, &payload)), full);
        }
    }
}

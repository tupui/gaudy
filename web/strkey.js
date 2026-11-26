/**
 * Strkey for G and C addresses: base32 of version byte, 32-byte payload and
 * CRC16-XModem of the first 33 bytes (little-endian). 280 bits, 56 characters.
 * Shared by the page (deployer checks, hunt rules) and mock.ts.
 */

export const ALPHABET = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
export const LEN = 56;
export const MAX_PREFIX = 16;
export const MAX_SUFFIX = 12;
export const VERSION = { G: 6 << 3, C: 2 << 3 };

const TABLE = new Uint16Array(256);
for (let i = 0; i < 256; i++) {
  let crc = i << 8;
  for (let b = 0; b < 8; b++) crc = crc & 0x8000 ? ((crc << 1) ^ 0x1021) & 0xffff : (crc << 1) & 0xffff;
  TABLE[i] = crc;
}

export function crc16(bytes, end = bytes.length) {
  let crc = 0;
  for (let i = 0; i < end; i++) crc = ((crc << 8) & 0xffff) ^ TABLE[((crc >> 8) ^ bytes[i]) & 0xff];
  return crc;
}

/** Base32 text to bytes; whole bytes only, `null` on a character outside the alphabet. */
export function decode32(text) {
  const out = new Uint8Array(Math.floor((text.length * 5) / 8));
  let acc = 0, bits = 0, o = 0;
  for (const ch of text) {
    const v = ALPHABET.indexOf(ch);
    if (v < 0) return null;
    acc = ((acc << 5) | v) & 0x1fff;
    bits += 5;
    if (bits >= 8) {
      bits -= 8;
      if (o < out.length) out[o++] = (acc >> bits) & 0xff;
    }
  }
  return out;
}

export function encode32(bytes) {
  let out = '', acc = 0, bits = 0;
  for (const b of bytes) {
    acc = ((acc << 8) | b) & 0x1fff;
    bits += 8;
    while (bits >= 5) {
      bits -= 5;
      out += ALPHABET[(acc >> bits) & 31];
    }
  }
  if (bits > 0) out += ALPHABET[(acc << (5 - bits)) & 31];
  return out;
}

/** The kind ('G' or 'C') of a well-formed address with a valid checksum, else null. */
export function kindOf(address) {
  if (typeof address !== 'string' || address.length !== LEN) return null;
  const raw = decode32(address);
  if (!raw || raw.length !== 35) return null;
  const kind = raw[0] === VERSION.G ? 'G' : raw[0] === VERSION.C ? 'C' : null;
  if (!kind) return null;
  const crc = crc16(raw, 33);
  return raw[33] === (crc & 0xff) && raw[34] === crc >> 8 ? kind : null;
}

/** 35 raw bytes back to an address, with the checksum recomputed. */
export function seal(raw) {
  const crc = crc16(raw, 33);
  raw[33] = crc & 0xff;
  raw[34] = crc >> 8;
  return encode32(raw);
}

/**
 * The hunt rules of crates/vanity/src/layout.rs, for the page to check as the
 * buyer types. The brief is stricter than the Rust on one point: the prefix
 * must start with the address letter (the Rust also takes `?` there).
 * Returns { bits, anchored } or { error, at } where `at` is the bad index in
 * `field`. `anchored`: the prefix fixes character 1, so the server prices the
 * hunt as a match from the first character.
 */
export function checkPattern(kind, prefix, suffix, { maxPrefix = MAX_PREFIX, maxSuffix = MAX_SUFFIX } = {}) {
  if (prefix.length > maxPrefix) return { error: `Prefix is ${maxPrefix} characters at most.`, field: 'prefix', at: maxPrefix };
  if (suffix.length > maxSuffix) return { error: `Suffix is ${maxSuffix} characters at most.`, field: 'suffix', at: maxSuffix };
  for (const [field, text] of [['prefix', prefix], ['suffix', suffix]]) {
    for (let i = 0; i < text.length; i++) {
      if (text[i] !== '?' && !ALPHABET.includes(text[i])) return { error: 'Only A–Z, 2–7 and ? as a wildcard.', field, at: i };
    }
  }
  if (prefix.length && prefix[0] !== kind) return { error: `A prefix starts at the first character: ${kind}.`, field: 'prefix', at: 0 };
  if (prefix.length > 1 && !'ABCD?'.includes(prefix[1])) return { error: 'The second character is A, B, C, D or ?.', field: 'prefix', at: 1 };
  let bits = 0;
  for (let i = 1; i < prefix.length; i++) if (prefix[i] !== '?') bits += i === 1 ? 2 : 5;
  for (const ch of suffix) if (ch !== '?') bits += 5;
  if (!bits) return { error: null, bits: 0 };
  return { bits, anchored: prefix.length > 1 && prefix[1] !== '?' };
}

//! The one source of randomness: the browser's `crypto.getRandomValues`
//! through `getrandom` (natively, the operating system's), with a check.
//!
//! Every key, nonce prefix, salt and escrow nonce is drawn here, and nothing
//! else goes into them: no clock, no seed, no other generator. Lint refuses
//! `getrandom` anywhere else (`clippy.toml`).
//!
//! No check can tell good randomness from bad that looks good. This one
//! refuses a generator that is plainly broken, which would otherwise give
//! keys that can be guessed or that repeat: one whose draws hold few
//! different bytes, such as only zeros, or that starts a draw as it started
//! a recent one. A sound generator is refused less than once in 2^100 draws.
//! There is no fallback: callers stop on a failure or a refusal.

use std::cell::RefCell;

use sha2::{Digest, Sha256};
use thiserror::Error;
use zeroize::Zeroize;

/// The fewest bytes a draw takes, and what recent draws are told apart by.
const START: usize = 16;
/// How many draws are remembered.
const RECENT: usize = 64;

#[derive(Debug, Error, PartialEq, Eq)]
pub enum RandomError {
    #[error("no randomness: {0}")]
    Unavailable(getrandom::Error),
    #[error("the random generator is broken")]
    Broken,
}

/// The recent draws' starts, hashed: a draw may be a key, so none is kept.
#[derive(Default)]
struct Recent {
    starts: Vec<[u8; 32]>,
    next: usize,
}

impl Recent {
    /// Whether `draw` can come from a sound generator. Remembers it.
    fn accepts(&mut self, draw: &[u8]) -> bool {
        let mut seen = [false; 256];
        draw.iter().for_each(|&byte| seen[byte as usize] = true);
        let different = seen.iter().filter(|&&seen| seen).count();
        let start: [u8; 32] = Sha256::digest(&draw[..START]).into();
        let repeats = self.starts.contains(&start);
        if self.starts.len() < RECENT {
            self.starts.push(start);
        } else {
            self.starts[self.next] = start;
            self.next = (self.next + 1) % RECENT;
        }
        // A sound draw of 24 bytes, the shortest here, holds under 6
        // different ones once in 2^103, and a longer one is rarer still.
        4 * different >= draw.len() && !repeats
    }
}

thread_local! {
    static DRAWN: RefCell<Recent> = RefCell::default();
}

/// Fills `out`, of at least 16 bytes, or wipes it and fails.
pub fn fill(out: &mut [u8]) -> Result<(), RandomError> {
    assert!(out.len() >= START, "too short a draw to check");
    #[allow(clippy::disallowed_methods)] // the one place it is used
    let drawn = getrandom::fill(out).map_err(RandomError::Unavailable);
    let checked = drawn.and_then(|()| {
        DRAWN
            .with_borrow_mut(|recent| recent.accepts(out))
            .then_some(())
            .ok_or(RandomError::Broken)
    });
    if checked.is_err() {
        out.zeroize();
    }
    checked
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Each broken generator, by how it gives its `n`th draw of `len` bytes.
    #[test]
    fn broken_generators_are_refused() {
        type Draw = fn(usize, usize) -> u8;
        let sound = |n: usize, at: usize| Sha256::digest([n as u8, (at / 32) as u8])[at % 32];
        assert!((0..200).all(|_| fill(&mut [0; 64]).is_ok()));
        let cases: [(&str, Draw); 5] = [
            ("only zeros", |_, _| 0),
            ("only ones", |_, _| 0xff),
            ("four different bytes", |n, at| ((n + at) % 4) as u8),
            ("the same draw", |_, at| (at * 37) as u8 ^ 0x5a),
            ("the same three draws in turn", |n, at| {
                Sha256::digest([(n % 3) as u8, (at / 32) as u8])[at % 32]
            }),
        ];
        // The sizes drawn: a scalar, a nonce prefix, a salt, an escrow nonce.
        for len in [64, 32, 28, 24] {
            let mut recent = Recent::default();
            let draw = |n| (0..len).map(|at| sound(n, at)).collect::<Vec<u8>>();
            assert!((0..200).all(|n| recent.accepts(&draw(n))), "sound, {len} bytes");
            for (what, byte) in cases {
                let mut recent = Recent::default();
                let accepted = (0..8)
                    .take_while(|&n| recent.accepts(&(0..len).map(|at| byte(n, at)).collect::<Vec<u8>>()))
                    .count();
                let most = if what.contains("three") { 3 } else { 1 };
                assert!(accepted <= most, "{what}, {len} bytes: {accepted} draws accepted");
            }
        }
    }

    /// A scalar drawn, then a nonce prefix: a stuck generator starts both alike.
    #[test]
    fn draws_of_different_sizes_are_told_apart_by_their_start() {
        let stuck: Vec<u8> = (0..64).map(|at| (at * 37) as u8 ^ 0x5a).collect();
        let mut recent = Recent::default();
        assert!(recent.accepts(&stuck));
        assert!(!recent.accepts(&stuck[..32]));
    }
}

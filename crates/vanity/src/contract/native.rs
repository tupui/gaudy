//! The second block of the contract id's SHA-256, one at a time with the
//! CPU's own instructions: what `lanes` does in the browser.

use sha2::block_api::compress256;

/// Counters per [`Plan::run`].
pub const LANES: usize = 1;

pub struct Plan {
    /// The state after block 1.
    mid: [u32; 8],
    block: [u8; 64],
    /// Where the counter is in the block.
    at: usize,
}

impl Plan {
    /// `block` is the second block, and `at` the index of the counter's word.
    pub fn new(mid: [u32; 8], block: &[u8; 64], at: usize) -> Self {
        Self {
            mid,
            block: *block,
            at: 4 * at,
        }
    }

    #[inline(always)]
    pub fn run(&self, counter: u32) -> States {
        let mut block = self.block;
        block[self.at..self.at + 4].copy_from_slice(&counter.to_be_bytes());
        let mut state = self.mid;
        compress256(&mut state, core::slice::from_ref(&block));
        States(state)
    }
}

pub struct States([u32; 8]);

impl States {
    #[inline(always)]
    pub fn word(&self, i: usize) -> [u32; LANES] {
        [self.0[i]]
    }

    pub fn lane(&self, _: usize) -> [u32; 8] {
        self.0
    }
}

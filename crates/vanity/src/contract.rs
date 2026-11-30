//! Contract addresses: `sha256(HashIdPreimage::ContractId {network_id,
//! FromAddress {deployer, salt}})`. Only the deployer can deploy there, so
//! the salt is what we sell.
//!
//! The kernel fixes the first 64-byte SHA-256 block (it holds no salt byte)
//! and pays one compression per candidate. A salt is 28 random bytes and a
//! counter, the block's word 11 (10 for a contract deployer). Natively the
//! CPU's SHA instructions compress one block at a time (`native`); in the
//! browser `lanes` runs four counters at once and starts at the counter's
//! word.

#[cfg(target_arch = "wasm32")]
mod lanes;
#[cfg(not(target_arch = "wasm32"))]
mod native;

#[cfg(target_arch = "wasm32")]
use lanes::{LANES, Plan};
#[cfg(not(target_arch = "wasm32"))]
use native::{LANES, Plan};
use sha2::{Digest, Sha256, block_api::compress256};
use zeroize::Zeroizing;

use crate::grind::{Hit, Secret, Target, Walker};
use crate::layout::{self, Kind};
use crate::random;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash)]
pub enum Deployer {
    Account([u8; 32]),
    Contract([u8; 32]),
}

impl Deployer {
    /// A plain `G…` or `C…`; muxed, secret and other keys are refused.
    pub fn parse(address: &str) -> Option<Self> {
        match layout::decode(address.trim())? {
            (Kind::Account, key) => Some(Self::Account(key)),
            (Kind::Contract, id) => Some(Self::Contract(id)),
        }
    }

    pub fn address(&self) -> String {
        match self {
            Self::Account(k) => layout::encode_string(Kind::Account, k),
            Self::Contract(c) => layout::encode_string(Kind::Contract, c),
        }
    }
}

/// The XDR preimage, written by hand: 112 bytes for an account deployer,
/// 108 for a contract.
fn preimage(network_id: &[u8; 32], deployer: &Deployer, salt: &[u8; 32]) -> Vec<u8> {
    let mut out = Vec::with_capacity(112);
    out.extend_from_slice(&8u32.to_be_bytes()); // ENVELOPE_TYPE_CONTRACT_ID
    out.extend_from_slice(network_id);
    out.extend_from_slice(&0u32.to_be_bytes()); // CONTRACT_ID_PREIMAGE_FROM_ADDRESS
    match deployer {
        Deployer::Account(key) => {
            out.extend_from_slice(&0u32.to_be_bytes()); // SC_ADDRESS_TYPE_ACCOUNT
            out.extend_from_slice(&0u32.to_be_bytes()); // PUBLIC_KEY_TYPE_ED25519
            out.extend_from_slice(key);
        }
        Deployer::Contract(id) => {
            out.extend_from_slice(&1u32.to_be_bytes()); // SC_ADDRESS_TYPE_CONTRACT
            out.extend_from_slice(id);
        }
    }
    out.extend_from_slice(salt);
    out
}

/// The contract id: SHA-256 of the whole [`preimage`], without the kernel's
/// midstate. [`crate::grind::verify`] re-derives every salt with it.
pub fn contract_id(network_id: &[u8; 32], deployer: &Deployer, salt: &[u8; 32]) -> [u8; 32] {
    Sha256::digest(Zeroizing::new(preimage(network_id, deployer, salt)).as_slice()).into()
}

const IV: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

pub struct SaltWalker {
    network_id: [u8; 32],
    deployer: Deployer,
    midstate: [u32; 8],
    /// The second block, its counter zero.
    block: [u8; 64],
    salt_at: usize,
    /// The block as far as it goes without the counter.
    plan: Plan,
    counter: u32,
    batch: usize,
}

impl SaltWalker {
    pub fn new(network_id: [u8; 32], deployer: Deployer, batch: usize) -> Self {
        let pre = preimage(&network_id, &deployer, &[0u8; 32]);
        let mut midstate = IV;
        compress256(&mut midstate, &[pre[..64].try_into().expect("64 bytes")]);
        let mut block = [0u8; 64];
        let tail = &pre[64..];
        block[..tail.len()].copy_from_slice(tail);
        block[tail.len()] = 0x80;
        block[56..].copy_from_slice(&(pre.len() as u64 * 8).to_be_bytes());
        let salt_at = pre.len() - 32 - 64;
        let mut walker = Self {
            network_id,
            deployer,
            midstate,
            block,
            salt_at,
            plan: Plan::new(midstate, &block, (salt_at + 28) / 4),
            counter: 0,
            batch: batch.max(1).next_multiple_of(LANES),
        };
        walker.reseed();
        walker
    }

    fn reseed(&mut self) {
        let counter_at = self.salt_at + 28;
        random::fill(&mut self.block[self.salt_at..counter_at]).expect("OS randomness");
        self.plan = Plan::new(self.midstate, &self.block, counter_at / 4);
        self.counter = 0;
    }

    fn salt(&self, counter: u32) -> [u8; 32] {
        let mut salt: [u8; 32] = self.block[self.salt_at..self.salt_at + 32]
            .try_into()
            .expect("32 bytes");
        salt[28..].copy_from_slice(&counter.to_be_bytes());
        salt
    }

    /// Filters and checks the contract id of `counter`, its final state:
    /// what passed [`Target::may`]. `true` on a hit.
    fn consider(&self, state: [u32; 8], counter: u32, target: &Target, hits: &mut Vec<Hit>) -> bool {
        let mut payload = [0u8; 32];
        for (chunk, word) in payload.chunks_exact_mut(4).zip(state) {
            chunk.copy_from_slice(&word.to_be_bytes());
        }
        let tail = target.tails().then(|| layout::tail(Kind::Contract, &payload));
        if !target.want(layout::head(Kind::Contract, &payload), tail) {
            return false;
        }
        let address = layout::encode(Kind::Contract, &payload);
        let Some(found) = target.check(&address) else {
            return false;
        };
        hits.push(Hit {
            kind: Kind::Contract,
            payload,
            address: String::from_utf8(address.to_vec()).expect("ASCII"),
            secret: Box::new(Secret::Salt {
                salt: self.salt(counter),
                deployer: self.deployer,
                network_id: self.network_id,
            }),
            found,
        });
        true
    }
}

impl Walker for SaltWalker {
    fn batch(&mut self, target: &Target, hits: &mut Vec<Hit>) -> u64 {
        for _ in 0..self.batch / LANES {
            let states = self.plan.run(self.counter);
            // A hash's first and last words are all `may` reads: no checksum yet.
            let (first, last) = (states.word(0), states.word(7));
            let mut hit = false;
            for lane in 0..LANES {
                if target.may(first[lane], Some(last[lane] & 0x3fff)) {
                    let counter = self.counter.wrapping_add(lane as u32);
                    hit |= self.consider(states.lane(lane), counter, target, hits);
                }
            }
            self.counter = self.counter.wrapping_add(LANES as u32);
            // After a hit too, so that a buyer's salt says nothing of the next.
            if hit || self.counter == 0 {
                self.reseed();
            }
        }
        self.batch as u64
    }
}

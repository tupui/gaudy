//! Contract addresses: `sha256(HashIdPreimage::ContractId {network_id,
//! FromAddress {deployer, salt}})`. Only the deployer can deploy there, so
//! the salt is what we sell.
//!
//! The kernel fixes the first 64-byte SHA-256 block (it holds no salt byte)
//! and pays one compression per candidate. A salt is 28 random bytes and a
//! counter, the block's word 11 (10 for a contract deployer). Natively the
//! CPU's SHA instructions compress one block at a time; in the browser
//! [`lanes`] runs four counters at once and starts at the counter's word.

mod lanes;

use lanes::LANES;
use sha2::{Digest, Sha256, block_api::compress256};
use zeroize::Zeroizing;

use crate::grind::{Hit, Matcher, Secret, Walker};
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

pub fn network_id(passphrase: &str) -> [u8; 32] {
    Sha256::digest(passphrase.as_bytes()).into()
}

/// The XDR preimage, written by hand: 112 bytes for an account deployer,
/// 108 for a contract.
pub fn preimage(network_id: &[u8; 32], deployer: &Deployer, salt: &[u8; 32]) -> Vec<u8> {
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

/// The contract id built with `stellar-xdr`, for tests: the reference.
#[cfg(test)]
pub fn contract_id_xdr(network_id: &[u8; 32], deployer: &Deployer, salt: &[u8; 32]) -> [u8; 32] {
    use stellar_xdr::{
        AccountId, ContractId, ContractIdPreimage, ContractIdPreimageFromAddress, Hash, HashIdPreimage,
        HashIdPreimageContractId, Limits, PublicKey, ScAddress, Uint256, WriteXdr,
    };
    let address = match deployer {
        Deployer::Account(key) => ScAddress::Account(AccountId(PublicKey::PublicKeyTypeEd25519(Uint256(*key)))),
        Deployer::Contract(id) => ScAddress::Contract(ContractId(Hash(*id))),
    };
    let preimage = HashIdPreimage::ContractId(HashIdPreimageContractId {
        network_id: Hash(*network_id),
        contract_id_preimage: ContractIdPreimage::Address(ContractIdPreimageFromAddress {
            address,
            salt: Uint256(*salt),
        }),
    });
    let bytes = preimage.to_xdr(Limits::none()).expect("preimage encodes");
    Sha256::digest(bytes).into()
}

const IV: [u32; 8] = [
    0x6a09e667, 0xbb67ae85, 0x3c6ef372, 0xa54ff53a, 0x510e527f, 0x9b05688c, 0x1f83d9ab, 0x5be0cd19,
];

pub struct SaltWalker {
    network_id: [u8; 32],
    deployer: Deployer,
    midstate: [u32; 8],
    block: [u8; 64],
    salt_at: usize,
    counter: u32,
    batch: usize,
    lanes: bool,
    /// With lanes: the block as far as it goes without the counter.
    plan: Option<lanes::Plan>,
}

impl SaltWalker {
    /// Four lanes in the browser, the CPU's SHA instructions elsewhere.
    pub fn new(network_id: [u8; 32], deployer: Deployer, batch: usize) -> Self {
        Self::with_lanes(network_id, deployer, batch, cfg!(target_arch = "wasm32"))
    }

    fn with_lanes(network_id: [u8; 32], deployer: Deployer, batch: usize, lanes: bool) -> Self {
        let pre = preimage(&network_id, &deployer, &[0u8; 32]);
        let mut midstate = IV;
        compress256(&mut midstate, &[pre[..64].try_into().expect("64 bytes")]);
        let mut block = [0u8; 64];
        let tail = &pre[64..];
        block[..tail.len()].copy_from_slice(tail);
        block[tail.len()] = 0x80;
        block[56..].copy_from_slice(&(pre.len() as u64 * 8).to_be_bytes());
        let mut walker = Self {
            network_id,
            deployer,
            midstate,
            block,
            salt_at: pre.len() - 32 - 64,
            counter: 0,
            batch: batch.max(1).next_multiple_of(LANES),
            lanes,
            plan: None,
        };
        walker.reseed();
        walker
    }

    fn reseed(&mut self) {
        let counter_at = self.salt_at + 28;
        random::fill(&mut self.block[self.salt_at..counter_at]).expect("OS randomness");
        self.block[counter_at..counter_at + 4].fill(0);
        self.counter = 0;
        self.plan = self
            .lanes
            .then(|| lanes::Plan::new(self.midstate, &self.block, counter_at / 4));
    }

    fn salt(&self, counter: u32) -> [u8; 32] {
        let mut salt: [u8; 32] = self.block[self.salt_at..self.salt_at + 32]
            .try_into()
            .expect("32 bytes");
        salt[28..].copy_from_slice(&counter.to_be_bytes());
        salt
    }

    /// Filters and checks the contract id of `counter`, its final state:
    /// what passed [`Matcher::may`]. `true` on a hit.
    fn consider(&self, state: [u32; 8], counter: u32, matcher: &dyn Matcher, tails: bool, hits: &mut Vec<Hit>) -> bool {
        let version = (Kind::Contract.version() as u64) << 56;
        let head = version | (state[0] as u64) << 24 | (state[1] as u64) >> 8;
        let mut payload = [0u8; 32];
        for (chunk, word) in payload.chunks_exact_mut(4).zip(state) {
            chunk.copy_from_slice(&word.to_be_bytes());
        }
        let tail = tails.then(|| layout::tail(Kind::Contract, &payload));
        if !matcher.want(head, tail) {
            return false;
        }
        let address = layout::encode(Kind::Contract, &payload);
        let Some(found) = matcher.check(&address) else {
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

/// [`Matcher::may`] of a contract id, from its hash's first and last words:
/// no checksum yet.
#[inline(always)]
fn may(matcher: &dyn Matcher, first: u32, last: u32) -> bool {
    matcher.may(first, Some(last & 0x3fff))
}

impl Walker for SaltWalker {
    fn batch(&mut self, matcher: &dyn Matcher, hits: &mut Vec<Hit>) -> u64 {
        let counter_at = self.salt_at + 28;
        let tails = matcher.tails();
        let mut done = 0;
        while done < self.batch {
            // After a hit, so that a buyer's salt says nothing of the next.
            let mut reseed = false;
            if let Some(plan) = &self.plan {
                let states = plan.run(self.counter);
                let (first, last) = (states.word(0), states.word(7));
                for lane in 0..LANES {
                    if may(matcher, first[lane], last[lane]) {
                        let counter = self.counter.wrapping_add(lane as u32);
                        reseed |= self.consider(states.lane(lane), counter, matcher, tails, hits);
                    }
                }
                self.counter = self.counter.wrapping_add(LANES as u32);
                done += LANES;
            } else {
                self.block[counter_at..counter_at + 4].copy_from_slice(&self.counter.to_be_bytes());
                let mut state = self.midstate;
                compress256(&mut state, core::slice::from_ref(&self.block));
                if may(matcher, state[0], state[7]) {
                    reseed |= self.consider(state, self.counter, matcher, tails, hits);
                }
                self.counter = self.counter.wrapping_add(1);
                done += 1;
            }
            if reseed || self.counter == 0 {
                self.reseed();
            }
        }
        self.batch as u64
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::grind::{Target, verify};
    use crate::layout::Pattern;

    const TESTNET: &str = "Test SDF Network ; September 2015";

    fn deployers() -> [Deployer; 2] {
        let account = Deployer::Account(core::array::from_fn(|i| i as u8 * 3 + 1));
        let contract = Deployer::Contract([7u8; 32]);
        assert_eq!(Deployer::parse(&account.address()), Some(account));
        assert_eq!(Deployer::parse(&contract.address()), Some(contract));
        [account, contract]
    }

    #[test]
    fn hand_preimage_matches_xdr() {
        let id = network_id(TESTNET);
        for deployer in deployers() {
            for s in 0u8..20 {
                let salt = [s; 32];
                let fast: [u8; 32] = Sha256::digest(preimage(&id, &deployer, &salt)).into();
                assert_eq!(fast, contract_id_xdr(&id, &deployer, &salt));
            }
        }
        assert_eq!(preimage(&id, &deployers()[0], &[0; 32]).len(), 112);
        assert_eq!(preimage(&id, &deployers()[1], &[0; 32]).len(), 108);
    }

    #[test]
    fn walker_finds_and_verifies() {
        let hunts = [("C?AB", ""), ("", "XY")];
        for (deployer, lanes) in deployers().into_iter().flat_map(|d| [(d, false), (d, true)]) {
            for (prefix, suffix) in hunts {
                let target = Target {
                    hunts: vec![(1, Pattern::new(Kind::Contract, prefix, suffix).unwrap())],
                    ..Default::default()
                };
                let mut walker = SaltWalker::with_lanes(network_id(TESTNET), deployer, 4096, lanes);
                let mut hits = Vec::new();
                // Enough hits that each lane shows up.
                while hits.len() < 48 {
                    walker.batch(&target, &mut hits);
                }
                for hit in &hits {
                    assert!(hit.address[2..].starts_with(&prefix[2.min(prefix.len())..]));
                    assert!(hit.address.ends_with(suffix));
                    assert!(verify(hit, &target));
                }
            }
        }
    }

    #[test]
    fn verify_refuses_salts_of_another_deployer() {
        let [mine, other] = deployers();
        let id = network_id(TESTNET);
        let hunt = || vec![(1, Pattern::new(Kind::Contract, "C?A", "").unwrap())];
        let target = Target {
            hunts: hunt(),
            scope: Some((mine, id)),
            ..Default::default()
        };
        let mut walker = SaltWalker::new(id, mine, 1024);
        let mut hits = Vec::new();
        while hits.is_empty() {
            walker.batch(&target, &mut hits);
        }
        assert!(verify(&hits[0], &target));
        let theirs = Target {
            hunts: hunt(),
            scope: Some((other, id)),
            ..Default::default()
        };
        assert!(!verify(&hits[0], &theirs));
        let mainnet = Target {
            hunts: hunt(),
            scope: Some((mine, network_id("Public Global Stellar Network ; September 2015"))),
            ..Default::default()
        };
        assert!(!verify(&hits[0], &mainnet));
    }
}

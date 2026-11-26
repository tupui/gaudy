//! Contract addresses: `sha256(HashIdPreimage::ContractId {network_id,
//! FromAddress {deployer, salt}})`. Only the deployer can deploy there, so
//! the salt is what we sell.
//!
//! The kernel fixes the first 64-byte SHA-256 block (it holds no salt byte)
//! and pays one compression per candidate.

use sha2::{Digest, Sha256, block_api::compress256};

use crate::grind::{Hit, Matcher, Secret, Walker};
use crate::layout::{self, Kind};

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
    Sha256::digest(preimage(network_id, deployer, salt)).into()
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
        let mut walker = Self {
            network_id,
            deployer,
            midstate,
            block,
            salt_at: pre.len() - 32 - 64,
            counter: 0,
            batch: batch.max(1),
        };
        walker.reseed();
        walker
    }

    fn reseed(&mut self) {
        getrandom::fill(&mut self.block[self.salt_at..self.salt_at + 28]).expect("OS randomness");
        self.counter = 0;
    }

    fn salt(&self) -> [u8; 32] {
        self.block[self.salt_at..self.salt_at + 32]
            .try_into()
            .expect("32 bytes")
    }
}

impl Walker for SaltWalker {
    fn batch(&mut self, matcher: &dyn Matcher, hits: &mut Vec<Hit>) -> u64 {
        let version = (Kind::Contract.version() as u64) << 56;
        let counter_at = self.salt_at + 28;
        let tails = matcher.tails();
        let mut reseed = false;
        for _ in 0..self.batch {
            self.block[counter_at..counter_at + 4].copy_from_slice(&self.counter.to_be_bytes());
            let mut state = self.midstate;
            compress256(&mut state, core::slice::from_ref(&self.block));
            let head = version | (state[0] as u64) << 24 | (state[1] as u64) >> 8;
            let mut payload = [0u8; 32];
            for (chunk, word) in payload.chunks_exact_mut(4).zip(state) {
                chunk.copy_from_slice(&word.to_be_bytes());
            }
            let tail = tails.then(|| layout::tail(Kind::Contract, &payload));
            if matcher.want(head, tail) {
                let address = layout::encode(Kind::Contract, &payload);
                if let Some(found) = matcher.check(&address) {
                    hits.push(Hit {
                        kind: Kind::Contract,
                        payload,
                        address: String::from_utf8(address.to_vec()).expect("ASCII"),
                        secret: Secret::Salt {
                            salt: self.salt(),
                            deployer: self.deployer,
                            network_id: self.network_id,
                        },
                        found,
                    });
                    reseed = true;
                }
            }
            self.counter = self.counter.wrapping_add(1);
            if self.counter == 0 {
                self.reseed();
            }
        }
        if reseed {
            self.reseed();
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
        for deployer in deployers() {
            let target = Target {
                hunts: vec![(1, Pattern::new(Kind::Contract, "C?AB", "").unwrap())],
                ..Default::default()
            };
            let mut walker = SaltWalker::new(network_id(TESTNET), deployer, 4096);
            let mut hits = Vec::new();
            while hits.is_empty() {
                walker.batch(&target, &mut hits);
            }
            assert!(hits[0].address[2..].starts_with("AB"));
            assert!(verify(&hits[0], &target));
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

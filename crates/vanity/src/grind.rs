//! What a kernel looks for and what it reports.
//!
//! A kernel ([`Walker`]) only reports candidates; whoever runs it re-derives
//! every hit the slow way ([`verify`]) before it leaves, so a kernel bug can
//! lose hits but never sell a wrong key. The core runs no threads: the
//! browser runs kernels in Web Workers, and the CLI on threads.

use crate::contract::{self, Deployer};
use crate::key::VanityKey;
use crate::layout::{self, Kind, LEN, Pattern};
use crate::site::{self, PRICES};
use crate::words::{Tier, WordIndex, WordSpan};
use zeroize::Zeroize;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    /// What the address shows: the hunt's span, then the priciest listed
    /// word at the start and at the end.
    pub spans: Vec<WordSpan>,
    /// The price in stroops: that of its priciest span ([`crate::pricing`]).
    pub price: i64,
    /// Rarity in bits of the priciest span: the expected tries are `2^bits`.
    pub bits: u32,
    /// The hunt this hit answers, if any.
    pub hunt: Option<u64>,
}

/// Words for the feed plus the patterns being hunted. A hunt's find always
/// shows; a word's shows from its tier's bar, which the index holds.
#[derive(Default)]
pub struct Target {
    pub words: Option<WordIndex>,
    pub hunts: Vec<(u64, Pattern)>,
    /// Set for a contract grinder: salts for any other deployer or network
    /// fail [`verify`].
    pub scope: Option<(Deployer, [u8; 32])>,
}

/// What an address is worth, and whether the feed shows it.
pub struct Appraisal {
    pub spans: Vec<WordSpan>,
    pub price: i64,
    pub bits: u32,
    pub shown: bool,
    /// The listed word that sets the price, the last of equals; `None` when
    /// the hunt's span does. A listed word wins over a hunt it ties with.
    pub top: Option<WordSpan>,
}

impl Target {
    /// Prices `address` as found by `hunt`, or by the feed when `None`: the
    /// priciest of the hunt's span and of every listed word it shows, so a
    /// hunt never sells a word below its price. `None` when it shows a denied
    /// word or nothing at all. Finds and quotes ([`crate::quote`]) both
    /// come here, so they always agree.
    pub fn appraise(&self, address: &[u8; LEN], hunt: Option<&Pattern>) -> Option<Appraisal> {
        let words = match &self.words {
            Some(words) => words.find(address)?,
            None => Vec::new(),
        };
        let mut best: Option<(i64, u32)> = None;
        let mut spans = Vec::new();
        if let Some(pattern) = hunt {
            // A `?` lets a hunt spell a denied word the typed pattern hides.
            let shown = pattern
                .spans()
                .into_iter()
                .map(|(start, len)| &address[start..start + len]);
            if shown
                .into_iter()
                .any(|text| site::denied(&String::from_utf8_lossy(text)))
            {
                return None;
            }
            let tier = self.words.as_ref().map_or(Tier::Plain, |w| w.tier_of(pattern));
            let price = PRICES.price(layout::letters(pattern.bits()), pattern.anchored(), tier);
            best = Some((price, pattern.bits()));
            spans.extend(pattern.spans().into_iter().map(|(start, len)| WordSpan {
                start,
                len,
                word: String::from_utf8_lossy(&address[start..start + len]).into_owned(),
                bits: pattern.bits(),
                tier,
            }));
        }
        let mut shown = hunt.is_some();
        let mut top = None;
        // The priciest word at the start and at the end, with its price.
        let mut head: Option<(i64, WordSpan)> = None;
        let mut tail: Option<(i64, WordSpan)> = None;
        for span in words {
            let letters = layout::letters(span.bits);
            let price = PRICES.price(letters, span.start <= 1, span.tier);
            shown |= self.words.as_ref().is_some_and(|w| w.shows(letters, span.tier));
            if Some((price, span.bits)) >= best {
                best = Some((price, span.bits));
                top = Some(span.clone());
            }
            let region = if span.start + span.len == LEN {
                &mut tail
            } else {
                &mut head
            };
            if region.as_ref().is_none_or(|(p, s)| (price, span.bits) > (*p, s.bits)) {
                *region = Some((price, span));
            }
        }
        for (_, span) in head.into_iter().chain(tail) {
            // A listed word over the hunt's own span replaces it: it carries the tier.
            spans.retain(|s| (s.start, s.len) != (span.start, span.len));
            spans.push(span);
        }
        let (price, bits) = best?;
        Some(Appraisal {
            spans,
            price,
            bits,
            shown,
            top,
        })
    }

    /// The first filter, on the least a kernel can know of a payload: its
    /// first 32 bits, and its last 14 ([`layout::end`]) if it has them.
    /// `false` means the candidate cannot match; `true` is worth the whole
    /// payload, for [`Target::want`].
    #[inline(always)]
    pub fn may(&self, first: u32, end: Option<u32>) -> bool {
        let front = layout::front(first);
        let words = self
            .words
            .as_ref()
            .is_some_and(|w| w.head(front) || end.map_or(w.use_suffix(), |end| w.end(end)));
        words
            || self
                .hunts
                .iter()
                .any(|(_, p)| p.front(front) && end.is_none_or(|end| p.end(end)))
    }

    /// The second filter: `head` is [`layout::head`], and `tail` is
    /// [`layout::tail`] if [`Target::tails`] says to compute it. A `G` kernel
    /// asks once for each sign of `x`.
    #[inline(always)]
    pub fn want(&self, head: u64, tail: Option<u64>) -> bool {
        let words = self.words.as_ref().is_some_and(|w| {
            w.head(head)
                || match tail {
                    Some(tail) => w.tail(tail),
                    None => w.use_suffix(),
                }
        });
        words
            || self
                .hunts
                .iter()
                .any(|(_, p)| p.head(head) && tail.is_none_or(|t| p.tail(t)))
    }

    /// Whether [`Target::want`] reads the tail.
    pub fn tails(&self) -> bool {
        self.words.as_ref().is_some_and(WordIndex::use_suffix) || self.hunts.iter().any(|(_, p)| p.has_suffix())
    }

    /// The full decision on the encoded address.
    pub fn check(&self, address: &[u8; LEN]) -> Option<Found> {
        let hunt = self.hunts.iter().find(|(_, p)| p.matches(address));
        let appraisal = self.appraise(address, hunt.map(|(_, p)| p))?;
        appraisal.shown.then(|| Found {
            spans: appraisal.spans,
            price: appraisal.price,
            bits: appraisal.bits,
            hunt: hunt.map(|(id, _)| *id),
        })
    }
}

pub enum Secret {
    Scalar(VanityKey),
    Salt {
        salt: [u8; 32],
        deployer: Deployer,
        network_id: [u8; 32],
    },
}

impl Drop for Secret {
    fn drop(&mut self) {
        if let Secret::Salt { salt, .. } = self {
            salt.zeroize();
        }
    }
}

pub struct Hit {
    pub kind: Kind,
    pub payload: [u8; 32],
    pub address: String,
    /// Boxed, so that moving a hit leaves no copy of its secret behind.
    pub secret: Box<Secret>,
    pub found: Found,
}

pub trait Walker: Send {
    /// One batch: pushes hits, returns how many candidates were tried.
    fn batch(&mut self, target: &Target, hits: &mut Vec<Hit>) -> u64;
}

/// Re-derives a hit from its secret alone, the slow and obvious way, and
/// checks it is what the kernel says it is: same kind, same match, and for
/// a salt the target's own deployer and network.
pub fn verify(hit: &Hit, target: &Target) -> bool {
    let address = match (&*hit.secret, hit.kind) {
        (Secret::Scalar(key), Kind::Account) => {
            if key.public() != hit.payload || key.sign(b"vanity self-check").is_err() {
                return false;
            }
            stellar_strkey::ed25519::PublicKey(hit.payload).to_string()
        }
        (
            Secret::Salt {
                salt,
                deployer,
                network_id,
            },
            Kind::Contract,
        ) => {
            if target.scope.is_some_and(|scope| scope != (*deployer, *network_id))
                || contract::contract_id(network_id, deployer, salt) != hit.payload
            {
                return false;
            }
            stellar_strkey::Contract(hit.payload).to_string()
        }
        _ => return false,
    };
    let encoded = layout::encode(hit.kind, &hit.payload);
    address.as_bytes() == encoded
        && hit.address.as_bytes() == encoded
        && target.check(&encoded).as_ref() == Some(&hit.found)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::key::random_scalar;
    use crate::site::{MAINNET, TESTNET};

    fn key() -> VanityKey {
        VanityKey::new(random_scalar().unwrap()).unwrap()
    }

    /// The hit a right kernel reports for `payload`, and a target it matches.
    fn report(kind: Kind, payload: [u8; 32], secret: Secret, scope: Option<(Deployer, [u8; 32])>) -> (Hit, Target) {
        let address = layout::encode_string(kind, &payload);
        let target = Target {
            hunts: vec![(1, Pattern::new(kind, &address[..4], "").unwrap())],
            scope,
            ..Default::default()
        };
        let found = target.check(address.as_bytes().try_into().unwrap()).unwrap();
        let hit = Hit {
            kind,
            payload,
            address,
            secret: Box::new(secret),
            found,
        };
        (hit, target)
    }

    /// Whatever a kernel reports, only what its secret makes can be sold, and
    /// at its own price.
    #[test]
    fn only_what_a_secret_makes_is_sold() {
        let account = |change: &dyn Fn(&mut Hit)| {
            let key = key();
            let (mut hit, target) = report(Kind::Account, key.public(), Secret::Scalar(key), None);
            change(&mut hit);
            verify(&hit, &target)
        };
        assert!(account(&|_| {}));
        assert!(!account(&|hit| *hit.secret = Secret::Scalar(key())), "another key");
        assert!(!account(
            &|hit| hit.address = layout::encode_string(Kind::Account, &key().public())
        ));
        assert!(!account(&|hit| hit.found.price -= 1), "a lower price");
        assert!(!account(&|hit| hit.kind = Kind::Contract), "another kind");

        let (mine, other) = (Deployer::Account([1; 32]), Deployer::Contract([1; 32]));
        let contract = |scope, change: &dyn Fn(&mut [u8; 32], &mut Deployer)| {
            let (mut salt, mut deployer, network_id) = ([7; 32], mine, TESTNET.id);
            let payload = contract::contract_id(&network_id, &deployer, &salt);
            change(&mut salt, &mut deployer);
            let secret = Secret::Salt {
                salt,
                deployer,
                network_id,
            };
            let (hit, target) = report(Kind::Contract, payload, secret, Some(scope));
            verify(&hit, &target)
        };
        assert!(contract((mine, TESTNET.id), &|_, _| {}));
        assert!(!contract((mine, TESTNET.id), &|salt, _| salt[31] ^= 1), "another salt");
        assert!(!contract((other, TESTNET.id), &|_, deployer| *deployer = other));
        assert!(!contract((other, TESTNET.id), &|_, _| {}), "another deployer's salt");
        assert!(!contract((mine, MAINNET.id), &|_, _| {}), "another network's salt");
    }
}

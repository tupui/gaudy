//! What a kernel looks for, what it reports, and the threads that run it.
//!
//! A kernel ([`Walker`]) only reports candidates; [`Grinder`] re-derives
//! every hit the slow way ([`verify`]) before it leaves, so a kernel bug can
//! lose hits but never sell a wrong key.

use std::sync::{
    Arc, RwLock,
    atomic::{AtomicBool, AtomicU64, Ordering},
};
use std::thread::JoinHandle;

use crate::contract::{self, Deployer};
use crate::key::VanityKey;
use crate::layout::{self, Kind, LEN, Pattern};
use crate::words::{WordIndex, WordSpan};

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Found {
    pub spans: Vec<WordSpan>,
    /// Rarity in bits of the best span: the expected tries are `2^score`.
    pub score: u32,
    /// The hunt this hit answers, if any.
    pub hunt: Option<u64>,
    /// The best span reads from the top: it fixes character 1, right after
    /// the version letter (`GALAXY…`, `GDEGEN…`). Priced at a premium.
    pub anchored: bool,
}

pub trait Matcher: Send + Sync {
    /// Cheap filter on the address head ([`layout::head`]): `false` means
    /// the candidate cannot match.
    fn head(&self, head: u64) -> bool;
    /// The full decision on the encoded address.
    fn check(&self, address: &[u8; LEN]) -> Option<Found>;
    /// For contract targets: the only `(deployer, network_id)` whose salts
    /// may be reported against this matcher.
    fn scope(&self) -> Option<(Deployer, [u8; 32])> {
        None
    }
}

/// Words for the feed plus the patterns being hunted.
#[derive(Default)]
pub struct Target {
    pub words: Option<WordIndex>,
    /// Smallest word score (bits) worth reporting.
    pub min_score: u32,
    /// Smallest score for a word that starts from the first character.
    /// Such words are rarer to the eye than to the grinder, so they get
    /// their own bar.
    pub min_score_anchored: u32,
    pub hunts: Vec<(u64, Pattern)>,
    /// Set for a contract grinder: salts for any other deployer or network
    /// fail [`verify`].
    pub scope: Option<(Deployer, [u8; 32])>,
}

impl Matcher for Target {
    #[inline(always)]
    fn head(&self, head: u64) -> bool {
        self.words.as_ref().is_some_and(|w| w.head(head)) || self.hunts.iter().any(|(_, p)| p.head(head))
    }

    fn check(&self, address: &[u8; LEN]) -> Option<Found> {
        if let Some((id, pattern)) = self.hunts.iter().find(|(_, p)| p.matches(address)) {
            let spans = pattern
                .spans()
                .into_iter()
                .map(|(start, len)| WordSpan {
                    start,
                    len,
                    word: String::from_utf8_lossy(&address[start..start + len]).into_owned(),
                    bits: pattern.bits(),
                })
                .collect();
            return Some(Found {
                spans,
                score: pattern.bits(),
                hunt: Some(*id),
                anchored: pattern.anchored(),
            });
        }
        let spans = self.words.as_ref()?.find(address);
        // A span from the top covers character 1: `GALAXY…` or `GDEGEN…`.
        let top = |s: &WordSpan| s.start <= 1;
        let shown = spans
            .iter()
            .any(|s| s.bits >= self.min_score || top(s) && s.bits >= self.min_score_anchored);
        // The hit is priced by its best span: the most letters, then from the top.
        let best = spans.iter().max_by_key(|s| (layout::letters(s.bits), top(s), s.bits))?;
        shown.then_some(Found {
            score: best.bits,
            anchored: top(best),
            spans,
            hunt: None,
        })
    }

    fn scope(&self) -> Option<(Deployer, [u8; 32])> {
        self.scope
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

pub struct Hit {
    pub kind: Kind,
    pub payload: [u8; 32],
    pub address: String,
    pub secret: Secret,
    pub found: Found,
}

pub trait Walker: Send {
    /// One batch: pushes hits, returns how many candidates were tried.
    fn batch(&mut self, matcher: &dyn Matcher, hits: &mut Vec<Hit>) -> u64;
}

/// Re-derives a hit from its secret alone, the slow and obvious way, and
/// checks it is what the kernel says it is: same kind, same match, and for
/// a salt the matcher's own deployer and network.
pub fn verify(hit: &Hit, matcher: &dyn Matcher) -> bool {
    let address = match (&hit.secret, hit.kind) {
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
            if matcher.scope().is_some_and(|scope| scope != (*deployer, *network_id))
                || contract::contract_id_xdr(network_id, deployer, salt) != hit.payload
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
        && matcher.check(&encoded).as_ref() == Some(&hit.found)
}

/// Walkers on threads, sharing a matcher that can be swapped while running.
pub struct Grinder {
    stop: Arc<AtomicBool>,
    total: Arc<AtomicU64>,
    matcher: Arc<RwLock<Arc<dyn Matcher>>>,
    threads: Vec<JoinHandle<()>>,
}

impl Grinder {
    /// `sink` receives verified hits; returning `false` stops the grinder.
    pub fn start(
        threads: usize,
        matcher: Arc<dyn Matcher>,
        make: impl Fn() -> Box<dyn Walker> + Send + Sync + 'static,
        sink: impl Fn(Hit) -> bool + Send + Sync + 'static,
    ) -> Self {
        let stop = Arc::new(AtomicBool::new(false));
        let total = Arc::new(AtomicU64::new(0));
        let matcher = Arc::new(RwLock::new(matcher));
        let make = Arc::new(make);
        let sink = Arc::new(sink);
        let threads = (0..threads.max(1))
            .map(|_| {
                let (stop, total, matcher, make, sink) =
                    (stop.clone(), total.clone(), matcher.clone(), make.clone(), sink.clone());
                std::thread::spawn(move || {
                    let mut walker = make();
                    let mut hits = Vec::new();
                    while !stop.load(Ordering::Relaxed) {
                        let current = matcher.read().expect("matcher lock").clone();
                        total.fetch_add(walker.batch(&*current, &mut hits), Ordering::Relaxed);
                        for hit in hits.drain(..) {
                            if !verify(&hit, &*current) {
                                eprintln!(
                                    "vanity: kernel reported {} which fails re-derivation; dropped",
                                    hit.address
                                );
                            } else if !sink(hit) {
                                stop.store(true, Ordering::Relaxed);
                            }
                        }
                    }
                })
            })
            .collect();
        Self {
            stop,
            total,
            matcher,
            threads,
        }
    }

    pub fn set_matcher(&self, matcher: Arc<dyn Matcher>) {
        *self.matcher.write().expect("matcher lock") = matcher;
    }

    /// Candidates tried so far.
    pub fn total(&self) -> u64 {
        self.total.load(Ordering::Relaxed)
    }

    pub fn is_stopped(&self) -> bool {
        self.stop.load(Ordering::Relaxed)
    }

    pub fn stop(&self) {
        self.stop.store(true, Ordering::Relaxed);
    }
}

impl Drop for Grinder {
    fn drop(&mut self) {
        self.stop();
        for thread in self.threads.drain(..) {
            let _ = thread.join();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::words::WordIndex;

    fn address(text: &str, at: usize) -> [u8; LEN] {
        let mut a = [b'A'; LEN];
        a[0] = b'G';
        a[at..at + text.len()].copy_from_slice(text.as_bytes());
        a
    }

    #[test]
    fn anchored_words_have_their_own_bar() {
        let target = Target {
            words: Some(WordIndex::new(Kind::Account, ["galaxy", "moonboy"], 5, false)),
            min_score: 30,
            min_score_anchored: 20,
            ..Default::default()
        };
        // GALAXY from the first character: 22 bits, under 30 but anchored.
        let found = target.check(&address("GALAXY", 0)).unwrap();
        assert!(found.anchored);
        assert_eq!(found.score, 22);
        // MOONBOY at character 2: 35 bits, shown, not anchored.
        let found = target.check(&address("MOONBOY", 2)).unwrap();
        assert!(!found.anchored);
        // DEGEN at character 1 reads from the top too, and has the same bar.
        let target = Target {
            words: Some(WordIndex::new(Kind::Account, ["degen"], 5, false)),
            min_score: 30,
            min_score_anchored: 22,
            ..Default::default()
        };
        let found = target.check(&address("DEGEN", 1)).unwrap();
        assert!(found.anchored);
        assert_eq!(found.score, 22);
        assert!(target.check(&address("DEGEN", 2)).is_none());
        // Nothing worth showing.
        assert!(target.check(&address("ZZZZZZ", 2)).is_none());
    }
}

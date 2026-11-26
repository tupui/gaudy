//! The grinders around the vanity core: the shared `G` feed, per-session `C`
//! grinders, hunts and the feed throttle.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Instant;

use vanity::contract::{Deployer, SaltWalker};
use vanity::grind::{Grinder, Hit, Matcher, Target};
use vanity::layout::{Kind, Pattern};
use vanity::words::{DEGEN, WordIndex};
use vanity_fast::FastWalker;

use crate::config::Config;

/// Hunt ids are unique across every grinder.
static NEXT_HUNT: AtomicU64 = AtomicU64::new(1);

/// Hunts per session.
pub const MAX_HUNTS_PER_SESSION: usize = 3;

pub struct WordList {
    pub words: Vec<String>,
    pub min_len: usize,
    pub min_score: u32,
    pub min_score_anchored: u32,
}

impl WordList {
    /// The bundled list plus every file in `WORD_FILES`.
    pub fn load(config: &Config) -> Result<Self, String> {
        let mut words: Vec<String> = DEGEN.lines().map(str::to_string).collect();
        for path in &config.word_files {
            let text = std::fs::read_to_string(path).map_err(|e| format!("WORD_FILES {}: {e}", path.display()))?;
            words.extend(text.lines().map(str::to_string));
        }
        words.retain(|w| !w.trim().is_empty() && !w.trim_start().starts_with('#'));
        Ok(Self {
            words,
            min_len: config.min_word_len,
            min_score: config.min_score,
            min_score_anchored: config.min_score_anchored,
        })
    }

    /// The matcher for `kind` with these hunts. `G` leaves suffix words off
    /// (every candidate would need its full encoding); `C` has them on.
    pub fn target(
        &self,
        kind: Kind,
        hunts: Vec<(u64, Pattern)>,
        scope: Option<(Deployer, [u8; 32])>,
    ) -> Arc<dyn Matcher> {
        let words = WordIndex::new(
            kind,
            self.words.iter().map(String::as_str),
            self.min_len,
            kind == Kind::Contract,
        );
        Arc::new(Target {
            words: Some(words),
            min_score: self.min_score,
            min_score_anchored: self.min_score_anchored,
            hunts,
            scope,
        })
    }
}

pub struct Hunt {
    pub id: u64,
    pub sid: String,
    pub pattern: Pattern,
    pub created: u64,
    /// Finds delivered so far.
    pub found: u32,
}

/// A hunt keeps grinding after its first find, up to this many.
pub const MAX_FINDS: u32 = 20;

/// Where a hunt hit goes, and whether it was the hunt's last.
#[derive(Debug, PartialEq, Eq)]
pub struct Routed {
    pub sid: String,
    pub last: bool,
}

/// The patterns a grinder is hunting, with who asked.
#[derive(Default)]
pub struct HuntBook {
    hunts: Mutex<Vec<Hunt>>,
}

impl HuntBook {
    fn lock(&self) -> std::sync::MutexGuard<'_, Vec<Hunt>> {
        self.hunts.lock().expect("hunt lock")
    }

    pub fn add(&self, sid: &str, pattern: Pattern, now: u64) -> Result<u64, &'static str> {
        let mut hunts = self.lock();
        if hunts.iter().filter(|h| h.sid == sid).count() >= MAX_HUNTS_PER_SESSION {
            return Err("too many hunts for this session");
        }
        let id = NEXT_HUNT.fetch_add(1, Ordering::Relaxed);
        hunts.push(Hunt {
            id,
            sid: sid.to_string(),
            pattern,
            created: now,
            found: 0,
        });
        Ok(id)
    }

    /// Counts a find of hunt `id`. The hunt goes on until [`MAX_FINDS`],
    /// then it is removed and the find is marked as its last.
    pub fn record(&self, id: u64) -> Option<Routed> {
        let mut hunts = self.lock();
        let at = hunts.iter().position(|h| h.id == id)?;
        hunts[at].found += 1;
        let routed = Routed {
            sid: hunts[at].sid.clone(),
            last: hunts[at].found >= MAX_FINDS,
        };
        if routed.last {
            hunts.remove(at);
        }
        Some(routed)
    }

    /// Drops every hunt of a session; how many went.
    pub fn cancel(&self, sid: &str) -> usize {
        let mut hunts = self.lock();
        let before = hunts.len();
        hunts.retain(|h| h.sid != sid);
        before - hunts.len()
    }

    pub fn snapshot(&self) -> Vec<(u64, Pattern)> {
        self.lock().iter().map(|h| (h.id, h.pattern.clone())).collect()
    }

    /// Drops hunts older than `ttl`; the sessions they belonged to.
    pub fn expire(&self, now: u64, ttl: u64) -> Vec<String> {
        let mut hunts = self.lock();
        let mut gone = Vec::new();
        hunts.retain(|h| {
            let keep = now.saturating_sub(h.created) <= ttl;
            if !keep {
                gone.push(h.sid.clone());
            }
            keep
        });
        gone
    }
}

/// Keeps the best few of each window, so a flood of hits becomes a trickle
/// on the feed (every hit stays grabbable in the store either way).
pub struct Throttle<T> {
    top: usize,
    pending: Vec<(u64, T)>,
}

impl<T> Throttle<T> {
    pub fn new(top: usize) -> Self {
        Self {
            top,
            pending: Vec::new(),
        }
    }

    /// `rank` is what a hit is worth: the feed shows the priciest first.
    pub fn push(&mut self, rank: u64, item: T) {
        self.pending.push((rank, item));
        // Bound the window itself.
        if self.pending.len() > 1024 {
            self.pending.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
            self.pending.truncate(self.top);
        }
    }

    /// The best `top` items of the window, highest first; the window resets.
    pub fn take_best(&mut self) -> Vec<T> {
        let mut pending = std::mem::take(&mut self.pending);
        pending.sort_by_key(|(s, _)| std::cmp::Reverse(*s));
        pending.truncate(self.top);
        pending.into_iter().map(|(_, item)| item).collect()
    }
}

/// Wraps what a sink does with a hit, shared by `G` and `C`.
/// `Ok(None)` for a feed hit, `Ok(Some(_))` for a hunt hit, `Err(())` for a
/// hit of a hunt that already ended.
pub fn route_hit(hit: &Hit, book: &HuntBook) -> Result<Option<Routed>, ()> {
    match hit.found.hunt {
        None => Ok(None),
        Some(id) => book.record(id).map(Some).ok_or(()),
    }
}

pub fn g_walker() -> Box<dyn vanity::grind::Walker> {
    Box::new(FastWalker::new(256))
}

/// The shared `G` grinder.
pub struct GEngine {
    pub grinder: Grinder,
    pub book: Arc<HuntBook>,
    words: Arc<WordList>,
    /// keys/sec, as `f64` bits, updated by the sampler.
    rate: AtomicU64,
}

impl GEngine {
    pub fn start(
        threads: usize,
        words: Arc<WordList>,
        book: Arc<HuntBook>,
        sink: impl Fn(Hit) -> bool + Send + Sync + 'static,
    ) -> Arc<Self> {
        let grinder = Grinder::start(threads, words.target(Kind::Account, vec![], None), g_walker, sink);
        Arc::new(Self {
            grinder,
            book,
            words,
            rate: AtomicU64::new(0f64.to_bits()),
        })
    }

    pub fn refresh(&self) {
        self.grinder
            .set_matcher(self.words.target(Kind::Account, self.book.snapshot(), None));
    }

    pub fn set_rate(&self, keys_per_sec: f64) {
        self.rate.store(keys_per_sec.to_bits(), Ordering::Relaxed);
    }

    pub fn rate(&self) -> f64 {
        f64::from_bits(self.rate.load(Ordering::Relaxed))
    }
}

/// Threads one `C` session uses.
pub const C_THREADS: usize = 2;
/// How long a `C` session grinds before it is cut off.
pub const C_SESSION_SECS: u64 = 900;

pub struct CSession {
    pub grinder: Grinder,
    pub book: Arc<HuntBook>,
    pub deployer: Deployer,
    network_id: [u8; 32],
    words: Arc<WordList>,
    started: Instant,
}

impl CSession {
    pub fn start(
        words: Arc<WordList>,
        book: Arc<HuntBook>,
        network_id: [u8; 32],
        deployer: Deployer,
        sink: impl Fn(Hit) -> bool + Send + Sync + 'static,
    ) -> Arc<Self> {
        let grinder = Grinder::start(
            C_THREADS,
            words.target(Kind::Contract, vec![], Some((deployer, network_id))),
            move || Box::new(SaltWalker::new(network_id, deployer, 4096)),
            sink,
        );
        Arc::new(Self {
            grinder,
            book,
            deployer,
            network_id,
            words,
            started: Instant::now(),
        })
    }

    pub fn refresh(&self) {
        self.grinder.set_matcher(self.words.target(
            Kind::Contract,
            self.book.snapshot(),
            Some((self.deployer, self.network_id)),
        ));
    }

    pub fn rate(&self) -> f64 {
        let secs = self.started.elapsed().as_secs_f64();
        if secs < 1.0 {
            0.0
        } else {
            self.grinder.total() as f64 / secs
        }
    }

    pub fn age_secs(&self) -> u64 {
        self.started.elapsed().as_secs()
    }
}

/// Expected seconds to find a pattern of `bits` at `rate` keys/sec.
pub fn eta_secs(bits: u32, rate: f64) -> f64 {
    2f64.powi(bits as i32) / rate.max(1.0)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn throttle_keeps_the_best_per_window() {
        let mut t = Throttle::new(3);
        for (score, name) in [(10, "a"), (40, "b"), (25, "c"), (30, "d"), (5, "e")] {
            t.push(score, name);
        }
        assert_eq!(t.take_best(), ["b", "d", "c"]);
        assert!(t.take_best().is_empty());
        let mut flood: Throttle<u32> = Throttle::new(3);
        for n in 0..5000u32 {
            flood.push(u64::from(n % 100), n);
        }
        let best = flood.take_best();
        assert_eq!(best.len(), 3);
        assert!(best.iter().all(|n| n % 100 >= 98));
    }

    #[test]
    fn a_hunt_runs_to_its_cap() {
        let book = HuntBook::default();
        let p = Pattern::new(Kind::Account, "GAB", "").unwrap();
        let id = book.add("s", p.clone(), 10).unwrap();
        assert_eq!(book.snapshot().len(), 1);
        for n in 1..=MAX_FINDS {
            let routed = book.record(id).unwrap();
            assert_eq!((routed.sid.as_str(), routed.last), ("s", n == MAX_FINDS));
        }
        assert!(book.record(id).is_none());
        for _ in 0..MAX_HUNTS_PER_SESSION {
            book.add("s", p.clone(), 10).unwrap();
        }
        assert!(book.add("s", p.clone(), 10).is_err());
        assert!(book.add("other", p, 10).is_ok());
        assert!(book.expire(20, 100).is_empty());
        assert_eq!(book.expire(500, 100).len(), MAX_HUNTS_PER_SESSION + 1);
        assert!(book.snapshot().is_empty());
    }

    #[test]
    fn eta_guards_a_zero_rate() {
        assert_eq!(eta_secs(10, 0.0), 1024.0);
        assert_eq!(eta_secs(10, 1024.0), 1.0);
    }

    #[test]
    fn cancel_drops_only_that_sessions_hunts() {
        let book = HuntBook::default();
        let p = || Pattern::new(Kind::Account, "GAB", "").unwrap();
        book.add("me", p(), 1).unwrap();
        book.add("me", p(), 1).unwrap();
        book.add("you", p(), 1).unwrap();
        assert_eq!(book.cancel("me"), 2);
        assert_eq!(book.snapshot().len(), 1);
        assert_eq!(book.cancel("me"), 0);
    }
}

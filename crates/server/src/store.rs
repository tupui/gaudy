//! Hits in memory and the reservation / order state machine.
//!
//! Pure and synchronous: `now` is passed in and nothing here awaits, so the
//! lock is never held across I/O.
//!
//! ```text
//! Available --reserve--> Reserved --take_order--> InFlight --remove--> (gone)
//!     ^                     |                        |  \--mark_unknown--> Unknown --remove/release
//!     +-----release/expiry--+------------release-----+
//! ```
//!
//! A reservation that runs out frees the hit only while it is `Reserved`; an
//! order in flight or unknown is never freed by time, only by a verdict.

use std::collections::{HashMap, VecDeque};
use std::sync::Mutex;

use vanity::grind::{Hit, Secret};
use vanity::handover::Offer;
use vanity::layout::Kind;
use vanity::words::WordSpan;

/// Available feed hits allowed per top word.
pub const WORD_CAP: usize = 3;

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Phase {
    Available,
    Reserved { order: String, until: u64 },
    InFlight { order: String },
    Unknown { order: String, max_time: u64 },
}

struct Entry {
    hit: Hit,
    owner: Option<String>,
    created: u64,
    phase: Phase,
    offer: Option<Offer>,
    wallet: Option<[u8; 32]>,
    tx_hash: Option<String>,
    price: i64,
}

/// What the feed shows of a hit.
#[derive(Clone, Debug)]
pub struct HitView {
    pub address: String,
    pub kind: Kind,
    pub words: Vec<WordSpan>,
    pub score: u32,
    pub anchored: bool,
}

#[derive(Debug, PartialEq, Eq)]
pub enum Reject {
    NotFound,
    /// Reserved or being sold already.
    Sniped,
    /// A hunt or `C` hit that belongs to another session.
    Forbidden,
}

#[derive(Debug, PartialEq, Eq)]
pub enum TakeError {
    UnknownOrder,
    Expired,
    /// Already taken: signed once, never twice.
    Busy,
}

pub struct Taken {
    pub address: String,
    pub kind: Kind,
    pub offer: Offer,
    pub wallet: [u8; 32],
}

pub struct Pending {
    pub address: String,
    pub kind: Kind,
    pub order: String,
    pub max_time: u64,
    pub wallet: [u8; 32],
    pub tx_hash: String,
    pub price: i64,
}

#[derive(Default)]
struct Inner {
    hits: HashMap<String, Entry>,
    /// Insertion order, for eviction.
    queue: VecDeque<String>,
    orders: HashMap<String, String>,
}

pub struct Store {
    inner: Mutex<Inner>,
    max_hits: usize,
    max_age: u64,
}

fn view(entry: &Entry) -> HitView {
    HitView {
        address: entry.hit.address.clone(),
        kind: entry.hit.kind,
        words: entry.hit.found.spans.clone(),
        score: entry.hit.found.score,
        anchored: entry.hit.found.anchored,
    }
}

impl Store {
    pub fn new(max_hits: usize, max_age_secs: u64) -> Self {
        Self {
            inner: Mutex::default(),
            max_hits,
            max_age: max_age_secs,
        }
    }

    fn lock(&self) -> std::sync::MutexGuard<'_, Inner> {
        self.inner.lock().expect("store lock")
    }

    /// Keeps the hit (and its secret) and returns what the feed shows.
    pub fn insert(&self, hit: Hit, owner: Option<String>, now: u64) -> HitView {
        let mut inner = self.lock();
        let address = hit.address.clone();
        let entry = Entry {
            hit,
            owner,
            created: now,
            phase: Phase::Available,
            offer: None,
            wallet: None,
            tx_hash: None,
            price: 0,
        };
        let shown = view(&entry);
        if inner.hits.insert(address.clone(), entry).is_none() {
            inner.queue.push_back(address);
        }
        Self::evict(&mut inner, self.max_hits, self.max_age, now);
        shown
    }

    /// Drops the oldest hits that nobody is buying until both bounds hold.
    fn evict(inner: &mut Inner, max_hits: usize, max_age: u64, now: u64) {
        let mut keep = VecDeque::with_capacity(inner.queue.len());
        let mut over = inner.hits.len().saturating_sub(max_hits);
        while let Some(address) = inner.queue.pop_front() {
            let Some(entry) = inner.hits.get(&address) else {
                continue;
            };
            let old = now.saturating_sub(entry.created) > max_age;
            if entry.phase == Phase::Available && (old || over > 0) {
                over = over.saturating_sub(1);
                inner.hits.remove(&address);
            } else {
                keep.push_back(address);
            }
        }
        inner.queue = keep;
    }

    /// Frees reservations that ran out, then applies the bounds.
    pub fn sweep(&self, now: u64) {
        let mut inner = self.lock();
        let expired: Vec<String> = inner
            .hits
            .iter()
            .filter(|(_, e)| matches!(e.phase, Phase::Reserved { until, .. } if now >= until))
            .map(|(a, _)| a.clone())
            .collect();
        for address in expired {
            Self::release_inner(&mut inner, &address);
        }
        Self::evict(&mut inner, self.max_hits, self.max_age, now);
    }

    #[cfg(test)]
    pub fn len(&self) -> usize {
        self.lock().hits.len()
    }

    pub fn view(&self, address: &str) -> Option<HitView> {
        self.lock().hits.get(address).map(view)
    }

    /// Whether a feed hit (no owner) may join the shop: at most
    /// [`WORD_CAP`] available hits share the same top word.
    pub fn admit(&self, hit: &Hit) -> bool {
        let Some(word) = hit.found.spans.first().map(|s| &s.word) else {
            return true;
        };
        let inner = self.lock();
        let same = inner
            .hits
            .values()
            .filter(|e| e.owner.is_none() && e.phase == Phase::Available)
            .filter(|e| e.hit.found.spans.first().is_some_and(|s| &s.word == word))
            .count();
        same < WORD_CAP
    }

    /// The live offer this wallet already holds on `address`, if any: a
    /// buyer who cancelled in the wallet and grabs again gets it back.
    pub fn offer_for(
        &self,
        address: &str,
        sid: Option<&str>,
        wallet: &[u8; 32],
        now: u64,
    ) -> Option<(String, String, u64)> {
        let inner = self.lock();
        let e = inner.hits.get(address)?;
        if e.owner.is_some() && e.owner.as_deref() != sid {
            return None;
        }
        match (&e.phase, &e.offer, &e.wallet) {
            (Phase::Reserved { order, until }, Some(offer), Some(w)) if w == wallet && now < *until => {
                Some((order.clone(), offer.unsigned_xdr.clone(), *until))
            }
            _ => None,
        }
    }

    /// This session's own hunt hits still for sale, oldest first: a stream
    /// that reconnects gets them again, and the page shows the last one.
    pub fn owned_available(&self, sid: &str) -> Vec<HitView> {
        let inner = self.lock();
        let mut mine: Vec<&Entry> = inner
            .hits
            .values()
            .filter(|e| e.owner.as_deref() == Some(sid) && e.phase == Phase::Available)
            .collect();
        mine.sort_by_key(|e| e.created);
        mine.into_iter().map(view).collect()
    }

    /// The best available hits the session may see, highest `rank` (the
    /// price) first, then the newest.
    pub fn best_available(&self, sid: Option<&str>, n: usize, rank: impl Fn(&HitView) -> i64) -> Vec<HitView> {
        let inner = self.lock();
        let mut shown: Vec<(i64, u64, HitView)> = inner
            .hits
            .values()
            .filter(|e| e.phase == Phase::Available && (e.owner.is_none() || e.owner.as_deref() == sid))
            .map(|e| {
                let v = view(e);
                (rank(&v), e.created, v)
            })
            .collect();
        shown.sort_by(|a, b| b.0.cmp(&a.0).then(b.1.cmp(&a.1)));
        shown.into_iter().take(n).map(|(_, _, v)| v).collect()
    }

    fn visible(entry: &Entry, sid: Option<&str>, now: u64) -> Result<(), Reject> {
        if entry.owner.is_some() && entry.owner.as_deref() != sid {
            return Err(Reject::Forbidden);
        }
        match entry.phase {
            Phase::Available => Ok(()),
            Phase::Reserved { until, .. } if now >= until => Ok(()),
            _ => Err(Reject::Sniped),
        }
    }

    /// The hit's kind if the session may grab it right now.
    pub fn grabbable(&self, address: &str, sid: Option<&str>, now: u64) -> Result<Kind, Reject> {
        let inner = self.lock();
        let entry = inner.hits.get(address).ok_or(Reject::NotFound)?;
        Self::visible(entry, sid, now).map(|_| entry.hit.kind)
    }

    /// Reserves for `order` until `until`. Of two concurrent callers one wins.
    pub fn reserve(&self, address: &str, sid: Option<&str>, order: &str, until: u64, now: u64) -> Result<Kind, Reject> {
        let mut inner = self.lock();
        let entry = inner.hits.get(address).ok_or(Reject::NotFound)?;
        Self::visible(entry, sid, now)?;
        Self::release_inner(&mut inner, address);
        let entry = inner.hits.get_mut(address).expect("checked");
        entry.phase = Phase::Reserved {
            order: order.to_string(),
            until,
        };
        let kind = entry.hit.kind;
        inner.orders.insert(order.to_string(), address.to_string());
        Ok(kind)
    }

    pub fn set_offer(&self, address: &str, order: &str, offer: Offer, wallet: [u8; 32]) -> bool {
        let mut inner = self.lock();
        match inner.hits.get_mut(address) {
            Some(e) if matches!(&e.phase, Phase::Reserved { order: o, .. } if o == order) => {
                e.offer = Some(offer);
                e.wallet = Some(wallet);
                true
            }
            _ => false,
        }
    }

    fn release_inner(inner: &mut Inner, address: &str) {
        if let Some(e) = inner.hits.get_mut(address) {
            let order = match &e.phase {
                Phase::Reserved { order, .. } | Phase::InFlight { order } | Phase::Unknown { order, .. } => {
                    Some(order.clone())
                }
                Phase::Available => None,
            };
            e.phase = Phase::Available;
            e.offer = None;
            e.wallet = None;
            e.tx_hash = None;
            if let Some(order) = order {
                inner.orders.remove(&order);
            }
        }
    }

    /// Releases only if `order` still holds the hit, so a stale handler
    /// cannot free someone else's reservation.
    pub fn release_order(&self, address: &str, order: &str) {
        let mut inner = self.lock();
        let holds = inner.hits.get(address).is_some_and(|e| {
            matches!(&e.phase, Phase::Reserved { order: o, .. } | Phase::InFlight { order: o } | Phase::Unknown { order: o, .. } if o == order)
        });
        if holds {
            Self::release_inner(&mut inner, address);
        }
    }

    /// Takes the offer out for signing: exactly once per order.
    pub fn take_order(&self, order: &str, now: u64) -> Result<Taken, TakeError> {
        let mut inner = self.lock();
        let address = inner.orders.get(order).cloned().ok_or(TakeError::UnknownOrder)?;
        let entry = inner.hits.get_mut(&address).ok_or(TakeError::UnknownOrder)?;
        match entry.phase.clone() {
            Phase::Reserved { order: o, until } if o == order => {
                if now >= until {
                    Self::release_inner(&mut inner, &address);
                    return Err(TakeError::Expired);
                }
                let (Some(offer), Some(wallet)) = (entry.offer.take(), entry.wallet) else {
                    return Err(TakeError::Busy);
                };
                entry.phase = Phase::InFlight { order: o };
                Ok(Taken {
                    address,
                    kind: entry.hit.kind,
                    offer,
                    wallet,
                })
            }
            Phase::InFlight { .. } | Phase::Unknown { .. } => Err(TakeError::Busy),
            _ => Err(TakeError::UnknownOrder),
        }
    }

    /// Where an order stands, if the store still knows it.
    pub fn order_status(&self, order: &str) -> Option<&'static str> {
        let inner = self.lock();
        let address = inner.orders.get(order)?;
        match inner.hits.get(address)?.phase {
            Phase::Reserved { .. } => Some("reserved"),
            Phase::InFlight { .. } => Some("pending"),
            Phase::Unknown { .. } => Some("pending"),
            Phase::Available => None,
        }
    }

    pub fn set_tx_hash(&self, address: &str, tx_hash: &str, price: i64) {
        if let Some(e) = self.lock().hits.get_mut(address) {
            e.tx_hash = Some(tx_hash.to_string());
            e.price = price;
        }
    }

    /// The outcome is not known: keep it locked until `max_time` has passed.
    pub fn mark_unknown(&self, address: &str, max_time: u64) {
        let mut inner = self.lock();
        if let Some(e) = inner.hits.get_mut(address)
            && let Phase::InFlight { order } = e.phase.clone()
        {
            e.phase = Phase::Unknown { order, max_time };
        }
    }

    pub fn unknowns(&self) -> Vec<Pending> {
        let inner = self.lock();
        inner
            .hits
            .values()
            .filter_map(|e| match (&e.phase, e.wallet, &e.tx_hash) {
                (Phase::Unknown { order, max_time }, Some(wallet), Some(tx_hash)) => Some(Pending {
                    address: e.hit.address.clone(),
                    kind: e.hit.kind,
                    order: order.clone(),
                    max_time: *max_time,
                    wallet,
                    tx_hash: tx_hash.clone(),
                    price: e.price,
                }),
                _ => None,
            })
            .collect()
    }

    /// Signs with the vanity scalar of a `G` hit, once it is in flight.
    pub fn sign_vanity(&self, address: &str, hash: &[u8; 32]) -> Result<([u8; 32], [u8; 64]), String> {
        let inner = self.lock();
        let entry = inner.hits.get(address).ok_or("hit is gone")?;
        match &entry.hit.secret {
            Secret::Scalar(key) => Ok((key.public(), key.sign(hash).map_err(|e| e.to_string())?)),
            Secret::Salt { .. } => Err("not an account hit".into()),
        }
    }

    /// Drops the hit and hands it back (its secret dies with it unless used).
    pub fn remove(&self, address: &str) -> Option<Hit> {
        let mut inner = self.lock();
        let entry = inner.hits.remove(address)?;
        inner.queue.retain(|a| a != address);
        if let Phase::Reserved { order, .. } | Phase::InFlight { order } | Phase::Unknown { order, .. } = &entry.phase {
            inner.orders.remove(order);
        }
        Some(entry.hit)
    }

    /// The salt of a `C` hit, for the reveal after payment.
    pub fn salt_of(hit: &Hit) -> Option<[u8; 32]> {
        match &hit.secret {
            Secret::Salt { salt, .. } => Some(*salt),
            Secret::Scalar(_) => None,
        }
    }

    #[cfg(test)]
    pub fn phase(&self, address: &str) -> Option<Phase> {
        self.lock().hits.get(address).map(|e| e.phase.clone())
    }
}

#[cfg(test)]
pub mod tests {
    use vanity::contract::Deployer;
    use vanity::grind::Found;
    use vanity::handover::{PaymentDeal, payment_offer};

    use super::*;

    pub fn salt_hit(n: u8, score: u32) -> Hit {
        let payload = [n; 32];
        Hit {
            kind: Kind::Contract,
            payload,
            address: vanity::layout::encode_string(Kind::Contract, &payload),
            secret: Secret::Salt {
                salt: [n; 32],
                deployer: Deployer::Account([9; 32]),
                network_id: [1; 32],
            },
            found: Found {
                spans: vec![],
                score,
                hunt: None,
                anchored: false,
            },
        }
    }

    fn key(n: u8) -> [u8; 32] {
        ed25519_dalek::SigningKey::from_bytes(&[n; 32])
            .verifying_key()
            .to_bytes()
    }

    fn offer() -> Offer {
        payment_offer(
            &[1; 32],
            &PaymentDeal {
                wallet: key(2),
                wallet_seq: 1,
                payee: key(3),
                item: key(4),
                price: 10,
                fee_per_op: 100,
                max_time: 200,
            },
        )
        .unwrap()
    }

    fn reserved(store: &Store, address: &str, order: &str, until: u64) {
        store.reserve(address, None, order, until, 100).unwrap();
        assert!(store.set_offer(address, order, offer(), [2; 32]));
    }

    #[test]
    fn two_grabs_one_wins() {
        let store = Store::new(10, 1800);
        let a = store.insert(salt_hit(1, 20), None, 100).address;
        assert_eq!(store.reserve(&a, None, "o1", 220, 100), Ok(Kind::Contract));
        assert_eq!(store.reserve(&a, None, "o2", 220, 101), Err(Reject::Sniped));
        assert_eq!(store.grabbable(&a, None, 101), Err(Reject::Sniped));
        assert_eq!(store.reserve("nope", None, "o3", 220, 101), Err(Reject::NotFound));
        // The reservation ran out: the next grab takes it, and the old order is dead.
        assert_eq!(store.reserve(&a, None, "o3", 400, 220), Ok(Kind::Contract));
        assert_eq!(store.take_order("o1", 221).err(), Some(TakeError::UnknownOrder));
    }

    #[test]
    fn owned_hits_belong_to_their_session() {
        let store = Store::new(10, 1800);
        let a = store.insert(salt_hit(1, 20), Some("me".into()), 100).address;
        assert_eq!(store.reserve(&a, Some("you"), "o", 220, 100), Err(Reject::Forbidden));
        assert_eq!(store.reserve(&a, None, "o", 220, 100), Err(Reject::Forbidden));
        assert_eq!(store.reserve(&a, Some("me"), "o", 220, 100), Ok(Kind::Contract));
        assert!(store.best_available(Some("you"), 5, |v| i64::from(v.score)).is_empty());
    }

    #[test]
    fn an_offer_is_taken_once() {
        let store = Store::new(10, 1800);
        let a = store.insert(salt_hit(1, 20), None, 100).address;
        reserved(&store, &a, "o", 220);
        assert!(store.take_order("o", 150).is_ok());
        assert_eq!(store.take_order("o", 150).err(), Some(TakeError::Busy));
        assert_eq!(store.phase(&a), Some(Phase::InFlight { order: "o".into() }));
        assert_eq!(store.take_order("zzz", 150).err(), Some(TakeError::UnknownOrder));
    }

    #[test]
    fn an_expired_order_frees_the_hit() {
        let store = Store::new(10, 1800);
        let a = store.insert(salt_hit(1, 20), None, 100).address;
        reserved(&store, &a, "o", 220);
        assert_eq!(store.take_order("o", 220).err(), Some(TakeError::Expired));
        assert_eq!(store.phase(&a), Some(Phase::Available));
        assert_eq!(store.take_order("o", 221).err(), Some(TakeError::UnknownOrder));
    }

    #[test]
    fn time_never_frees_an_order_in_flight() {
        let store = Store::new(10, 1800);
        let a = store.insert(salt_hit(1, 20), None, 100).address;
        reserved(&store, &a, "o", 220);
        store.take_order("o", 150).unwrap();
        store.sweep(5000);
        assert!(matches!(store.phase(&a), Some(Phase::InFlight { .. })));
        store.set_tx_hash(&a, "abcd", 10);
        store.mark_unknown(&a, 220);
        store.sweep(9000);
        assert!(matches!(store.phase(&a), Some(Phase::Unknown { .. })));
        assert_eq!(store.unknowns().len(), 1);
        assert_eq!(store.reserve(&a, None, "x", 300, 9000), Err(Reject::Sniped));
        store.release_order(&a, "wrong");
        assert!(matches!(store.phase(&a), Some(Phase::Unknown { .. })));
        store.release_order(&a, "o");
        assert_eq!(store.phase(&a), Some(Phase::Available));
    }

    #[test]
    fn sweep_frees_lapsed_reservations() {
        let store = Store::new(10, 1800);
        let a = store.insert(salt_hit(1, 20), None, 100).address;
        reserved(&store, &a, "o", 220);
        store.sweep(219);
        assert!(matches!(store.phase(&a), Some(Phase::Reserved { .. })));
        store.sweep(220);
        assert_eq!(store.phase(&a), Some(Phase::Available));
    }

    #[test]
    fn eviction_spares_hits_in_a_sale() {
        let store = Store::new(3, 1800);
        let a = store.insert(salt_hit(1, 20), None, 100).address;
        reserved(&store, &a, "o", 5000);
        for n in 2..=6 {
            store.insert(salt_hit(n, 20), None, 100);
        }
        assert_eq!(store.len(), 3);
        assert!(store.view(&a).is_some());
        // Old hits age out, the reserved one stays.
        store.sweep(100 + 1801);
        assert_eq!(store.len(), 1);
        assert!(store.view(&a).is_some());
    }

    #[test]
    fn remove_ends_the_order() {
        let store = Store::new(10, 1800);
        let a = store.insert(salt_hit(1, 20), None, 100).address;
        reserved(&store, &a, "o", 220);
        let hit = store.remove(&a).unwrap();
        assert_eq!(Store::salt_of(&hit), Some([1; 32]));
        assert_eq!(store.take_order("o", 101).err(), Some(TakeError::UnknownOrder));
        assert!(store.remove(&a).is_none());
    }

    #[test]
    fn best_available_sorts_by_rank() {
        let store = Store::new(10, 1800);
        store.insert(salt_hit(1, 20), None, 100);
        let best = store.insert(salt_hit(2, 40), None, 100).address;
        let low = store.insert(salt_hit(3, 30), None, 100).address;
        let score = |v: &HitView| i64::from(v.score);
        assert_eq!(store.best_available(None, 2, score)[0].address, best);
        assert_eq!(store.best_available(None, 2, score).len(), 2);
        // The rank decides, not the score.
        let inverse = |v: &HitView| -i64::from(v.score);
        assert_ne!(store.best_available(None, 1, inverse)[0].address, low);
        assert_ne!(store.best_available(None, 1, inverse)[0].address, best);
    }

    #[test]
    fn a_common_word_is_capped() {
        let store = Store::new(100, 1800);
        let worded = |n: u8| {
            let mut hit = salt_hit(n, 20);
            hit.found.spans = vec![WordSpan {
                start: 2,
                len: 4,
                word: "MOON".into(),
                bits: 20,
            }];
            hit
        };
        for n in 0..WORD_CAP as u8 {
            let hit = worded(n + 1);
            assert!(store.admit(&hit));
            store.insert(hit, None, 100);
        }
        assert!(!store.admit(&worded(99)));
        assert!(store.admit(&salt_hit(98, 20)));
    }

    #[test]
    fn own_hunt_hits_are_listed_for_their_session_only() {
        let store = Store::new(100, 1800);
        let mine = store.insert(salt_hit(1, 20), Some("me".into()), 100).address;
        store.insert(salt_hit(2, 20), Some("you".into()), 100);
        store.insert(salt_hit(3, 20), None, 100);
        let listed: Vec<String> = store.owned_available("me").into_iter().map(|v| v.address).collect();
        assert_eq!(listed, vec![mine]);
    }
}

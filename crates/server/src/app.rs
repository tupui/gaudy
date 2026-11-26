//! The running server: grinders, the feed, background tasks, startup.

use std::collections::HashMap;
use std::sync::atomic::Ordering;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::sync::{broadcast, mpsc};
use vanity::contract::network_id;
use vanity::grind::Hit;

use crate::config::Config;
use crate::core::{Core, Db, now};
use crate::engine::{CSession, GEngine, HuntBook, Throttle, WordList, route_hit};
use crate::orders::reconcile;
use crate::rpc::{Chain, HttpChain};
use crate::store::{HitView, Store};

pub const BUFFER_HITS: usize = 5000;
pub const BUFFER_SECS: u64 = 30 * 60;
const FEED_WINDOW: Duration = Duration::from_millis(250);
const FEED_TOP: usize = 3;

#[derive(Clone, Debug)]
pub struct FeedMsg {
    /// `hit`, `hunt`, `hunt_end`, `rate` or `gone`.
    pub event: &'static str,
    /// Set for `hunt`: the only session that gets it.
    pub sid: Option<String>,
    pub data: String,
}

pub struct App {
    pub core: Arc<Core>,
    pub g: Arc<GEngine>,
    pub words: Arc<WordList>,
    pub feed: broadcast::Sender<FeedMsg>,
    pub csessions: Mutex<HashMap<String, Arc<CSession>>>,
}

/// Tells one session its hunt is over: `max_finds` or `expired`.
fn hunt_end(sid: String, reason: &str) -> FeedMsg {
    FeedMsg {
        event: "hunt_end",
        sid: Some(sid),
        data: serde_json::json!({ "reason": reason }).to_string(),
    }
}

/// Opens everything and starts the background work.
pub async fn start(config: Config) -> Result<Arc<App>, String> {
    let chain: Arc<dyn Chain> = Arc::new(HttpChain::new(config.rpc_urls.clone()));

    let reported = chain
        .network_passphrase()
        .await
        .map_err(|e| format!("cannot reach Stellar RPC: {e}"))?;
    if reported != config.passphrase {
        return Err(format!(
            "RPC serves '{reported}' but the server is set to '{}'",
            config.passphrase
        ));
    }
    // A payment to an account that does not exist fails, and so would every sale.
    if chain.account(&config.pay_to).await?.is_none() {
        let address = stellar_strkey::ed25519::PublicKey(config.pay_to);
        return Err(format!(
            "the PAY_TO account {address} does not exist on {}",
            config.network.name()
        ));
    }
    let ledger = chain.latest_ledger().await?;

    let words = Arc::new(WordList::load(&config)?);
    let core = Arc::new(Core {
        network_id: network_id(&config.passphrase),
        db: Db::open(&config.db_path)?,
        store: Store::new(BUFFER_HITS, BUFFER_SECS),
        base_reserve: ledger.base_reserve.into(),
        poll_every: Duration::from_secs(1),
        poll_for: Duration::from_secs(40),
        gone: broadcast::channel(256).0,
        oracle: crate::oracle::EurRate::from_config(&config, chain.clone()),
        chain,
        config,
    });

    let (feed, _) = broadcast::channel(1024);
    // A hit, the session it belongs to (a hunt) and whether it ended that hunt.
    let (arrivals_tx, mut arrivals) = mpsc::unbounded_channel::<(HitView, Option<String>, bool)>();
    let book = Arc::new(HuntBook::default());
    let sink = {
        let (core, book) = (core.clone(), book.clone());
        move |hit: Hit| {
            // Runs on a grinder thread: store, then a non-blocking send.
            let Ok(routed) = route_hit(&hit, &book) else {
                return true;
            };
            // A common word must not crowd the shop: a few of each at a time.
            if routed.is_none() && !core.store.admit(&hit) {
                return true;
            }
            let last = routed.as_ref().is_some_and(|r| r.last);
            let owner = routed.map(|r| r.sid);
            let view = core.store.insert(hit, owner.clone(), now());
            let _ = arrivals_tx.send((view, owner, last));
            true
        }
    };
    let g = GEngine::start(core.config.threads, words.clone(), book, sink);
    let app = Arc::new(App {
        core,
        g,
        words,
        feed,
        csessions: Mutex::new(HashMap::new()),
    });

    // Tells every viewer when an address leaves the shop.
    tokio::spawn({
        let app = app.clone();
        let mut gone = app.core.gone.subscribe();
        async move {
            loop {
                match gone.recv().await {
                    Ok(address) => {
                        let data = serde_json::json!({ "address": address }).to_string();
                        let _ = app.feed.send(FeedMsg {
                            event: "gone",
                            sid: None,
                            data,
                        });
                    }
                    Err(broadcast::error::RecvError::Lagged(_)) => continue,
                    Err(broadcast::error::RecvError::Closed) => break,
                }
            }
        }
    });

    // Tells the feed about hits: the best few per window, hunts at once.
    tokio::spawn({
        let app = app.clone();
        async move {
            let mut throttle: Throttle<String> = Throttle::new(FEED_TOP);
            let mut tick = tokio::time::interval(FEED_WINDOW);
            loop {
                tokio::select! {
                    Some((view, owner, last)) = arrivals.recv() => {
                        let data = app.core.hit_json(&view).to_string();
                        match owner {
                            Some(sid) => {
                                let _ = app.feed.send(FeedMsg { event: "hunt", sid: Some(sid.clone()), data });
                                // The hunt goes on; only its last find ends it.
                                if last {
                                    app.g.refresh();
                                    let _ = app.feed.send(hunt_end(sid, "max_finds"));
                                }
                            }
                            None => throttle.push(app.core.price(view.kind, view.score, view.anchored) as u64, data),
                        }
                    }
                    _ = tick.tick() => {
                        for data in throttle.take_best() {
                            let _ = app.feed.send(FeedMsg { event: "hit", sid: None, data });
                        }
                    }
                }
            }
        }
    });

    // Rate, base reserve, reservations, hunts, unknown orders.
    tokio::spawn({
        let app = app.clone();
        async move {
            let mut tick = tokio::time::interval(Duration::from_secs(1));
            let (mut last_total, mut last_at, mut secs) = (0u64, std::time::Instant::now(), 0u64);
            loop {
                tick.tick().await;
                secs += 1;
                let total = app.g.grinder.total();
                let dt = last_at.elapsed().as_secs_f64().max(0.001);
                let rate = (total - last_total) as f64 / dt;
                (last_total, last_at) = (total, std::time::Instant::now());
                app.g.set_rate(rate);
                let data = serde_json::json!({"keys_per_sec": rate.round() as u64, "total": total}).to_string();
                let _ = app.feed.send(FeedMsg {
                    event: "rate",
                    sid: None,
                    data,
                });
                if secs % 5 == 0 {
                    app.core.store.sweep(now());
                    let expired = app.g.book.expire(now(), app.core.config.hunt_eta_cap_secs * 2);
                    if !expired.is_empty() {
                        app.g.refresh();
                        for sid in expired {
                            let _ = app.feed.send(hunt_end(sid, "expired"));
                        }
                    }
                    reconcile(&app.core).await;
                }
                if secs % 60 == 0
                    && let Ok(ledger) = app.core.chain.latest_ledger().await
                {
                    app.core.base_reserve.store(ledger.base_reserve, Ordering::Relaxed);
                }
            }
        }
    });
    Ok(app)
}

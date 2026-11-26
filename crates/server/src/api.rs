//! The HTTP surface.

use std::convert::Infallible;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use axum::extract::{Path, Query, State};
use axum::http::{HeaderMap, HeaderValue, StatusCode, header};
use axum::response::sse::{Event, KeepAlive, Sse};
use axum::response::{IntoResponse, Response};
use axum::routing::{get, post};
use axum::{Json, Router};
use futures_core::Stream;
use serde::Deserialize;
use serde_json::{Value, json};
use tokio::sync::{broadcast, mpsc};
use tower_http::services::{ServeDir, ServeFile};
use vanity::contract::Deployer;
use vanity::grind::Hit;
use vanity::layout::{Kind, Pattern};

use crate::app::App;
use crate::core::now;
use crate::engine::{C_SESSION_SECS, CSession, HuntBook, MAX_FINDS, Throttle, eta_secs, route_hit};
use crate::orders::{ApiError, grab, order_status, submit};
use crate::pricing::format_xlm;
use crate::store::HitView;

impl IntoResponse for ApiError {
    fn into_response(self) -> Response {
        (
            StatusCode::from_u16(self.0).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR),
            Json(self.1),
        )
            .into_response()
    }
}

fn bad(status: u16, code: &str, detail: impl ToString) -> ApiError {
    ApiError(status, json!({"error": code, "detail": detail.to_string()}))
}

pub fn router(app: Arc<App>) -> Router {
    let web = app.core.config.web_dir.clone();
    Router::new()
        .route("/config", get(config))
        .route("/feed", get(feed))
        .route("/hunt", post(hunt).delete(cancel_hunt))
        .route("/hunt/quote", post(hunt_quote))
        .route("/grab/{address}", post(grab_handler))
        .route("/orders/{id}", post(order_post).get(order_get))
        // Only the page itself: never the mock, the lockfiles or screenshots.
        .route_service("/", ServeFile::new(web.join("index.html")))
        .route_service("/index.html", ServeFile::new(web.join("index.html")))
        .route_service("/theme.css", ServeFile::new(web.join("theme.css")))
        .route_service("/app.js", ServeFile::new(web.join("app.js")))
        .route_service("/strkey.js", ServeFile::new(web.join("strkey.js")))
        .route_service("/splash.js", ServeFile::new(web.join("splash.js")))
        .route_service("/art-painter.js", ServeFile::new(web.join("art-painter.js")))
        .nest_service("/dist", ServeDir::new(web.join("dist")))
        .nest_service("/assets", ServeDir::new(web.join("assets")))
        .nest_service("/legal", ServeDir::new(web.join("legal")))
        .with_state(app)
}

async fn config(State(app): State<Arc<App>>) -> Json<Value> {
    let c = &app.core.config;
    Json(json!({
        "network": c.network.name(),
        "network_passphrase": c.passphrase,
        "explorer": c.explorer,
        "max_prefix": vanity::layout::MAX_PREFIX,
        "max_suffix": vanity::layout::MAX_SUFFIX,
        "pay_to": stellar_strkey::ed25519::PublicKey(c.pay_to).to_string().as_str(),
        "seller": c.seller,
        "vat_rate": c.vat.map(|v| v.text()),
    }))
}

/// The `sid` cookie, if the request has one.
fn cookie_sid(headers: &HeaderMap) -> Option<String> {
    headers
        .get_all(header::COOKIE)
        .iter()
        .filter_map(|v| v.to_str().ok())
        .flat_map(|v| v.split(';'))
        .filter_map(|kv| kv.trim().strip_prefix("sid="))
        .find(|v| v.len() == 32 && v.bytes().all(|b| b.is_ascii_hexdigit()))
        .map(str::to_string)
}

fn new_sid() -> String {
    let mut b = [0u8; 16];
    getrandom::fill(&mut b).expect("OS randomness");
    hex::encode(b)
}

#[derive(Deserialize)]
struct FeedQuery {
    deployer: Option<String>,
    network: Option<String>,
}

type Sse2 = Sse<std::pin::Pin<Box<dyn Stream<Item = Result<Event, Infallible>> + Send>>>;

async fn feed(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Query(q): Query<FeedQuery>,
) -> Result<Response, ApiError> {
    let existing = cookie_sid(&headers);
    let sid = existing.clone().unwrap_or_else(new_sid);
    let stream: Sse2 = match q.deployer {
        None => global_feed(app, sid.clone()),
        Some(deployer) => {
            if q.network
                .as_deref()
                .is_some_and(|n| n != app.core.config.network.name())
            {
                return Err(bad(
                    400,
                    "wrong_network",
                    format!("this server runs {}", app.core.config.network.name()),
                ));
            }
            let deployer =
                Deployer::parse(&deployer).ok_or_else(|| bad(400, "bad_deployer", "a plain G or C address"))?;
            session_feed(app, sid.clone(), deployer)
        }
    };
    let mut response = stream.keep_alive(KeepAlive::default()).into_response();
    if existing.is_none() {
        let cookie = format!("sid={sid}; Path=/; HttpOnly; SameSite=Lax; Max-Age=86400");
        response
            .headers_mut()
            .append(header::SET_COOKIE, HeaderValue::from_str(&cookie).expect("ascii"));
    }
    Ok(response)
}

fn event(name: &str, data: &str) -> Result<Event, Infallible> {
    Ok(Event::default().event(name).data(data))
}

fn global_feed(app: Arc<App>, sid: String) -> Sse2 {
    let mut rx = app.feed.subscribe();
    let mine = app.core.store.owned_available(&sid);
    let backlog = app
        .core
        .store
        .best_available(None, 10, |v| app.core.price(v.kind, v.score, v.anchored));
    let stream = async_stream::stream! {
        for view in &mine {
            yield event("hunt", &app.core.hit_json(view).to_string());
        }
        for view in &backlog {
            yield event("hit", &app.core.hit_json(view).to_string());
        }
        loop {
            match rx.recv().await {
                Ok(msg) => {
                    if msg.sid.as_deref().is_some_and(|s| s != sid) {
                        continue;
                    }
                    yield event(msg.event, &msg.data);
                }
                Err(broadcast::error::RecvError::Lagged(_)) => continue,
                Err(broadcast::error::RecvError::Closed) => break,
            }
        }
    };
    Sse::new(Box::pin(stream))
}

/// Takes the session out of the registry when its stream ends.
struct SessionGuard {
    app: Arc<App>,
    sid: String,
    session: Arc<CSession>,
}

impl Drop for SessionGuard {
    fn drop(&mut self) {
        let mut sessions = self.app.csessions.lock().expect("sessions lock");
        if sessions.get(&self.sid).is_some_and(|s| Arc::ptr_eq(s, &self.session)) {
            sessions.remove(&self.sid);
        }
    }
}

enum CMsg {
    /// A hunt hit, and whether it ended the hunt.
    Hunt(HitView, bool),
}

fn session_feed(app: Arc<App>, sid: String, deployer: Deployer) -> Sse2 {
    let book = Arc::new(HuntBook::default());
    let (tx, mut rx) = mpsc::unbounded_channel::<CMsg>();
    let pending: Arc<Mutex<Throttle<Hit>>> = Arc::new(Mutex::new(Throttle::new(3)));
    let sink = {
        let (core, book, pending, sid, tx) = (app.core.clone(), book.clone(), pending.clone(), sid.clone(), tx.clone());
        move |hit: Hit| {
            match route_hit(&hit, &book) {
                Err(()) => {}
                Ok(Some(routed)) => {
                    let view = core.store.insert(hit, Some(sid.clone()), now());
                    return tx.send(CMsg::Hunt(view, routed.last)).is_ok();
                }
                Ok(None) => {
                    let rank = core.price(hit.kind, hit.found.score, hit.found.anchored) as u64;
                    pending.lock().expect("pending lock").push(rank, hit);
                }
            }
            !tx.is_closed()
        }
    };
    let session = CSession::start(app.words.clone(), book, app.core.network_id, deployer, sink);
    app.csessions
        .lock()
        .expect("sessions lock")
        .insert(sid.clone(), session.clone());
    let guard = SessionGuard {
        app: app.clone(),
        sid: sid.clone(),
        session: session.clone(),
    };
    let stream = async_stream::stream! {
        let _guard = guard;
        let mut window = tokio::time::interval(Duration::from_millis(250));
        let mut ticks = 0u64;
        loop {
            tokio::select! {
                Some(CMsg::Hunt(view, last)) = rx.recv() => {
                    yield event("hunt", &app.core.hit_json(&view).to_string());
                    if last {
                        session.refresh();
                        yield event("hunt_end", "{\"reason\":\"max_finds\"}");
                    }
                }
                _ = window.tick() => {
                    ticks += 1;
                    let best = pending.lock().expect("pending lock").take_best();
                    for hit in best {
                        let view = app.core.store.insert(hit, Some(sid.clone()), now());
                        yield event("hit", &app.core.hit_json(&view).to_string());
                    }
                    if ticks.is_multiple_of(4) {
                        let data = json!({"keys_per_sec": session.rate().round() as u64, "total": session.grinder.total()});
                        yield event("rate", &data.to_string());
                        if session.age_secs() >= C_SESSION_SECS {
                            yield event("end", "{\"reason\":\"time_cap\"}");
                            break;
                        }
                    }
                }
            }
        }
    };
    Sse::new(Box::pin(stream))
}

#[derive(Deserialize)]
struct HuntBody {
    kind: String,
    prefix: Option<String>,
    suffix: Option<String>,
    deployer: Option<String>,
}

/// A validated hunt: its pattern, the grinder that would run it, and its ETA.
struct Quote {
    kind: Kind,
    pattern: Pattern,
    session: Option<Arc<CSession>>,
    eta: f64,
}

fn quote_of(app: &App, sid: Option<&str>, body: &HuntBody) -> Result<Quote, ApiError> {
    let kind = match body.kind.trim().to_ascii_uppercase().as_str() {
        "G" => Kind::Account,
        "C" => Kind::Contract,
        _ => return Err(bad(400, "bad_kind", "kind is G or C")),
    };
    let pattern = Pattern::new(
        kind,
        body.prefix.as_deref().unwrap_or(""),
        body.suffix.as_deref().unwrap_or(""),
    )
    .map_err(|e| bad(400, "bad_pattern", e))?;
    let session = match kind {
        Kind::Account => None,
        Kind::Contract => {
            let sid = sid.ok_or_else(|| bad(400, "no_session", "open /feed first"))?;
            let session = app
                .csessions
                .lock()
                .expect("sessions lock")
                .get(sid)
                .cloned()
                .ok_or_else(|| bad(409, "no_stream", "open /feed?deployer=... first"))?;
            if let Some(d) = &body.deployer
                && Deployer::parse(d) != Some(session.deployer)
            {
                return Err(bad(
                    400,
                    "wrong_deployer",
                    "the deployer differs from this session's stream",
                ));
            }
            Some(session)
        }
    };
    let rate = session.as_ref().map_or_else(|| app.g.rate(), |s| s.rate());
    if rate <= 0.0 {
        return Err(bad(503, "warming_up", "the grind rate is not measured yet"));
    }
    let eta = eta_secs(pattern.bits(), rate);
    Ok(Quote {
        kind,
        pattern,
        session,
        eta,
    })
}

fn quote_json(app: &App, q: &Quote) -> Value {
    let (bits, anchored) = (q.pattern.bits(), q.pattern.anchored());
    json!({
        "bits": bits,
        "anchored": anchored,
        "eta_secs": q.eta.round() as u64,
        "price": format_xlm(app.core.price(q.kind, bits, anchored)),
        "too_rare": q.eta > app.core.config.hunt_eta_cap_secs as f64,
        "max_finds": MAX_FINDS,
    })
}

/// `POST /hunt/quote`: what a hunt would cost and take, without starting it.
async fn hunt_quote(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Json(body): Json<HuntBody>,
) -> Result<Json<Value>, ApiError> {
    let sid = cookie_sid(&headers);
    let q = quote_of(&app, sid.as_deref(), &body)?;
    Ok(Json(quote_json(&app, &q)))
}

/// `DELETE /hunt`: stops every hunt of this session.
async fn cancel_hunt(State(app): State<Arc<App>>, headers: HeaderMap) -> StatusCode {
    let Some(sid) = cookie_sid(&headers) else {
        return StatusCode::NO_CONTENT;
    };
    if app.g.book.cancel(&sid) > 0 {
        app.g.refresh();
    }
    let session = app.csessions.lock().expect("sessions lock").get(&sid).cloned();
    if let Some(s) = session
        && s.book.cancel(&sid) > 0
    {
        s.refresh();
    }
    StatusCode::NO_CONTENT
}

async fn hunt(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Json(body): Json<HuntBody>,
) -> Result<Json<Value>, ApiError> {
    let sid = cookie_sid(&headers).ok_or_else(|| bad(400, "no_session", "open /feed first"))?;
    let q = quote_of(&app, Some(&sid), &body)?;
    if q.eta > app.core.config.hunt_eta_cap_secs as f64 {
        return Err(ApiError(
            422,
            json!({"error": "too_rare", "bits": q.pattern.bits(), "eta_secs": q.eta.round(), "cap_secs": app.core.config.hunt_eta_cap_secs}),
        ));
    }
    let reply = quote_json(&app, &q);
    let book = q.session.as_ref().map_or(&app.g.book, |s| &s.book);
    book.add(&sid, q.pattern, now())
        .map_err(|e| bad(429, "too_many_hunts", e))?;
    match &q.session {
        Some(s) => s.refresh(),
        None => app.g.refresh(),
    }
    Ok(Json(reply))
}

#[derive(Deserialize)]
struct GrabBody {
    wallet: String,
}

async fn grab_handler(
    State(app): State<Arc<App>>,
    headers: HeaderMap,
    Path(address): Path<String>,
    Json(body): Json<GrabBody>,
) -> Result<Json<Value>, ApiError> {
    grab(&app.core, cookie_sid(&headers).as_deref(), &address, &body.wallet)
        .await
        .map(Json)
}

#[derive(Deserialize)]
struct OrderBody {
    signed_xdr: String,
}

async fn order_post(
    State(app): State<Arc<App>>,
    Path(id): Path<String>,
    Json(body): Json<OrderBody>,
) -> Result<Response, ApiError> {
    // A sale runs to its end on its own task: a buyer who closes the tab while the
    // transaction lands must not cancel the recording of a paid order.
    let core = app.core.clone();
    let sale = tokio::spawn(async move { submit(&core, &id, &body.signed_xdr).await });
    let (status, value) = sale.await.map_err(|_| ApiError(500, json!({"error": "internal"})))??;
    Ok((StatusCode::from_u16(status).unwrap_or(StatusCode::OK), Json(value)).into_response())
}

async fn order_get(State(app): State<Arc<App>>, Path(id): Path<String>) -> Result<Json<Value>, ApiError> {
    order_status(&app.core, &id).map(Json)
}

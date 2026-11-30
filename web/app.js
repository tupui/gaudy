/**
 * The drop. The visitor's machine grinds in Web Workers (src/grind): the feed
 * rains addresses, a hunt keeps finding one word, and either goes huge to be
 * bought, and comes back yours. The module (pkg/gaudy.js) prices, builds and
 * checks every sale; src/net reads the chain and src/sale runs the two sales.
 * Every visual decision lives in theme.css; this file sets classes and text.
 * The wallet kit (dist/wallet.js) loads on the first CONNECT.
 */
import init, * as gaudy from './pkg/gaudy.js';
import { ALPHABET, LEN, kindOf, litMask } from './strkey.js';
import { createSplash } from './splash.js';
import { painterArt } from './art-painter.js';
import { reloadIfPending, startReload } from './reload.js';
import { createGrinder } from './src/grind/grinder.js';
import { createCache } from './src/net/cache.js';
import { createHorizon } from './src/net/horizon.js';
import { createLiveRate } from './src/net/rate.js';
import { createRpc } from './src/net/rpc.js';
import { createStellar } from './src/net/stellar.js';
import { buyAccount } from './src/sale/account.js';
import { buyContract, settlePending } from './src/sale/contract.js';
import { createEscrows } from './src/sale/escrows.js';
import { purchases } from './src/sale/purchases.js';
import { receiptFor } from './src/sale/receipt.js';

const $ = (id) => document.getElementById(id);
const el = {
  body: document.body,
  kps: $('kps'),
  connect: $('connect'), pause: $('pause'),
  modes: [...document.querySelectorAll('.mode button')],
  deployer: $('deployer'), deployerInput: $('deployer-input'), useWallet: $('use-wallet'), deployerMsg: $('deployer-msg'),
  hunt: $('hunt'), word: $('word'), huntMsg: $('hunt-msg'), chips: $('chips'),
  hunting: $('hunting'), huntingWhat: $('hunting-what'), huntingBar: $('hunting-bar'), huntingEta: $('hunting-eta'), huntStop: $('hunt-stop'),
  found: $('found'), foundAddr: $('found-addr'), foundPrice: $('found-price'), foundEur: $('found-eur'),
  pager: $('pager'), foundPrev: $('found-prev'), foundCount: $('found-count'), foundNext: $('found-next'), foundNewest: $('found-newest'),
  foundFunding: $('found-funding'), foundGrab: $('found-grab'), foundX: $('found-x'),
  frozen: $('frozen'), missed: $('missed'), missedN: $('missed-n'),
  feedDown: $('feed-down'), feed: $('feed'),
  empty: $('feed-empty'), emptyBig: $('empty-big'),
  stage: $('stage'), back: $('stage-back'), stageWallet: $('stage-wallet'),
  hero: $('hero'), drips: $('drips'), stamp: $('stamp'),
  deal: $('deal'), price: $('price'), funding: $('funding'), act: $('act'), status: $('status'),
  consent: $('consent'), consentBox: $('consent-box'),
  lost: $('lost'), lostWhy: $('lost-why'), lostDetail: $('lost-detail'), lostRetry: $('lost-retry'), lostBack: $('lost-back'),
  yours: $('yours'), yoursAct: $('yours-act'), print: $('print'),
  shelf: $('shelf'), shelfList: $('shelf-list'), shelfBack: $('shelf-back'), shelfMsg: $('shelf-msg'),
  shelfWallet: $('shelf-wallet'), disconnect: $('disconnect'),
  receipt: $('receipt'), rcSeller: $('rc-seller'), rcLines: $('rc-lines'),
};

const MAX_ROWS = 48;
/** Finds after which a hunt ends: it has shown enough to pick from. */
const MAX_FINDS = 20;
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const narrow = matchMedia('(max-width: 720px)');

/** The module, the chain and the grinder, once `boot` has them. */
const app = { site: null, rpc: null, chain: null, horizon: null, escrows: null, rate: null, grinder: null };

const state = {
  mode: 'G',
  /** The second character of a from-the-top placement: any of A–D, the buyer's pick. */
  second: 'A',
  deployer: null,
  paused: false,
  held: [],
  missed: 0,
  queue: [],
  hits: new Map(),
  /** How many feed rows carry each word: a word shows once at a time. */
  words: new Map(),
  /** When each word last went on a row, for its cool-down. */
  shownAt: new Map(),
  /** This window's best feed find so far: it goes on a row when the window closes. */
  best: null,
  gone: new Set(),
  wallet: null,
  kit: null,
  kps: 0,
  tried: 0,
  /** The live rate's inputs (`src/net/rate.js`), once read. */
  quote: null,
  /** Stroops a G buyer also puts into the new account, from the ledger. */
  funding: null,
  places: [],
  /** The live hunt: its placement, `id`, `found` so far and `max`. */
  hunt: null,
  huntSeq: 0,
  /** The hunt that just ended: its stragglers still count as finds. */
  last: null,
  finds: [],
  shown: 0,
  stage: null,
  gen: 0,
  /** This session's sales: they show in BOUGHT before Horizon has them. */
  sales: [],
  /** Salts of sales closed tabs left, waiting for their card. */
  recovered: [],
};

// ── small things ───────────────────────────────────────────────────────────

const short = (a) => `${a.slice(0, 4)}…${a.slice(-4)}`;
const nf = new Intl.NumberFormat('en-US');
const NS = 'http://www.w3.org/2000/svg';
const xlm = (stroops) => gaudy.formatXlm(stroops);

function si(n) {
  if (n >= 1e9) return `${(n / 1e9).toFixed(2)}G`;
  if (n >= 1e6) return `${(n / 1e6).toFixed(1)}M`;
  if (n >= 1e3) return `${(n / 1e3).toFixed(1)}K`;
  return String(Math.round(n));
}

function eta(s) {
  if (!Number.isFinite(s)) return '…';
  if (s < 1) return '<1S';
  if (s < 90) return `${Math.round(s)}S`;
  if (s < 5400) return `${Math.round(s / 60)}M`;
  if (s < 172800) return `${Math.round(s / 3600)}H`;
  if (s < 3.15e7) return `${Math.round(s / 86400)}D`;
  return `${si(s / 3.156e7)}Y`;
}

function node(tag, cls, text) {
  const n = document.createElement(tag);
  if (cls) n.className = cls;
  if (text != null) n.textContent = text;
  return n;
}

/**
 * Prices read in XLM, what the buyer pays, with the euro value small beside
 * them (the owner's choice; PrAG §9 asks for the euro at least as prominent,
 * a risk the owner accepts). Without a rate yet, XLM alone until it arrives.
 */
function euro(stroops) {
  const q = state.quote;
  if (!q) return null;
  const cents = gaudy.receipt(stroops, gaudy.Rate.reflector(q.xlm, q.fx, q.timestamp)).eur.price;
  return `€${(cents / 100).toFixed(2)}`;
}

/** The euro value, small, or nothing before the rate. */
function eurTag(stroops) {
  const eur = euro(stroops);
  return eur ? node('small', 'eur', `≈ ${eur}`) : '';
}

/**
 * Asks for the live rate whenever a price goes on screen: the cache answers
 * until the oracle's next step. A new rate repaints the prices.
 */
function needRate() {
  app.rate().then((quote) => {
    if (quote === state.quote) return;
    state.quote = quote;
    paintFound();
    paintChips();
    if (state.stage?.phase === 'ready') paintPrice(state.stage.hit);
  }).catch(() => {});
}

const FUNDING_TITLE = 'Into your new account, on top of the price';

/** The XLM a G buyer puts into the new account: "+2.5 XLM FUNDING". */
function paintFunding(target, stroops) {
  target.hidden = !stroops;
  target.textContent = stroops ? `+${xlm(stroops)} XLM FUNDING` : '';
  target.title = stroops ? FUNDING_TITLE : '';
}

/** A find from a worker, in the shape the page paints. */
function toHit(find) {
  return {
    id: `${find.worker}:${find.handle}`,
    kind: find.address[0],
    address: find.address,
    words: find.spans.map((s) => ({ word: s.word, start: s.start, len: s.len, tier: s.tier })),
    price: find.price,
    bits: find.bits,
    hunt: find.hunt,
    find,
  };
}

/** A hit nothing on the page holds any more: its worker drops it and its secret. */
function drop(hit) {
  if (!hit?.find) return;
  const held = state.stage?.hit === hit || splash.hit === hit || state.hits.get(hit.id) === hit || state.finds.includes(hit);
  if (!held) app.grinder.forget(hit.find);
}

/** The address as runs of plain and lit text. */
function paintAddress(target, hit) {
  const lit = litMask(hit.words);
  target.replaceChildren();
  let i = 0;
  while (i < LEN) {
    let j = i;
    while (j < LEN && lit[j] === lit[i]) j++;
    const text = hit.address.slice(i, j);
    target.append(lit[i] ? node('b', 'w', text) : document.createTextNode(text));
    i = j;
  }
}

// ── the feed ───────────────────────────────────────────────────────────────

function row(hit) {
  const li = node('li');
  const b = node('button', 'hit');
  b.type = 'button';
  b.dataset.id = hit.id;
  b.dataset.tier = Object.keys(TIERS)[tierOf(hit)];
  const words = hit.words.map((w) => w.word).filter(Boolean).join(' ');
  b.setAttribute('aria-label', `${words}, ${hit.address}`);
  const addr = node('span', 'addr');
  paintAddress(addr, hit);
  // The cost column stays empty until the row is SOLD.
  b.append(addr, node('span', 'cost'));
  if (state.gone.has(hit.address)) markGone(b);
  li.append(b);
  return li;
}

function markGone(button) {
  button.classList.add('is-gone');
  button.disabled = true;
}

const wordsOf = (hit) => hit.words.map((w) => w.word).filter((w) => typeof w === 'string' && w);

function count(hit, by) {
  for (const w of wordsOf(hit)) {
    const n = (state.words.get(w) ?? 0) + by;
    if (n > 0) state.words.set(w, n);
    else state.words.delete(w);
  }
}

function place(hit) {
  // One row per word: the same word twice on screen reads as spam. Only
  // rows still for sale hold their word; a SOLD row gives way to a fresh hit.
  const words = wordsOf(hit);
  if (words.some((w) => state.words.has(w))) return drop(hit);
  for (const b of el.feed.querySelectorAll('.hit.is-gone')) {
    const old = state.hits.get(b.dataset.id);
    if (old && wordsOf(old).some((w) => words.includes(w))) {
      state.hits.delete(old.id);
      b.parentElement.remove();
      drop(old);
    }
  }
  state.hits.set(hit.id, hit);
  count(hit, 1);
  el.feed.prepend(row(hit));
  if (hit.kind === 'G') splash.offer(hit);
  while (el.feed.children.length > MAX_ROWS) {
    const last = el.feed.lastElementChild;
    const old = state.hits.get(last.firstElementChild?.dataset.id);
    if (old && !old.sold) count(old, -1);
    state.hits.delete(old?.id);
    last.remove();
    drop(old);
  }
}

let flushing = false;
function flush() {
  flushing = false;
  if (state.paused) return;
  stopSkeleton();
  for (const hit of state.queue.splice(0, 4)) place(hit);
  if (state.queue.length) schedule();
}
function schedule() {
  if (!flushing) { flushing = true; requestAnimationFrame(flush); }
}

function onHit(hit) {
  if (hit.kind !== state.mode) return drop(hit);
  if (state.paused) {
    state.held.push(hit);
    if (state.held.length > MAX_ROWS) drop(state.held.shift());
    state.missed++;
    paintMissed();
    return;
  }
  state.queue.push(hit);
  // A hidden tab gets no frames: cap here too, so the queue never grows unbounded.
  if (state.queue.length > MAX_ROWS) drop(state.queue.shift());
  schedule();
}

/** Sold, here or by this visitor: strike it everywhere. */
function goneEverywhere(address) {
  state.gone.add(address);
  for (const b of el.feed.querySelectorAll('.hit')) {
    const hit = state.hits.get(b.dataset.id);
    if (hit?.address !== address) continue;
    markGone(b);
    // Sold, its word is free for the next hit of it.
    if (!hit.sold) {
      hit.sold = true;
      count(hit, -1);
    }
  }
  paintFound();
}

/** Every worker slice: its finds go to the hunt or the feed, and the tried keys make the rate. */
function onSlice(slice) {
  state.tried += slice.tried;
  for (const find of slice.finds) {
    const hit = toHit(find);
    if (hit.hunt != null) onFind(hit);
    else onFeed(hit);
  }
}

const TIERS = { plain: 0, cool: 1, legendary: 2 };
const tierOf = (hit) => Math.max(0, ...hit.words.map((w) => TIERS[w.tier] ?? 0));

/** Highest tier first, then price: by price alone, long plain words from the top would fill the feed. */
function better(a, b) {
  const rank = (hit) => [tierOf(hit), hit.price, hit.bits];
  const [x, y] = [rank(a), rank(b)];
  const k = x.findIndex((v, i) => v !== y[i]);
  return k >= 0 && x[k] > y[k];
}

/**
 * A feed find: the window keeps its best one whose words are not cooling
 * down. The others go at once, not when the window closes: an engine holds
 * only so many finds, a hunt's included, and a hidden tab's timers may wait a
 * minute while its workers do not.
 */
function onFeed(hit) {
  const now = performance.now();
  const cooldown = app.site.feed.cooldownSecs * 1000;
  const cooling = wordsOf(hit).some((w) => now - (state.shownAt.get(w) ?? -Infinity) < cooldown);
  if (cooling || (state.best && !better(hit, state.best))) return drop(hit);
  drop(state.best);
  state.best = hit;
}

/** The end of a feed window: its best find goes on a row. */
function closeWindow() {
  const hit = state.best;
  if (!hit) return;
  state.best = null;
  for (const w of wordsOf(hit)) state.shownAt.set(w, performance.now());
  onHit(hit);
}

let rated = performance.now();
function tickRate() {
  const now = performance.now();
  const kps = (state.tried * 1000) / (now - rated);
  state.tried = 0;
  rated = now;
  state.kps = kps;
  el.kps.textContent = si(kps);
}

function clearFeed() {
  const hits = [...state.queue, ...state.held, state.best, ...state.hits.values()];
  state.queue = [];
  state.held = [];
  state.best = null;
  state.missed = 0;
  state.hits.clear();
  state.words.clear();
  hits.forEach(drop);
  el.feed.replaceChildren();
  paintMissed();
}

/** (Re)starts the grinders for the mode: G, or C for the deployer. `boot` opens it first. */
function openFeed() {
  if (!app.grinder) return;
  clearFeed();
  setDown(null);
  if (state.mode === 'C' && !state.deployer) {
    app.grinder.stop();
    stopSkeleton();
    setEmpty('DEPLOYER FIRST');
    return;
  }
  setEmpty(null);
  startSkeleton();
  app.grinder.start(state.mode, state.mode === 'C' ? state.deployer : undefined);
}

function setDown(text) {
  el.feedDown.hidden = !text;
  el.feedDown.textContent = text ?? '';
}

function setEmpty(big) {
  el.empty.hidden = !big;
  el.emptyBig.textContent = big ?? '';
}

// Before the first hit: rows of keys being tried, shaped like the feed.
let skeleton = 0;
function startSkeleton() {
  stopSkeleton();
  const rows = Array.from({ length: 9 }, () => {
    const li = node('li', 'ghost');
    li.append(node('span', 'addr'), node('span', 'cost'));
    el.feed.append(li);
    return li.firstChild;
  });
  const scramble = () => {
    if (state.paused) return;
    for (const a of rows) {
      let s = state.mode;
      // Never an address, if one is copied: a real one's second character is A–D.
      for (let i = 1; i < LEN; i++) s += ALPHABET[i === 1 ? 4 + ((Math.random() * 28) | 0) : (Math.random() * 32) | 0];
      a.textContent = s;
    }
  };
  scramble();
  el.feed.setAttribute('aria-busy', 'true');
  if (!reduced.matches) skeleton = setInterval(scramble, 90);
}
function stopSkeleton() {
  clearInterval(skeleton);
  skeleton = 0;
  el.feed.querySelectorAll('.ghost').forEach((g) => g.remove());
  el.feed.removeAttribute('aria-busy');
}

// ── pause ──────────────────────────────────────────────────────────────────

function setPaused(paused) {
  state.paused = paused;
  el.body.classList.toggle('is-paused', paused);
  el.pause.setAttribute('aria-pressed', String(paused));
  el.pause.setAttribute('aria-label', paused ? 'Resume feed' : 'Pause feed');
  el.frozen.hidden = !paused;
  if (!paused) {
    const held = state.held;
    state.held = [];
    state.missed = 0;
    state.queue.push(...held);
    if (held.length) stopSkeleton();
    while (state.queue.length) {
      const hit = state.queue.shift();
      if (state.queue.length < MAX_ROWS) place(hit);
      else drop(hit);
    }
  }
  paintMissed();
}

function paintMissed() {
  el.missedN.textContent = `+${nf.format(state.missed)}`;
  el.missed.setAttribute('aria-label', `Resume feed, ${nf.format(state.missed)} new while paused`);
}

// Space pauses the feed, unless a control has the focus: then Space is its own.
document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && !(el.stage.hidden && el.shelf.hidden)) {
    e.preventDefault();
    // A held key would close the next salt's card too, and its record with it.
    if (e.repeat) return;
    if (el.stage.hidden) closeShelf();
    else closeStage();
    return;
  }
  if (e.key !== ' ' || !el.stage.hidden || !el.shelf.hidden) return;
  if (e.target.closest?.('a, button, input, textarea, select, [contenteditable="true"]')) return;
  e.preventDefault();
  if (!e.repeat) setPaused(!state.paused);
});

// ── mode and deployer ──────────────────────────────────────────────────────

function setMode(mode) {
  if (mode === state.mode) return;
  state.mode = mode;
  el.body.dataset.mode = mode;
  for (const b of el.modes) b.setAttribute('aria-pressed', String(b.dataset.mode === mode));
  el.deployer.hidden = mode !== 'C';
  resetHunt();
  if (state.paused) setPaused(false);
  openFeed();
  if (mode === 'C' && !state.deployer) el.deployerInput.focus();
  paintWallet();
}

/** The field's text as the page reads it. It is never written back: that garbles what a phone's keyboard composes. */
const typed = (input) => input.value.toUpperCase().replace(/\s+/g, '');

function onDeployer() {
  const v = typed(el.deployerInput);
  const deployer = kindOf(v) ? v : null;
  // A salt is of use to its own deployer only, so nothing is sold for one
  // the field no longer shows.
  if (deployer !== state.deployer) {
    state.deployer = deployer;
    resetHunt();
    openFeed();
  }
  if (deployer) return deployerSays('good', `Grinding for ${short(v)}.`);
  if (!v) return deployerSays(null, '');
  if (/[^A-Z2-7]/.test(v)) return deployerSays('bad', 'A–Z and 2–7 only.');
  if (v[0] !== 'G' && v[0] !== 'C') return deployerSays('bad', 'Starts with G or C.');
  if (v.length < LEN) return deployerSays(null, `${v.length} of 56`);
  deployerSays('bad', v.length > LEN ? 'Too long.' : 'Bad checksum.');
}

function deployerSays(tone, text) {
  el.deployerInput.classList.toggle('is-bad', tone === 'bad');
  el.deployerMsg.className = `msg${tone ? ` is-${tone}` : ''}`;
  el.deployerMsg.textContent = text;
}

// ── hunt: one word, its placements, then its finds ───────────────────────

/** The address a placement makes, for a chip or the hunting line. */
function patternView(p) {
  const v = node('span', 'pattern');
  const put = (text, lit) => {
    for (const ch of text) v.append(lit && ch !== '?' ? node('span', 'w', ch) : ch);
  };
  if (p.prefix) {
    put(p.prefix.slice(0, p.from), false);
    put(p.prefix.slice(p.from), true);
    v.append('…');
  } else {
    v.append('…');
    put(p.suffix, true);
  }
  return v;
}

function tell(text, tone) {
  el.huntMsg.className = `msg${tone ? ` is-${tone}` : ''}`;
  el.huntMsg.textContent = text;
  el.word.classList.toggle('is-bad', tone === 'bad');
}

/**
 * Where a word can go, priced by the module as a find would be: from the top
 * (behind the picked A–D when it doesn't start with one), after the first two
 * characters, and at the end.
 */
function onWord() {
  const word = typed(el.word);
  state.places = [];
  el.chips.replaceChildren();
  // Before the module loads: `boot` reads the word once it has.
  if (!word || !app.site) return tell('');
  if (/[^A-Z2-7?]/.test(word)) return tell('A–Z, 2–7 and ? only.', 'bad');
  if (!/[A-Z2-7]/.test(word)) return tell('Add a letter.', 'bad');
  if (state.mode === 'C' && !state.deployer) return tell('Set the deployer first.');
  let placements;
  try {
    placements = gaudy.quote(state.mode, word, state.second);
  } catch (error) {
    return tell(error.name === 'denied' ? 'Not for sale.' : 'Not a pattern.', 'bad');
  }
  if (!placements.length) return tell('Too long.', 'bad');
  tell('');
  state.places = placements.map((p) => ({ ...p, pick: p.picked }));
  needRate();
  paintChips();
}

/**
 * Cycles the second character of a from-the-top placement through A–D. The
 * module skips a letter that would spell a denied word with the rest.
 */
function secondPicker(p) {
  const second = p.prefix[1];
  const b = node('button', 'second', second);
  b.type = 'button';
  b.title = 'Second character';
  b.setAttribute('aria-label', `Second character ${second}, change`);
  b.addEventListener('click', () => {
    state.second = 'ABCD'['ABCD'.indexOf(second) + 1] ?? 'A';
    onWord();
  });
  return b;
}

function paintChips() {
  el.chips.replaceChildren();
  for (const p of state.places) {
    const chip = node('button', 'chip');
    chip.type = 'button';
    chip.append(patternView(p));
    const meta = node('span', 'meta');
    const secs = state.kps ? 2 ** p.bits / state.kps : NaN;
    meta.append(eta(secs));
    meta.append(node('b', null, xlm(p.price)), 'XLM', eurTag(p.price));
    chip.append(meta);
    const where = p.prefix ? (p.from === 1 ? 'from the top' : 'after the first two characters') : 'at the end';
    const eur = euro(p.price);
    chip.setAttribute('aria-label', `Hunt ${p.prefix || p.suffix}, ${where}, about ${eta(secs)}, ${xlm(p.price)} XLM${eur ? `, about ${eur}` : ''}`);
    chip.addEventListener('click', () => startHunt(p));
    // A–D are equally rare: the buyer picks the second character, GA… to GD….
    if (p.pick) {
      const group = node('div', 'pick');
      group.append(secondPicker(p), chip);
      el.chips.append(group);
    } else {
      el.chips.append(chip);
    }
  }
}

/** A new hunt replaces the last one: its chips give way to the hunting line and the old word's finds go. */
function startHunt(p) {
  clearFinds();
  const hunt = { ...p, id: ++state.huntSeq, t0: performance.now(), found: 0, max: MAX_FINDS };
  hunt.eta = state.kps ? 2 ** p.bits / state.kps : NaN;
  state.hunt = hunt;
  state.last = null;
  state.places = [];
  tell('');
  paintChips();
  paintFound();
  paintHunting();
  app.grinder.hunts([{ id: hunt.id, prefix: p.prefix, suffix: p.suffix }]);
}

function clearFinds() {
  const finds = state.finds;
  state.finds = [];
  state.shown = 0;
  finds.forEach(drop);
}

let ticking = 0;
function paintHunting() {
  clearInterval(ticking);
  const h = state.hunt;
  el.hunting.hidden = !h;
  if (!h) return;
  el.huntingWhat.replaceWith(Object.assign(patternView(h), { id: 'hunting-what' }));
  el.huntingWhat = $('hunting-what');
  tickHunting();
  ticking = setInterval(tickHunting, 250);
}

/**
 * Before the first find the bar fills toward the ETA. After it the bar is the
 * count of finds, and a scan runs along it while the grinder keeps going.
 */
function tickHunting() {
  const h = state.hunt;
  if (!h) return;
  if (!Number.isFinite(h.eta) && state.kps) h.eta = 2 ** h.bits / state.kps;
  const finding = h.found > 0;
  const spent = (performance.now() - h.t0) / 1000;
  const left = h.eta - spent;
  const late = !finding && !(left > 0);
  el.hunting.classList.toggle('is-finding', finding);
  el.hunting.classList.toggle('is-late', late);
  if (finding) {
    el.huntingBar.style.width = `${Math.min(h.found / h.max, 1) * 100}%`;
    el.huntingEta.replaceChildren(node('b', null, String(h.found)), `/${h.max} FOUND`);
    return;
  }
  el.huntingBar.style.width = Number.isFinite(h.eta) ? `${Math.min(spent / h.eta, 1) * 100}%` : '0%';
  el.huntingEta.textContent = late ? 'ANY SECOND' : eta(left);
}

/** The hunt is over (its ✕, or enough finds): the grinders stop hunting, the finds stay. */
function endHunt() {
  const h = state.hunt;
  if (!h) return;
  state.hunt = null;
  state.last = h;
  app.grinder.hunts([]);
  paintHunting();
  reloadIfPending();
}

function cancelHunt() {
  if (!state.hunt) return;
  endHunt();
  // Nothing found yet: the word's chips come back, to pick again.
  if (!state.finds.length) onWord();
  el.word.focus();
}

/**
 * A hunt find. It must answer the running hunt, or the one that just ended
 * (a straggler from a slice already on its way). It lands in the card under
 * the input, paused feed or not. The first find opens the card; later ones
 * only bump its count, so the find being read stays put.
 */
function onFind(hit) {
  const of = state.hunt ?? state.last;
  if (hit.kind !== state.mode || hit.hunt !== of?.id || state.finds.some((f) => f.address === hit.address)) {
    return app.grinder.forget(hit.find);
  }
  if (state.finds.length >= MAX_FINDS) return app.grinder.forget(hit.find);
  state.finds.push(hit);
  const h = state.hunt;
  if (h) {
    h.found++;
    if (h.found >= h.max) endHunt();
    else tickHunting();
  }
  needRate();
  paintFound();
  if (narrow.matches && state.finds.length === 1) {
    el.found.scrollIntoView({ block: 'nearest', behavior: reduced.matches ? 'auto' : 'smooth' });
  }
}

function paintFound() {
  const n = state.finds.length;
  state.shown = Math.max(0, Math.min(state.shown, n - 1));
  const hit = state.finds[state.shown];
  el.found.hidden = !hit;
  if (!hit) return;
  // Repaint only on a new address: a live count must not drop a selection.
  if (el.foundAddr.dataset.address !== hit.address) {
    paintAddress(el.foundAddr, hit);
    el.foundAddr.dataset.address = hit.address;
    el.foundAddr.setAttribute('aria-label', hit.address);
  }
  el.foundPrice.textContent = xlm(hit.price);
  el.foundEur.replaceChildren(eurTag(hit.price));
  paintFunding(el.foundFunding, hit.kind === 'G' ? state.funding : null);
  const gone = state.gone.has(hit.address);
  el.found.classList.toggle('is-gone', gone);
  el.foundGrab.disabled = gone;
  el.foundGrab.textContent = gone ? 'SOLD' : 'GRAB';
  const last = n - 1;
  el.pager.hidden = n < 2;
  el.found.classList.toggle('has-pager', n > 1);
  el.foundCount.replaceChildren(node('b', null, String(state.shown + 1)), `/${n}`);
  el.foundCount.setAttribute('aria-label', `Find ${state.shown + 1} of ${n}`);
  // aria-disabled, not disabled: the button keeps focus at either end.
  el.foundPrev.setAttribute('aria-disabled', String(state.shown === 0));
  el.foundNext.setAttribute('aria-disabled', String(state.shown === last));
  el.foundNewest.hidden = state.shown === last;
}

function showFind(i) {
  state.shown = Math.max(0, Math.min(i, state.finds.length - 1));
  paintFound();
}

/** The card's ✕: done with this word. A hunt still running stops with it. */
function dismissFound() {
  endHunt();
  clearFinds();
  state.last = null;
  paintFound();
  onWord();
  el.word.focus();
  reloadIfPending();
}

/** A new mode or deployer: nothing of the old hunt carries over. */
function resetHunt() {
  state.hunt = null;
  state.last = null;
  clearFinds();
  app.grinder?.hunts([]);
  paintHunting();
  paintFound();
  onWord();
}

// ── wallet ─────────────────────────────────────────────────────────────────

function kit() {
  state.kit ??= import('./dist/wallet.js').catch((err) => { state.kit = null; throw err; });
  return state.kit;
}

async function connectWallet() {
  el.connect.disabled = true;
  el.connect.textContent = 'CONNECTING…';
  try {
    const w = await kit();
    const address = await w.connect(app.site.passphrase);
    if (kindOf(address) !== 'G') throw new Error('The wallet gave no G address.');
    state.wallet = address;
  } catch {
    // Closing the picker rejects too: that is a cancel, not an error worth shouting.
    const down = !state.kit;
    if (down) say("Wallet kit didn't load. Reload.");
    el.connect.disabled = false;
    paintWallet();
    if (down && !state.stage) flashConnect('NO WALLETS');
    return false;
  }
  el.connect.disabled = false;
  paintWallet();
  return true;
}

function flashConnect(text) {
  el.connect.textContent = text;
  el.connect.classList.add('is-bad');
  setTimeout(() => { el.connect.classList.remove('is-bad'); paintWallet(); }, 1800);
}

async function disconnectWallet() {
  state.wallet = null;
  paintWallet();
  try { (await kit()).disconnect(); } catch {}
}

function paintWallet() {
  el.connect.textContent = state.wallet ? short(state.wallet) : 'CONNECT';
  el.connect.setAttribute('aria-label', state.wallet ? `${short(state.wallet)}: bought with this wallet` : 'Connect a wallet');
  el.connect.title = state.wallet ? 'Bought' : '';
  el.connect.classList.toggle('is-on', !!state.wallet);
  el.useWallet.hidden = !state.wallet || state.mode !== 'C';
  el.stageWallet.textContent = state.wallet ? `WALLET ${short(state.wallet)}` : '';
  el.shelfWallet.textContent = el.stageWallet.textContent;
  if (state.stage) paintAct();
}

/** Signs a sale's envelope in the wallet. Whatever stops the wallet is a cancel: nothing was signed. */
async function signWith(envelope) {
  const cancelled = Object.assign(new Error('nothing signed'), { name: 'cancelled' });
  let signed;
  try {
    signed = await (await kit()).sign(envelope, { networkPassphrase: app.site.passphrase, address: state.wallet });
  } catch {
    throw cancelled;
  }
  if (typeof signed !== 'string' || !signed) throw cancelled;
  return signed;
}

// ── the stage: buy ─────────────────────────────────────────────────────────

/** The card's price: XLM large, the euro value small beside it, the funding a G buyer adds under them. */
function paintPrice(hit) {
  const x = node('span', 'amount', xlm(hit.price));
  x.append(node('small', null, 'XLM'));
  el.price.replaceChildren(x, eurTag(hit.price));
  paintFunding(el.funding, hit.kind === 'G' ? state.funding : null);
}

function openStage(hit, from) {
  state.stage = { hit, phase: 'ready', gen: ++state.gen, from };
  el.hero.replaceChildren();
  el.hero.className = 'hero';
  el.hero.setAttribute('aria-label', hit.address);
  const lit = litMask(hit.words);
  for (let i = 0; i < LEN; i++) el.hero.append(node('span', lit[i] ? 'w' : null, hit.address[i]));
  paintPrice(hit);
  needRate();
  // The funding a G buyer adds comes from the ledger's base reserve: read on
  // the first card, cached a minute.
  if (hit.kind === 'G') {
    app.chain.ledger().then((ledger) => {
      state.funding = gaudy.funding(ledger.baseReserve);
      if (state.stage?.hit === hit) paintFunding(el.funding, state.funding);
    }).catch(() => {});
  }
  el.consentBox.checked = false;
  el.consent.classList.remove('is-flash');
  el.deal.hidden = false;
  el.lost.hidden = true;
  el.yours.hidden = true;
  el.yours.replaceChildren();
  el.yoursAct.hidden = true;
  el.stamp.hidden = true;
  el.stage.hidden = false;
  el.stage.scrollTop = 0;
  el.body.classList.add('is-staged');
  setBehind(true);
  say('');
  paintAct();
  paintWallet();
  // Focused now: a frame later it would take the focus back from a buyer who
  // has already pressed something.
  el.act.focus({ preventScroll: true });
  requestAnimationFrame(() => drip(true));
}

/** The page under the stage takes no focus and no clicks while the stage is up. */
function setBehind(inert) {
  for (const n of document.querySelectorAll('.chrome, .feed-wrap, .legal')) n.inert = inert;
}

/** Phases the stage can close in: none while a sale runs, so its answer always shows. */
const CLOSABLE = new Set(['ready', 'connecting', 'lost', 'won']);

function closeStage() {
  const s = state.stage;
  if (!s || !CLOSABLE.has(s.phase)) return;
  state.gen++;
  state.stage = null;
  el.stage.hidden = true;
  el.body.classList.remove('is-staged');
  setBehind(false);
  // The buyer has seen the salt.
  if (s.phase === 'won' && s.sale.kind === 'C') app.escrows.delete(s.sale.hash).catch(() => {});
  drop(s.hit);
  if (s.from?.isConnected && !s.from.disabled) s.from.focus({ preventScroll: true });
  else el.feed.querySelector('.hit:not(:disabled)')?.focus({ preventScroll: true });
  if (!showRecovered()) reloadIfPending();
}

const PHASES = {
  ready: () => [state.wallet ? 'BUY NOW' : 'CONNECT', false],
  connecting: () => ['CONNECTING…', true],
  check: () => ['CHECKING…', true],
  sign: () => ['SIGN IN YOUR WALLET', true],
  submit: () => ['SENDING…', true],
};

function setPhase(phase) {
  state.stage.phase = phase;
  paintAct();
}

function paintAct() {
  const s = state.stage;
  const paint = PHASES[s?.phase];
  if (!paint) return;
  const [label, busy] = paint();
  el.act.textContent = label;
  el.act.disabled = busy;
  el.act.setAttribute('aria-busy', String(s.phase !== 'ready' && busy));
  // BUY NOW stays focusable without the consent: a press shows what it waits for.
  el.act.setAttribute('aria-disabled', String(s.phase === 'ready' && !!state.wallet && !el.consentBox.checked));
  el.consentBox.disabled = s.phase !== 'ready';
}

/** BUY NOW pressed before the consent: the consent line flashes and takes the focus. */
function askConsent() {
  el.consent.classList.remove('is-flash');
  void el.consent.offsetWidth;
  el.consent.classList.add('is-flash');
  el.consentBox.focus();
}

function say(text) {
  el.status.textContent = text;
}

async function onAct() {
  const s = state.stage;
  if (!s || s.phase !== 'ready') return;
  if (!state.wallet) {
    setPhase('connecting');
    await connectWallet();
    if (state.stage !== s) return;
    setPhase('ready');
    return;
  }
  if (!el.consentBox.checked) return askConsent();
  return buy(s);
}

/** One sale, start to end: the module builds it, the wallet signs, the chain decides. */
async function buy(s) {
  const gen = s.gen;
  const hit = s.hit;
  say('');
  let result;
  try {
    const sale = hit.kind === 'G' ? buyAccount : buyContract;
    result = await sale({
      gaudy,
      chain: app.chain,
      engine: app.grinder.engineFor(hit.find),
      find: hit.find,
      wallet: state.wallet,
      deployer: state.deployer,
      sign: signWith,
      escrows: app.escrows,
      onStep: (step) => {
        if (gen === state.gen) setPhase(step);
      },
    });
  } catch (error) {
    if (gen !== state.gen) return;
    if (error.name === 'cancelled') {
      setPhase('ready');
      say('Cancelled.');
      return;
    }
    if (error.name === 'unknown') {
      app.horizon.forget(state.wallet);
      hit.unanswered = true;
      // A C payment without an answer stays in its escrow: trying again waits for it.
      return lose(hit.kind === 'C' ? 'pending' : 'unknown');
    }
    return lose(error.name, error.message);
  }
  if (gen !== state.gen) return;
  if (result.status === 'bought') win(result);
  // The payment that got no answer may be the one that took the address.
  else if (result.status === 'taken' && hit.unanswered) lose('unknown');
  else lose(result.status);
}

/** Why a sale did not happen, by the `status` it returned or the `name` of what it threw. */
const LOSSES = {
  taken: ['TAKEN', 'Already on the network. Nothing moved.', null],
  expired: ['TOO SLOW', 'The transaction expired. Nothing moved.', 'TRY AGAIN'],
  failed: ['REKT', 'Refused by the network. Nothing moved.', 'TRY AGAIN'],
  badsig: ['BAD SIG', 'Not signed by the connected wallet. Nothing moved.', 'TRY AGAIN'],
  noaccount: ['NO FUNDS', 'Your wallet has no account on this network yet.', null],
  gone: ['GONE', 'This find was dropped. Pick another.', null],
  mismatch: ['GONE', 'This find was dropped. Pick another.', null],
  price: ['NEW PRICE', 'The price changed. Open it again.', null],
  offline: ['NO SIGNAL', 'The network did not answer. Nothing moved.', 'TRY AGAIN'],
  unknown: ['NO SIGNAL', 'No answer from the network yet. Your wallet shows whether it went through.', null],
  pending: ['NO SIGNAL', 'No answer from the network yet. The salt shows once the payment lands.', 'TRY AGAIN'],
  sealed: ['PAID', 'The payment went through, but the salt did not open. Keep this browser\'s data and write to us with the transaction.', null],
  error: ['BLOCKED', 'Refused.', 'TRY AGAIN'],
};

function lose(kind, detail) {
  const s = state.stage;
  if (!s) return;
  s.phase = 'lost';
  if (!(kind in LOSSES)) kind = 'error';
  const [word, why, retry] = LOSSES[kind];
  slam(word, 'is-loss');
  el.hero.classList.add('is-lost');
  el.deal.hidden = true;
  el.lost.hidden = false;
  el.lostWhy.textContent = why;
  if (kind === 'sealed') el.lostDetail.textContent = `${app.site.seller.email} · ${detail}`;
  else el.lostDetail.textContent = kind === 'error' && typeof detail === 'string' ? detail : '';
  el.lostRetry.hidden = !retry;
  el.lostRetry.textContent = retry ?? '';
  if (kind === 'taken') goneEverywhere(s.hit.address);
  (retry ? el.lostRetry : el.lostBack).focus({ preventScroll: true });
}

function slam(word, cls) {
  el.stamp.hidden = true;
  el.stamp.className = `stamp ${cls}`;
  el.stamp.textContent = word;
  void el.stamp.offsetWidth;
  el.stamp.hidden = false;
}

// ── yours ──────────────────────────────────────────────────────────────────

function explorer(path) {
  try {
    const base = new URL(app.site.explorer);
    if (base.protocol !== 'https:') return null;
    return `${base.href.replace(/\/$/, '')}/${path}`;
  } catch { return null; }
}

function line(term, value, { href, copy, wide } = {}) {
  const d = node('div', wide ? 'is-wide' : null);
  d.append(node('dt', null, term));
  const dd = node('dd');
  const v = href ? node('a', 'v', value) : node('code', 'v', value);
  if (href) { v.href = href; v.target = '_blank'; v.rel = 'noopener noreferrer'; }
  dd.append(v);
  d.append(dd);
  if (copy) {
    const b = node('button', 'btn btn-line btn-copy', 'COPY');
    b.type = 'button';
    b.addEventListener('click', () => copyText(copy, b));
    d.append(b);
  }
  el.yours.append(d);
}

async function copyText(text, button) {
  try {
    await navigator.clipboard.writeText(text);
    button.textContent = 'COPIED';
  } catch {
    button.textContent = 'SELECT IT';
  }
  setTimeout(() => { button.textContent = 'COPY'; }, 1400);
}

/** The sale landed: the address is yours. */
function win(result) {
  const s = state.stage;
  s.phase = 'won';
  const hit = s.hit;
  slam('YOURS', 'is-yours');
  el.hero.classList.add('is-won');
  el.deal.hidden = true;
  el.yours.replaceChildren();
  line('TX', short(result.hash), { href: explorer(`tx/${result.hash}`), copy: result.hash });
  if (hit.kind === 'C') {
    line('CONTRACT', hit.address, { copy: hit.address });
    line('SALT', result.salt, { copy: result.salt });
    // The CLI deploys from an account; a contract deployer uses its own code.
    if (kindOf(result.deployer) === 'G') {
      const cli = `stellar contract deploy --source ${result.deployer} --network ${app.site.network} --salt ${result.salt} --wasm <your.wasm>`;
      line('CLI', cli, { copy: cli, wide: true });
    }
  } else {
    line('ACCOUNT', hit.address, { href: explorer(`account/${hit.address}`), copy: hit.address });
    line('SIGNER', result.wallet);
  }
  el.yours.hidden = false;
  s.sale = {
    hash: result.hash,
    time: new Date(result.time * 1000).toISOString(),
    kind: hit.kind,
    address: hit.address,
    wallet: result.wallet,
    price: result.price,
    salt: result.salt ?? null,
    deployer: result.deployer ?? null,
    funding: result.funding ?? null,
  };
  el.yoursAct.hidden = false;
  state.sales.unshift(s.sale);
  app.horizon.forget(result.wallet);
  goneEverywhere(hit.address);
  el.yours.querySelector('a, button')?.focus({ preventScroll: true });
}

// ── purchases ──────────────────────────────────────────────────────────────

async function openShelf() {
  const { wallet } = state;
  el.shelf.hidden = false;
  el.body.classList.add('is-staged');
  setBehind(true);
  el.shelfList.replaceChildren();
  el.shelfMsg.textContent = 'Reading the chain…';
  el.shelfBack.focus({ preventScroll: true });
  let sales = null;
  try {
    sales = await purchases({ horizon: app.horizon, payTo: app.site.payTo, wallet });
  } catch {
    // Said below, if BOUGHT still shows this wallet.
  }
  if (el.shelf.hidden || state.wallet !== wallet) return;
  if (!sales) {
    el.shelfMsg.textContent = 'The network did not answer.';
    return;
  }
  // A sale of this session Horizon does not list yet still shows, on top.
  const mine = state.sales.filter((s) => s.wallet === wallet && !sales.some((h) => h.hash === s.hash));
  sales = [...mine, ...sales];
  el.shelfMsg.textContent = sales.length ? '' : 'NOTHING YET';
  // Opened again while it loaded, the rows are the same: they replace each other.
  el.shelfList.replaceChildren(...sales.map((sale) => {
    const li = node('li', 'shelf-row');
    li.append(
      node('span', 'shelf-kind', sale.kind),
      node('code', 'shelf-addr', sale.address),
      node('span', 'shelf-when', sale.time.slice(0, 10)),
      node('span', 'shelf-price', `${xlm(sale.price)} XLM`),
    );
    const b = node('button', 'btn btn-line', 'RECEIPT');
    b.type = 'button';
    b.addEventListener('click', () => printReceipt(sale, b));
    li.append(b);
    return li;
  }));
}

function closeShelf() {
  el.shelf.hidden = true;
  el.body.classList.remove('is-staged');
  setBehind(false);
  el.connect.focus({ preventScroll: true });
  if (!showRecovered()) reloadIfPending();
}

// ── the receipt: printed, never shown ─────────────────────────────────────

function receiptLine(term, ...values) {
  const parts = values.filter((v) => v != null && v !== '');
  if (!parts.length) return;
  const d = node('div');
  const dd = node('dd');
  for (const v of parts) dd.append(typeof v === 'string' ? node('span', null, v) : v);
  d.append(node('dt', null, term), dd);
  el.rcLines.append(d);
}

const mono = (v) => (v ? node('span', 'mono', v) : null);
const utc = (when) => `${when.toISOString().slice(0, 19).replace('T', ' ')} UTC`;
const euros = (cents) => `${(cents / 100).toFixed(2)} EUR`;

/** A receipt (`receiptFor`) as lines; what it lacks is left out. */
function fillReceipt(r, sale) {
  const seller = app.site.seller;
  el.rcSeller.replaceChildren(
    node('p', 'rc-name', seller.name),
    node('p', 'rc-addr', seller.address),
    node('p', null, `VAT ID ${seller.vatId}`),
    node('p', null, seller.email),
  );
  el.rcLines.replaceChildren();
  const when = new Date(sale.time);
  receiptLine('Date', utc(when), new Intl.DateTimeFormat(undefined, { dateStyle: 'long', timeStyle: 'long' }).format(when));
  const contract = sale.kind === 'C';
  receiptLine('Item', contract ? 'Vanity Stellar contract address (salt)' : 'Vanity Stellar account');
  receiptLine(contract ? 'Contract address' : 'Account', mono(sale.address));
  if (contract) {
    receiptLine('Salt', mono(sale.salt));
    receiptLine('Deployer', mono(sale.deployer));
  }
  receiptLine('Buyer wallet', mono(sale.wallet));
  receiptLine('Price', `${xlm(r.price)} XLM`, r.eur ? euros(r.eur.price) : null);
  receiptLine('VAT rate', `${r.vatRate}%`);
  receiptLine('VAT included', `${xlm(r.vat)} XLM`, r.eur ? euros(r.eur.vat) : null);
  if (r.eur) {
    receiptLine('Exchange rate', `${r.eur.rate} EUR per XLM`);
    receiptLine('Rate source', `${r.eur.source}, ${utc(new Date(r.eur.timestamp * 1000))}`);
  }
  if (sale.funding) receiptLine('Account funding', `${xlm(sale.funding)} XLM`);
  receiptLine('Paid to', mono(app.site.payTo));
  receiptLine('Network', `Stellar ${app.site.network}`);
  receiptLine('Transaction', mono(sale.hash), mono(explorer(`tx/${sale.hash}`)));
  receiptLine('Consent', 'Before buying, you agreed to immediate delivery and acknowledged that you lose your right of withdrawal once the transaction confirms.');
}

/** RECEIPT: priced on click (Reflector, or Kraken for an old sale), filled and printed. */
async function printReceipt(sale, button) {
  let r;
  button.disabled = true;
  try {
    r = await receiptFor({ gaudy, rpc: app.rpc, sale });
  } catch {
    r = gaudy.receipt(sale.price);
  } finally {
    button.disabled = false;
  }
  fillReceipt(r, sale);
  el.receipt.hidden = false;
  el.body.classList.add('has-receipt');
  window.print();
}

window.addEventListener('afterprint', () => {
  el.receipt.hidden = true;
  el.body.classList.remove('has-receipt');
});

// ── goo: the lit word melts when the address goes huge ───────────────────
//
// The lit letters are redrawn in an SVG layer under the address with two or
// three drips, and one filter (blur, then a hard alpha threshold) melts the
// letters' feet and the drips into one outline: each drip leaves its letter
// with a wide shoulder, thins, and ends in a drop barely wider than the
// stream. The goo runs behind the bone letters below. Drips hang only from a
// letter's feet, found by rasterising the glyph once.

const feetCache = new Map();

/** Runs of ink sitting on the baseline, as [x0, x1] from the glyph's origin. */
function feetOf(ch, size) {
  const key = `${ch}@${Math.round(size)}`;
  if (feetCache.has(key)) return feetCache.get(key);
  const pad = Math.ceil(size * 0.1);
  const w = Math.ceil(size) + pad * 2;
  const base = Math.ceil(size * 1.05);
  const canvas = document.createElement('canvas');
  canvas.width = w;
  canvas.height = base + 2;
  const g = canvas.getContext('2d', { willReadFrequently: true });
  g.font = `${size}px 'Rubik Mono One'`;
  g.textBaseline = 'alphabetic';
  g.fillText(ch, pad, base);
  const band = Math.max(3, Math.round(size * 0.07));
  const rows = g.getImageData(0, base - band, w, band).data;
  const inked = (x, y) => rows[(y * w + x) * 4 + 3] > 160;
  const runs = [];
  let from = -1;
  for (let x = 0; x <= w; x++) {
    const foot = x < w && inked(x, band - 1) && inked(x, 0);
    if (foot && from < 0) from = x;
    if (!foot && from >= 0) { runs.push([from - pad, x - pad]); from = -1; }
  }
  feetCache.set(key, runs);
  return runs;
}

/**
 * One drip, part of its letter's outline: a wide shoulder where the goo pools
 * off the foot, a stream that thins as it runs, a drop barely wider than it.
 */
function dripShape(x, base, foot, stream, length, size) {
  const top = base - size * 0.06;
  const half = foot / 2;
  const n = stream / 2;
  const shoulder = Math.min(size * 0.3, length * 0.55);
  const t = n * (length > size * 0.6 ? 0.78 : 0.92);
  const r = t * 1.22;
  const end = base + length - r;
  const join = end - Math.sqrt(Math.max(r * r - t * t, 0));
  const neck = Math.min(base + shoulder, join - 0.5);
  return [
    `M${x - half} ${top}`,
    `C${x - half} ${base + shoulder * 0.3} ${x - n} ${base + shoulder * 0.35} ${x - n} ${neck}`,
    `L${x - t} ${join}`,
    `A${r} ${r} 0 1 0 ${x + t} ${join}`,
    `L${x + n} ${neck}`,
    `C${x + n} ${base + shoulder * 0.35} ${x + half} ${base + shoulder * 0.3} ${x + half} ${top}`,
    'Z',
  ].join(' ');
}

/** The address's size when its drips were last drawn. */
let dripped = '';
const heroSize = () => {
  const r = el.hero.getBoundingClientRect();
  return `${r.width}x${r.height}`;
};

async function drip(animate) {
  const s = state.stage;
  const svg = el.drips;
  svg.replaceChildren();
  el.hero.classList.remove('is-goo');
  if (!s) return;
  dripped = heroSize();
  await document.fonts.ready;
  if (state.stage !== s) return;
  const wrap = svg.parentElement.getBoundingClientRect();
  const lit = [...el.hero.querySelectorAll('.w')];
  if (!wrap.width || !lit.length) return;
  svg.setAttribute('viewBox', `0 0 ${wrap.width} ${wrap.height}`);
  svg.setAttribute('width', wrap.width);
  svg.setAttribute('height', wrap.height);
  const size = parseFloat(getComputedStyle(el.hero).fontSize);
  // The baseline, from a zero-height box sitting on it.
  const probe = node('span', 'probe');
  lit[0].before(probe);
  const baseline = probe.getBoundingClientRect().top - lit[0].getBoundingClientRect().top;
  probe.remove();

  const blur = Math.max(1.5, size * 0.03);
  const m = size * 2;
  // Numbers only: no text from a find or the network goes into this markup.
  svg.innerHTML = `<defs><filter id="goo" filterUnits="userSpaceOnUse" x="${-m}" y="${-m}" width="${wrap.width + 2 * m}" height="${wrap.height + 2 * m}" color-interpolation-filters="sRGB">
    <feGaussianBlur in="SourceGraphic" stdDeviation="${blur}" result="soft"/>
    <feColorMatrix in="soft" type="matrix" values="1 0 0 0 0  0 1 0 0 0  0 0 1 0 0  0 0 0 20 -8" result="goo"/>
    <feComposite in="SourceGraphic" in2="goo" operator="over"/>
  </filter><clipPath id="feet"></clipPath></defs>`;
  // Only the feet go through the goo with the drips; the crisp letters sit on top,
  // so counters and corners stay sharp and the joins melt.
  const goo = document.createElementNS(NS, 'g');
  goo.setAttribute('class', 'goo');
  goo.setAttribute('filter', 'url(#goo)');
  const feet = document.createElementNS(NS, 'g');
  feet.setAttribute('clip-path', 'url(#feet)');
  const crisp = document.createElementNS(NS, 'g');
  crisp.setAttribute('class', 'goo');
  const band = svg.querySelector('#feet');
  const rows = new Set();
  goo.append(feet);

  const seed = [...s.hit.address].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7);
  let r = seed;
  const rand = () => ((r = (r * 1664525 + 1013904223) >>> 0) / 2 ** 32);
  const spots = [];
  for (const ch of lit) {
    const box = ch.getBoundingClientRect();
    const x0 = box.left - wrap.left;
    const y = box.top - wrap.top + baseline;
    const t = document.createElementNS(NS, 'text');
    t.setAttribute('x', x0);
    t.setAttribute('y', y);
    t.setAttribute('font-size', size);
    t.textContent = ch.textContent;
    feet.append(t.cloneNode(true));
    crisp.append(t);
    if (!rows.has(y)) {
      rows.add(y);
      const cut = document.createElementNS(NS, 'rect');
      cut.setAttribute('x', -m);
      cut.setAttribute('y', y - size * 0.24);
      cut.setAttribute('width', wrap.width + 2 * m);
      cut.setAttribute('height', size * 0.24 + 1);
      band.append(cut);
    }
    for (const [a, b] of feetOf(ch.textContent, size)) {
      if (b - a >= size * 0.12) spots.push({ x0, y, a, b });
    }
  }

  // Two or three drips, from the widest feet, never side by side: one long run, the rest short.
  const want = lit.length >= 5 ? 3 : 2;
  const ranked = spots.map((f) => [(f.b - f.a) / size + rand() * 0.35, f]).sort((p, q) => q[0] - p[0]).map(([, f]) => f);
  const chosen = [];
  for (const f of ranked) {
    const x = f.x0 + (f.a + f.b) / 2;
    if (chosen.every((c) => Math.abs(c.x0 + (c.a + c.b) / 2 - x) > size * 1.2)) chosen.push(f);
    if (chosen.length === want) break;
  }
  const lengths = [0.95 + rand() * 0.45, 0.38 + rand() * 0.22, 0.2 + rand() * 0.12].slice(0, chosen.length);
  for (let i = lengths.length - 1; i > 0; i--) {
    const j = Math.floor(rand() * (i + 1));
    [lengths[i], lengths[j]] = [lengths[j], lengths[i]];
  }
  const room = wrap.height + size * 0.24;
  chosen.forEach((f, i) => {
    const footW = f.b - f.a;
    const foot = Math.min(footW, size * 0.42);
    const x = f.x0 + (f.a + f.b) / 2;
    const stream = Math.max(size * 0.13, Math.min(foot * 0.6, size * 0.2));
    const length = Math.min(size * lengths[i], room - f.y);
    if (length < size * 0.16) return;
    const d = document.createElementNS(NS, 'g');
    d.setAttribute('class', 'drop');
    d.style.setProperty('--delay', `${i * 220 + ((rand() * 200) | 0)}ms`);
    const p = document.createElementNS(NS, 'path');
    p.setAttribute('d', dripShape(x, f.y, foot, stream, length, size));
    d.append(p);
    goo.append(d);
  });
  svg.append(goo, crisp);
  el.hero.classList.add('is-goo');
  svg.classList.toggle('is-still', !animate || reduced.matches);
}

// The address resizes with the window and with the deal under it: its drips
// are drawn again once it settles at a size they were not drawn for.
let resizing = 0;
new ResizeObserver(() => {
  clearTimeout(resizing);
  resizing = setTimeout(() => { if (state.stage && heroSize() !== dripped) drip(false); }, 120);
}).observe(el.hero);

// ── wiring ─────────────────────────────────────────────────────────────────

function pick(e) {
  const b = e.target.closest('.hit');
  if (!b || b.disabled) return;
  const hit = state.hits.get(b.dataset.id);
  if (hit) openStage(hit, b);
}

function wire() {
  el.feed.addEventListener('click', pick);
  el.pause.addEventListener('click', () => setPaused(!state.paused));
  el.missed.addEventListener('click', () => setPaused(false));
  for (const b of el.modes) b.addEventListener('click', () => setMode(b.dataset.mode));
  el.word.addEventListener('input', onWord);
  el.hunt.addEventListener('submit', (e) => {
    e.preventDefault();
    if (document.activeElement !== el.word) return;
    const first = state.places[0];
    if (first) startHunt(first);
  });
  el.huntStop.addEventListener('click', cancelHunt);
  el.foundGrab.addEventListener('click', () => {
    const hit = state.finds[state.shown];
    if (hit && !state.gone.has(hit.address)) openStage(hit, el.foundGrab);
  });
  el.foundPrev.addEventListener('click', () => showFind(state.shown - 1));
  el.foundNext.addEventListener('click', () => showFind(state.shown + 1));
  el.foundNewest.addEventListener('click', () => showFind(state.finds.length - 1));
  el.foundX.addEventListener('click', dismissFound);
  el.deployerInput.addEventListener('input', onDeployer);
  el.useWallet.addEventListener('click', () => { el.deployerInput.value = state.wallet ?? ''; onDeployer(); });
  el.connect.addEventListener('click', () => (state.wallet ? openShelf() : connectWallet()));
  el.shelfBack.addEventListener('click', closeShelf);
  el.disconnect.addEventListener('click', () => { disconnectWallet(); closeShelf(); });
  el.consentBox.addEventListener('change', paintAct);
  el.act.addEventListener('click', onAct);
  // A double click's second click may land on the next salt's card.
  el.back.addEventListener('click', (e) => { if (e.detail < 2) closeStage(); });
  el.lostBack.addEventListener('click', closeStage);
  el.print.addEventListener('click', () => state.stage?.sale && printReceipt(state.stage.sale, el.print));
  el.lostRetry.addEventListener('click', () => {
    const s = state.stage;
    if (!s) return;
    el.stamp.hidden = true;
    el.hero.classList.remove('is-lost');
    el.lost.hidden = true;
    el.deal.hidden = false;
    s.phase = 'ready';
    paintAct();
  });
}

/** C sales closed tabs left: each salt that is ready shows, one card after another. */
async function recover() {
  state.recovered = await settlePending({ gaudy, chain: app.chain, escrows: app.escrows });
  showRecovered();
}

/** Opens the next recovered salt, if any, once nothing covers its card: closing it deletes its record. */
function showRecovered() {
  if (splash.up || state.stage || !el.shelf.hidden || !state.recovered.length) return false;
  const sale = state.recovered.shift();
  openStage({ id: sale.hash, kind: 'C', address: sale.address, words: [], price: sale.price }, null);
  win(sale);
  return true;
}

/** Whether a reload now would lose something. */
function busy() {
  return !!state.stage || !!state.hunt || !!state.finds.length || state.paused || !el.shelf.hidden || el.connect.disabled;
}

async function boot() {
  wire();
  try {
    await init();
    app.site = gaudy.site();
    app.rpc = createRpc(app.site.rpc);
    const cache = createCache();
    app.horizon = createHorizon(app.site.horizon, { cache });
    app.chain = createStellar({ gaudy, rpc: app.rpc, horizon: app.horizon, cache });
    app.rate = createLiveRate({ gaudy, rpc: app.rpc, cache });
    app.escrows = createEscrows();
    // Before the grinders: a browser that cannot grind still gives its salts back.
    recover().catch(() => {});
    app.grinder = await createGrinder({
      wasmUrl: new URL('./pkg/gaudy_bg.wasm', import.meta.url),
      glueUrl: new URL('./pkg/gaudy.js', import.meta.url).href,
      // `?grind=cpu` leaves the GPU alone, `?grind=gpu` runs it by itself.
      backend: new URLSearchParams(location.search).get('grind'),
      onSlice,
      onGpu({ on, why }) {
        document.documentElement.dataset.gpu = on ? 'on' : 'off';
        if (why) console.info(`Grinding without the GPU: ${why}.`);
      },
      onFault(message) {
        console.error(`A grinder stopped: ${message}`);
        stopSkeleton();
        setDown('A grinder stopped. Reload the page.');
      },
    });
  } catch (error) {
    console.error(error);
    setEmpty('THIS BROWSER CANNOT GRIND');
    return;
  }
  startReload({ busy });
  setInterval(closeWindow, app.site.feed.windowMs);
  setInterval(tickRate, 1000);
  openFeed();
  onWord();
}

// Every load opens on GAUDY in front of the drop, which boots underneath;
// ?card renders the social card alone.
const splash = createSplash({
  art: painterArt({ src: './assets/painter.webp' }),
  onEnter(hit, grabbed) {
    if (grabbed) return openStage(hit, null);
    drop(hit);
    showRecovered();
  },
});
if (!splash.card) boot();

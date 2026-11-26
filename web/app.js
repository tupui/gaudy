/**
 * The drop. The feed rains addresses; a hunt keeps finding one word; either
 * goes huge to be grabbed, and comes back yours. Every visual decision lives in
 * theme.css; this file sets classes and text. The wallet kit (dist/wallet.js)
 * loads on the first CONNECT.
 */
import { LEN, checkPattern, kindOf } from './strkey.js';
import { createSplash } from './splash.js';
import { painterArt } from './art-painter.js';

const $ = (id) => document.getElementById(id);
const el = {
  body: document.body,
  rate: $('rate'), kps: $('kps'),
  connect: $('connect'), pause: $('pause'),
  modes: [...document.querySelectorAll('.mode button')],
  deployer: $('deployer'), deployerInput: $('deployer-input'), useWallet: $('use-wallet'), deployerMsg: $('deployer-msg'),
  hunt: $('hunt'), word: $('word'), huntMsg: $('hunt-msg'), chips: $('chips'),
  hunting: $('hunting'), huntingWhat: $('hunting-what'), huntingBar: $('hunting-bar'), huntingEta: $('hunting-eta'), huntStop: $('hunt-stop'),
  found: $('found'), foundAddr: $('found-addr'), foundTop: $('found-top'), foundPrice: $('found-price'),
  pager: $('pager'), foundPrev: $('found-prev'), foundCount: $('found-count'), foundNext: $('found-next'), foundNewest: $('found-newest'),
  foundFunding: $('found-funding'), foundGrab: $('found-grab'), foundX: $('found-x'),
  frozen: $('frozen'), missed: $('missed'), missedN: $('missed-n'),
  feedDown: $('feed-down'), feed: $('feed'),
  empty: $('feed-empty'), emptyBig: $('empty-big'),
  stage: $('stage'), back: $('stage-back'), stageWallet: $('stage-wallet'),
  hero: $('hero'), stamp: $('stamp'),
  deal: $('deal'), price: $('price'), top: $('top'), funding: $('funding'), act: $('act'), status: $('status'), clock: $('clock'),
  lost: $('lost'), lostWhy: $('lost-why'), lostDetail: $('lost-detail'), lostRetry: $('lost-retry'), lostBack: $('lost-back'),
  yours: $('yours'), yoursAct: $('yours-act'), print: $('print'),
  receipt: $('receipt'), rcSeller: $('rc-seller'), rcLines: $('rc-lines'),
};

const MAX_ROWS = 48;
const MAX_GONE = 2000;
/** Finds after which the server ends a hunt, until /hunt says otherwise. */
const MAX_FINDS = 20;
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const narrow = matchMedia('(max-width: 720px)');

const state = {
  config: null,
  mode: 'G',
  /** The second character of a from-the-top placement: any of A–D, the buyer's pick. */
  second: 'A',
  deployer: null,
  source: null,
  paused: false,
  held: [],
  missed: 0,
  queue: [],
  hits: new Map(),
  /** How many feed rows carry each word: a word shows once at a time. */
  words: new Map(),
  gone: new Set(),
  wallet: null,
  kit: null,
  kps: 0,
  /** XLM a G buyer also puts into the new account, as the G hits say. */
  funding: null,
  places: [],
  quoteSeq: 0,
  /** The live hunt: its placement, `found` so far, `max`, and `pending` until /hunt answers. */
  hunt: null,
  /** The hunt that just ended: its stragglers still count as finds. */
  last: null,
  quietUntil: 0,
  finds: [],
  shown: 0,
  stage: null,
  gen: 0,
  clock: 0,
};

// ── small things ───────────────────────────────────────────────────────────

const short = (a) => `${a.slice(0, 4)}…${a.slice(-4)}`;
const nf = new Intl.NumberFormat('en-US');
const NS = 'http://www.w3.org/2000/svg';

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

/** The anchored marker: the same small wedge everywhere, with its words for screen readers. */
function topMark() {
  const m = node('span', 'top');
  m.title = 'From the top';
  const svg = document.createElementNS(NS, 'svg');
  svg.setAttribute('aria-hidden', 'true');
  const use = document.createElementNS(NS, 'use');
  use.setAttribute('href', '#i-top');
  svg.append(use);
  m.append(svg);
  return m;
}

const parse = (data) => { try { return JSON.parse(data); } catch { return null; } };

/** An XLM amount as the server writes it ("2.5"), else null. */
const amount = (v) => (typeof v === 'string' && /^\d+(\.\d+)?$/.test(v) ? v : null);

/** What a G buyer funds the new account with, besides the price; C has none. */
function fundingOf(hit) {
  if (hit?.kind !== 'G') return null;
  const own = amount(hit.funding);
  if (own) state.funding = own;
  return own ?? state.funding;
}

const FUNDING_TITLE = 'Into your new account, on top of the price';

/** The G buyer's funding, a bare "+2.5 XLM" after the price. */
function paintFunding(target, xlm) {
  target.hidden = !xlm;
  target.textContent = xlm ? `+${xlm} XLM` : '';
  target.title = xlm ? FUNDING_TITLE : '';
}

async function post(path, body) {
  const res = await fetch(path, { method: 'POST', headers: { 'content-type': 'application/json' }, body: JSON.stringify(body) });
  return { res, data: await res.json().catch(() => ({})) };
}

function validHit(hit) {
  return hit && typeof hit.id === 'string' && (hit.kind === 'G' || hit.kind === 'C')
    && typeof hit.address === 'string' && /^[A-Z2-7]{56}$/.test(hit.address) && hit.address[0] === hit.kind
    && Array.isArray(hit.words) && hit.price != null;
}

/** Which of the 56 characters are lit, from the hit's word spans. */
function litMask(hit) {
  const lit = new Array(LEN).fill(false);
  for (const w of hit.words) {
    const start = Math.max(0, w.start | 0);
    const end = Math.min(LEN, start + (w.len | 0));
    for (let i = start; i < end; i++) lit[i] = true;
  }
  return lit;
}

/** The address as runs of plain and lit text. */
function paintAddress(target, hit) {
  const lit = litMask(hit);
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
  const top = hit.anchored === true;
  const words = hit.words.map((w) => w.word).filter(Boolean).join(' ');
  b.setAttribute('aria-label', `${words}${top ? ', from the top' : ''}, ${hit.price} XLM, ${hit.address}`);
  const addr = node('span', 'addr');
  paintAddress(addr, hit);
  const cost = node('span', 'cost');
  if (top) cost.append(topMark());
  cost.append(node('b', null, String(hit.price)), 'XLM');
  b.append(addr, cost);
  if (state.gone.has(hit.address)) markGone(b);
  li.append(b);
  return li;
}

function markGone(button) {
  button.classList.add('is-gone');
  button.disabled = true;
}

const wordsOf = (hit) => hit.words.map((w) => w.word).filter((w) => typeof w === 'string' && w);

/** Is one of this hit's words on a row already, or on its way to one? */
function repeats(hit) {
  const words = wordsOf(hit);
  const shares = (h) => wordsOf(h).some((w) => words.includes(w));
  return words.some((w) => state.words.has(w)) || state.queue.some(shares) || state.held.some(shares);
}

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
  if (words.some((w) => state.words.has(w))) return;
  for (const b of el.feed.querySelectorAll('.hit.is-gone')) {
    const old = state.hits.get(b.dataset.id);
    if (old && wordsOf(old).some((w) => words.includes(w))) {
      state.hits.delete(b.dataset.id);
      b.parentElement.remove();
    }
  }
  state.hits.set(hit.id, hit);
  if (state.gone.has(hit.address)) hit.sold = true;
  else count(hit, 1);
  el.feed.prepend(row(hit));
  while (el.feed.children.length > MAX_ROWS) {
    const last = el.feed.lastElementChild;
    const id = last.firstElementChild?.dataset.id;
    const old = state.hits.get(id);
    if (old && !old.sold) count(old, -1);
    state.hits.delete(id);
    last.remove();
  }
}

let flushing = false;
function flush() {
  flushing = false;
  if (state.paused) return;
  stopSkeleton();
  // A fast grinder outruns any eye: keep the newest, a few per frame.
  if (state.queue.length > 24) state.queue.splice(0, state.queue.length - 24);
  for (const hit of state.queue.splice(0, 4)) place(hit);
  if (state.queue.length) schedule();
}
function schedule() {
  if (!flushing) { flushing = true; requestAnimationFrame(flush); }
}

function onHit(hit) {
  if (!validHit(hit) || hit.kind !== state.mode) return;
  fundingOf(hit);
  // The backlog and the live stream can both carry a hit that landed as the
  // stream opened: one row per address.
  const same = (h) => h.id === hit.id;
  if (state.hits.has(hit.id) || state.queue.some(same) || state.held.some(same)) return;
  if (repeats(hit)) return;
  if (hit.kind === 'G') splash.offer(hit);
  if (state.paused) {
    state.held.push(hit);
    if (state.held.length > MAX_ROWS) state.held.shift();
    state.missed++;
    paintMissed();
    return;
  }
  state.queue.push(hit);
  // A hidden tab gets no frames: cap here too, so the queue never grows unbounded.
  if (state.queue.length > MAX_ROWS) state.queue.shift();
  schedule();
}

/** Sold or dumped, for everyone: strike it; if it is open and not ours in flight, it is TAKEN. */
function onGone(data) {
  const address = data?.address;
  if (typeof address !== 'string' || !/^[A-Z2-7]{56}$/.test(address)) return;
  splash.gone(address);
  goneEverywhere(address);
  const s = state.stage;
  if (s?.hit.address === address && ['ready', 'connecting', 'locking', 'signing', 'offer'].includes(s.phase)) {
    state.gen++;
    s.gen = state.gen;
    lose('taken');
  }
}

function goneEverywhere(address) {
  state.gone.add(address);
  if (state.gone.size > MAX_GONE) state.gone.delete(state.gone.values().next().value);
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

function onRate(r) {
  if (!r || !Number.isFinite(r.keys_per_sec)) return;
  splash.rate(r.keys_per_sec);
  state.kps = r.keys_per_sec;
  el.kps.textContent = si(r.keys_per_sec);
  if (Number.isFinite(r.total)) el.rate.title = `${nf.format(r.total)} keys tried`;
}

function clearFeed() {
  state.queue = [];
  state.held = [];
  state.missed = 0;
  state.hits.clear();
  state.words.clear();
  el.feed.replaceChildren();
  paintMissed();
}

function openFeed() {
  state.source?.close();
  state.source = null;
  clearFeed();
  setDown(null);
  if (state.mode === 'C' && !state.deployer) {
    stopSkeleton();
    setEmpty('DEPLOYER FIRST');
    return;
  }
  setEmpty(null);
  startSkeleton();
  const url = state.mode === 'C'
    ? `/feed?deployer=${encodeURIComponent(state.deployer)}&network=${encodeURIComponent(state.config.network)}`
    : '/feed';
  const source = new EventSource(url);
  state.source = source;
  // The stream only parses: onHit, onFind, onHuntEnd, onRate and onGone take
  // plain objects, so a grinder in the page could feed them the same way.
  source.addEventListener('hit', (e) => onHit(parse(e.data)));
  source.addEventListener('hunt', (e) => onFind(parse(e.data)));
  source.addEventListener('hunt_end', (e) => onHuntEnd(parse(e.data)));
  source.addEventListener('rate', (e) => onRate(parse(e.data)));
  source.addEventListener('gone', (e) => onGone(parse(e.data)));
  source.addEventListener('open', () => setDown(null));
  source.addEventListener('error', () => {
    if (state.source !== source) return;
    // A C hunt lives in its stream's grinder: a dropped stream took it along.
    if (state.mode === 'C') endHunt();
    if (source.readyState === EventSource.CLOSED) {
      stopSkeleton();
      setDown(state.mode === 'C' ? 'FEED REFUSED. CHECK THE DEPLOYER.' : 'FEED REFUSED. RELOAD.');
    } else {
      setDown('FEED DROPPED. RECONNECTING.');
    }
  });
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
    li.append(node('span', 'addr'), node('span', 'cost', '··'));
    el.feed.append(li);
    return li.firstChild;
  });
  const alphabet = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
  const scramble = () => {
    if (state.paused) return;
    for (const a of rows) {
      let s = state.mode;
      for (let i = 1; i < LEN; i++) s += alphabet[(Math.random() * 32) | 0];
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
    }
  }
  paintMissed();
}

function paintMissed() {
  el.missedN.textContent = `+${nf.format(state.missed)}`;
  el.missed.setAttribute('aria-label', `Resume feed, ${nf.format(state.missed)} new while paused`);
}

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && !el.stage.hidden) { e.preventDefault(); closeStage(); return; }
  if (e.key !== ' ' || !el.stage.hidden) return;
  if (e.target.closest?.('input, textarea, select, [contenteditable="true"]')) return;
  e.preventDefault();
  if (!e.repeat) setPaused(!state.paused);
});
// The keydown above already toggled: a focused button must not fire again on keyup.
document.addEventListener('keyup', (e) => {
  if (e.key === ' ' && el.stage.hidden && !e.target.closest?.('input, textarea, select, [contenteditable="true"]')) e.preventDefault();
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

function onDeployer() {
  const input = el.deployerInput;
  const at = input.selectionStart;
  input.value = input.value.toUpperCase().replace(/\s+/g, '');
  input.setSelectionRange(at, at);
  const v = input.value;
  if (!v) return deployerSays(null, '');
  if (/[^A-Z2-7]/.test(v)) return deployerSays('bad', 'Only A–Z and 2–7.');
  if (v[0] !== 'G' && v[0] !== 'C') return deployerSays('bad', 'Starts with G or C.');
  if (v.length < LEN) return deployerSays(null, `${v.length} of 56`);
  if (!kindOf(v)) return deployerSays('bad', 'Bad checksum.');
  if (v === state.deployer) return deployerSays('good', `Grinding for ${short(v)}.`);
  state.deployer = v;
  deployerSays('good', `Grinding for ${short(v)}.`);
  resetHunt();
  openFeed();
}

function deployerSays(tone, text) {
  el.deployerInput.classList.toggle('is-bad', tone === 'bad');
  el.deployerMsg.className = `msg${tone ? ` is-${tone}` : ''}`;
  el.deployerMsg.textContent = text;
}

// ── hunt: one word, its placements, then its finds ───────────────────────

/** The pattern limits /config gives, else the Rust's. */
function limits() {
  const c = state.config ?? {};
  const ok = (n) => Number.isInteger(n) && n > 0 && n <= LEN;
  return { maxPrefix: ok(c.max_prefix) ? c.max_prefix : 16, maxSuffix: ok(c.max_suffix) ? c.max_suffix : 12 };
}

/**
 * Where a word can go. A full prefix (the kind letter, then A–D or ?) is taken
 * as typed. A word gets up to three: from the top (character 2 fixed to the
 * picked A–D, priced as such), anywhere after the first two characters, and at
 * the end.
 */
function placements(word) {
  const k = state.mode;
  const { maxPrefix, maxSuffix } = limits();
  if (word.length >= 2 && word[0] === k && 'ABCD?'.includes(word[1])) {
    return word.length <= maxPrefix ? [{ prefix: word, suffix: '', from: 2 }] : [];
  }
  const out = [];
  const top = 'ABCD'.includes(word[0])
    ? { prefix: k + word, from: 1 }
    : { prefix: `${k}${state.second}${word}`, from: 1, pick: true };
  if (top.prefix.length <= maxPrefix) out.push({ ...top, suffix: '' });
  if (word.length + 2 <= maxPrefix) out.push({ prefix: `${k}?${word}`, suffix: '', from: 2 });
  if (word.length <= maxSuffix) out.push({ prefix: '', suffix: word, from: 0 });
  return out;
}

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

function bodyFor(p) {
  const body = { kind: state.mode };
  if (p.prefix) body.prefix = p.prefix;
  if (p.suffix) body.suffix = p.suffix;
  if (state.mode === 'C') body.deployer = state.deployer;
  return body;
}

function tell(text, tone) {
  el.huntMsg.className = `msg${tone ? ` is-${tone}` : ''}`;
  el.huntMsg.textContent = text;
  el.word.classList.toggle('is-bad', tone === 'bad');
}

let quoting = 0;
function onWord() {
  const input = el.word;
  const at = input.selectionStart;
  const up = input.value.toUpperCase().replace(/\s+/g, '');
  if (up !== input.value) { input.value = up; input.setSelectionRange(at, at); }
  const word = up;
  state.places = [];
  el.chips.replaceChildren();
  if (!word) return tell('');
  if (/[^A-Z2-7?]/.test(word)) return tell('Only A–Z, 2–7 and ?.', 'bad');
  if (!/[A-Z2-7]/.test(word)) return tell('Add a letter.', 'bad');
  const places = placements(word);
  if (!places.length) return tell(`${limits().maxPrefix - 2} characters at most.`, 'bad');
  if (state.mode === 'C' && !state.deployer) return tell('Set the deployer first.');
  tell('');
  state.places = places.map((p) => {
    const local = checkPattern(state.mode, p.prefix, p.suffix, limits());
    return { ...p, bits: local.bits, anchored: !!local.anchored, eta: state.kps ? 2 ** local.bits / state.kps : NaN, price: null, rare: false };
  });
  paintChips();
  clearTimeout(quoting);
  quoting = setTimeout(quoteAll, 180);
}

/** Prices come from /hunt/quote, which never starts a hunt; the ETA shows meanwhile. */
async function quoteAll() {
  const seq = ++state.quoteSeq;
  await Promise.all(state.places.map(async (p) => {
    try {
      const { res, data } = await post('/hunt/quote', bodyFor(p));
      if (seq !== state.quoteSeq) return;
      if (res.ok) {
        Object.assign(p, { eta: data.eta_secs, price: data.price, anchored: data.anchored === true, rare: data.too_rare === true, bad: null });
      } else if (res.status === 503) {
        p.eta = NaN;
      } else {
        p.bad = data.error === 'no_stream' ? 'FEED FIRST' : data.error === 'wrong_deployer' ? 'WRONG DEPLOYER' : 'NO';
      }
    } catch {
      // keep the local ETA
    }
  }));
  if (seq === state.quoteSeq) paintChips();
}

/** Cycles the second character of the from-the-top placement through A–D. */
function secondPicker() {
  const b = node('button', 'second', state.second);
  b.type = 'button';
  b.title = 'Second character';
  b.setAttribute('aria-label', `Second character ${state.second}, change`);
  b.addEventListener('click', () => {
    state.second = 'ABCD'['ABCD'.indexOf(state.second) + 1] ?? 'A';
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
    if (p.rare || p.bad) {
      meta.append(p.rare ? 'TOO RARE' : p.bad);
      chip.disabled = true;
    } else {
      meta.append(eta(p.eta));
      if (p.anchored) meta.append(topMark());
      meta.append(node('b', null, p.price ?? '…'), 'XLM');
      if (state.mode === 'G' && state.funding) {
        const plus = node('span', 'plus');
        paintFunding(plus, state.funding);
        meta.append(plus);
      }
    }
    chip.append(meta);
    const where = p.prefix ? (p.anchored ? 'from the top' : 'after the first two characters') : 'at the end';
    chip.setAttribute('aria-label', `Hunt ${p.prefix || p.suffix}, ${where}, about ${eta(p.eta)}, ${p.price ?? 'price pending'} XLM`);
    chip.addEventListener('click', () => startHunt(p));
    // A–D are equally rare: the buyer picks the second character, GA… to GD….
    if (p.pick) {
      const group = node('div', 'pick');
      group.append(secondPicker(), chip);
      el.chips.append(group);
    } else {
      el.chips.append(chip);
    }
  }
}

/**
 * A new hunt replaces the last one: its chips give way to the hunting line
 * and the old word's finds go. A short word is found before /hunt even
 * answers, so the find must already see this hunt: the pending object is the
 * hunt, and the reply only fills it in.
 */
async function startHunt(p) {
  if (state.hunt?.pending) return;
  const places = state.places;
  const pending = { ...p, eta: NaN, t0: performance.now(), found: 0, max: MAX_FINDS, pending: true };
  state.hunt = pending;
  state.last = null;
  state.places = [];
  state.finds = [];
  state.shown = 0;
  tell('');
  paintChips();
  paintFound();
  paintHunting();
  let res, data;
  try {
    // One hunt at a time. DELETE stops every hunt of the session, so it must
    // land before the POST, never after it.
    await fetch('/hunt', { method: 'DELETE' });
    ({ res, data } = await post('/hunt', bodyFor(p)));
  } catch {
    return refused(pending, places, 'No answer. Try again.');
  }
  if (!res.ok) return refused(pending, places, data.error === 'too_rare' ? 'Too rare to hunt.' : `Refused: ${data.error ?? res.status}.`);
  if (state.hunt !== pending) {
    // Cancelled while /hunt was on its way: the server started it anyway.
    if (pending.cancelled && !state.hunt) fetch('/hunt', { method: 'DELETE' }).catch(() => {});
    return;
  }
  const max = Number(data.max_finds);
  Object.assign(pending, {
    eta: Number(data.eta_secs), price: data.price, anchored: data.anchored === true,
    max: Number.isInteger(max) && max > 0 ? max : MAX_FINDS, pending: false,
  });
  if (pending.found >= pending.max) endHunt();
  else paintHunting();
}

function refused(pending, places, text) {
  if (state.hunt !== pending) return;
  state.hunt = null;
  state.places = places;
  paintHunting();
  paintChips();
  tell(text, 'bad');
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
  const finding = h.found > 0;
  const spent = (performance.now() - h.t0) / 1000;
  const left = h.eta - spent;
  const late = !finding && !h.pending && !(left > 0);
  el.hunting.classList.toggle('is-finding', finding);
  el.hunting.classList.toggle('is-late', late);
  if (finding) {
    el.huntingBar.style.width = `${Math.min(h.found / h.max, 1) * 100}%`;
    el.huntingEta.replaceChildren(node('b', null, String(h.found)), `/${h.max} FOUND`);
    return;
  }
  el.huntingBar.style.width = h.pending ? '0%' : `${Math.min(spent / h.eta, 1) * 100}%`;
  el.huntingEta.textContent = h.pending ? '…' : late ? 'ANY SECOND' : eta(left);
}

/** The hunt is over (its ✕, its last find, or the server's word): the line goes, the finds stay. */
function endHunt() {
  const h = state.hunt;
  if (!h) return;
  state.hunt = null;
  state.last = h;
  paintHunting();
}

async function cancelHunt() {
  const h = state.hunt;
  if (!h) return;
  h.cancelled = true;
  endHunt();
  // Nothing found yet: the word's chips come back, to pick again.
  if (!state.finds.length) onWord();
  el.word.focus();
  try { await fetch('/hunt', { method: 'DELETE' }); } catch {}
}

/**
 * The server ended this session's hunt: `max_finds` or `expired`. An end that
 * cannot be this hunt's (all its finds before the first; expiry within
 * seconds of the start) is the tail of the hunt it replaced.
 */
function onHuntEnd(data) {
  const h = state.hunt;
  if (!h) return;
  if (data?.reason === 'max_finds' ? !h.found : performance.now() - h.t0 < 5000) return;
  endHunt();
  if (!state.finds.length) {
    onWord();
    tell('Expired. Nothing found.', 'bad');
  }
}

/** Does this address fit the hunt's pattern? */
function fits(address, p) {
  const at = (text, from) => [...text].every((ch, i) => ch === '?' || address[from + i] === ch);
  return at(p.prefix, 0) && at(p.suffix, LEN - p.suffix.length);
}

/**
 * A hunt hit. It must fit the running hunt, or the one that just ended (a
 * straggler); with neither, it is a find the server replays for this session
 * after a reload, unless a reset just happened. It lands in the card under
 * the input, paused feed or not. The first find opens the card; later ones
 * only bump its count, so the find being read stays put.
 */
function onFind(hit) {
  if (!validHit(hit) || hit.kind !== state.mode) return;
  if (state.finds.some((f) => f.address === hit.address)) return;
  const h = state.hunt;
  const of = h ?? state.last;
  if (of ? !fits(hit.address, of) : performance.now() < state.quietUntil) return;
  state.finds.push(hit);
  if (h) {
    h.found++;
    // The server says hunt_end too; a stream that dropped it must not leave the scan running.
    if (h.found >= h.max) endHunt();
    else tickHunting();
  }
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
  el.foundPrice.textContent = hit.price;
  el.foundTop.hidden = hit.anchored !== true;
  paintFunding(el.foundFunding, fundingOf(hit));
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
  if (state.hunt) {
    state.hunt.cancelled = true;
    endHunt();
    fetch('/hunt', { method: 'DELETE' }).catch(() => {});
  }
  state.finds = [];
  state.shown = 0;
  state.last = null;
  state.quietUntil = performance.now() + 3000;
  paintFound();
  onWord();
  el.word.focus();
}

/** A new mode or deployer: nothing of the old hunt carries over. */
function resetHunt() {
  if (state.hunt) fetch('/hunt', { method: 'DELETE' }).catch(() => {});
  state.hunt = null;
  state.last = null;
  state.finds = [];
  state.shown = 0;
  state.quietUntil = performance.now() + 3000;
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
    const address = await w.connect(state.config.network_passphrase);
    if (kindOf(address) !== 'G') throw new Error('The wallet gave no G address.');
    state.wallet = address;
  } catch {
    // Closing the picker rejects too: that is a cancel, not an error worth shouting.
    const down = !state.kit;
    say(down ? "Wallet kit didn't load. Reload." : 'No wallet connected.');
    el.connect.disabled = false;
    paintWallet();
    if (down && !state.stage) flashConnect('KIT DOWN');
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
  el.connect.setAttribute('aria-label', state.wallet ? `Disconnect ${state.wallet}` : 'Connect a wallet');
  el.connect.title = state.wallet ? 'Disconnect' : '';
  el.connect.classList.toggle('is-on', !!state.wallet);
  el.useWallet.hidden = !state.wallet || state.mode !== 'C';
  el.stageWallet.textContent = state.wallet ? `WALLET ${short(state.wallet)}` : '';
  if (state.stage) paintAct();
}

// ── the stage: grab ────────────────────────────────────────────────────────

function openStage(hit, from) {
  state.stage = { hit, phase: 'ready', order: null, gen: ++state.gen, from };
  el.hero.replaceChildren();
  el.hero.className = 'hero';
  el.hero.setAttribute('aria-label', hit.address);
  const lit = litMask(hit);
  for (let i = 0; i < LEN; i++) el.hero.append(node('span', lit[i] ? 'w' : null, hit.address[i]));
  el.price.textContent = hit.price;
  el.top.hidden = hit.anchored !== true;
  state.stage.funding = fundingOf(hit);
  paintFunding(el.funding, state.stage.funding);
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
  requestAnimationFrame(() => el.act.focus({ preventScroll: true }));
}

/** The page under the stage takes no focus and no clicks while the stage is up. */
function setBehind(inert) {
  for (const n of document.querySelectorAll('.chrome, .feed-wrap, .legal')) n.inert = inert;
}

function closeStage() {
  const s = state.stage;
  if (!s || s.phase === 'locking' || s.phase === 'sending') return;
  state.gen++;
  stopClock();
  state.stage = null;
  el.stage.hidden = true;
  el.body.classList.remove('is-staged');
  setBehind(false);
  if (s.from?.isConnected && !s.from.disabled) s.from.focus({ preventScroll: true });
  else el.feed.querySelector('.hit:not(:disabled)')?.focus({ preventScroll: true });
}

const PHASES = {
  ready: () => [state.wallet ? 'GRAB' : 'CONNECT', false],
  connecting: () => ['CONNECTING…', true],
  locking: () => ['LOCKING…', true],
  signing: () => ['SIGN IN YOUR WALLET', true],
  offer: () => ['SIGN', false],
  sending: () => ['SENDING…', true],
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
  el.act.setAttribute('aria-busy', String(busy));
}

function say(text) {
  el.status.textContent = text;
}

async function onAct() {
  const s = state.stage;
  if (!s) return;
  if (s.phase === 'offer') return signAndSend(s);
  if (s.phase !== 'ready') return;
  if (!state.wallet) {
    setPhase('connecting');
    const ok = await connectWallet();
    if (state.stage !== s) return;
    setPhase('ready');
    if (ok) say(`${short(state.wallet ?? '')} connected.`);
    return;
  }
  return grab(s);
}

async function grab(s) {
  const gen = s.gen;
  stopClock();
  setPhase('locking');
  say('Locking…');
  let res, data;
  try {
    ({ res, data } = await post(`/grab/${encodeURIComponent(s.hit.address)}`, { wallet: state.wallet }));
  } catch {
    if (gen === state.gen) lose('offline');
    return;
  }
  if (gen !== state.gen) return;
  if (!res.ok) return lose(lossOf(res.status, data.error), data.detail);
  if (typeof data.xdr !== 'string' || typeof data.order !== 'string') return lose('error', 'The server sent no transaction.');
  s.order = data;
  // The server's clock decides: count down from expires_in, read against our own monotonic clock.
  const left = Number.isFinite(data.expires_in) ? data.expires_in : data.expires_at - Date.now() / 1000;
  s.deadline = performance.now() + left * 1000;
  if (data.price != null) el.price.textContent = data.price;
  // The offer's own funding is the one the wallet signs for.
  if (s.hit.kind === 'G' && amount(data.funding)) {
    s.funding = data.funding;
    paintFunding(el.funding, s.funding);
  }
  startClock(s);
  return signAndSend(s);
}

async function signAndSend(s) {
  const gen = s.gen;
  const order = s.order;
  setPhase('signing');
  say('Sign in your wallet.');
  let signed;
  try {
    const w = await kit();
    signed = await w.sign(order.xdr, { networkPassphrase: state.config.network_passphrase, address: state.wallet });
  } catch {
    if (gen !== state.gen || s.phase !== 'signing') return;
    setPhase('offer');
    say('Cancelled.');
    return;
  }
  if (gen !== state.gen || s.phase !== 'signing') return;
  if (typeof signed !== 'string' || !signed) {
    setPhase('offer');
    say('The wallet sent nothing back.');
    return;
  }
  setPhase('sending');
  say(`Sending to ${state.config.network}…`);
  let res, data;
  try {
    ({ res, data } = await post(`/orders/${encodeURIComponent(order.order)}`, { signed_xdr: signed }));
  } catch {
    if (gen === state.gen) lose('offline');
    return;
  }
  if (gen !== state.gen) return;
  stopClock();
  if (!res.ok) return lose(lossOf(res.status, data.error), data.detail);
  win(data);
}

function startClock(s) {
  stopClock();
  const paint = () => {
    const left = Math.max(0, Math.ceil((s.deadline - performance.now()) / 1000));
    el.clock.textContent = `${Math.floor(left / 60)}:${String(left % 60).padStart(2, '0')}`;
    el.clock.classList.toggle('is-urgent', left <= 10);
    if (left <= 0 && (s.phase === 'signing' || s.phase === 'offer') && state.stage === s) lose('slow');
  };
  paint();
  state.clock = setInterval(paint, 250);
}

function stopClock() {
  clearInterval(state.clock);
  state.clock = 0;
  el.clock.textContent = '';
  el.clock.classList.remove('is-urgent');
}

/** The named error decides; the status only when the body names none. */
function lossOf(status, error) {
  const named = {
    expired: 'slow', sniped: 'sniped', taken: 'taken', bad_signature: 'badsig', tx_failed: 'rekt',
    already_submitted: 'twice', unknown_order: 'noorder',
  };
  if (named[error]) return named[error];
  if (status === 409) return 'sniped';
  if (status === 410) return 'taken';
  return 'error';
}

const LOSSES = {
  sniped: ['SNIPED', 'Someone else locked it first.', null],
  taken: ['TAKEN', 'Sold to someone else.', null],
  slow: ['TOO SLOW', 'The hold ran out.', 'GRAB AGAIN'],
  badsig: ['BAD SIG', 'Not signed by the connected wallet.', 'TRY AGAIN'],
  rekt: ['REKT', 'Refused by the network. Nothing moved.', 'TRY AGAIN'],
  twice: ['SENT ALREADY', 'Check your wallet before grabbing again.', null],
  noorder: ['NO ORDER', 'This order expired.', 'GRAB AGAIN'],
  offline: ['NO SIGNAL', "The server didn't answer.", 'TRY AGAIN'],
  error: ['BLOCKED', 'Refused.', 'TRY AGAIN'],
};

function lose(kind, detail) {
  const s = state.stage;
  if (!s) return;
  stopClock();
  s.phase = 'lost';
  const [word, why, retry] = LOSSES[kind] ?? LOSSES.error;
  slam(word, 'is-loss');
  el.hero.classList.add('is-lost');
  el.deal.hidden = true;
  el.lost.hidden = false;
  el.lostWhy.textContent = why;
  el.lostDetail.textContent = typeof detail === 'string' ? detail : '';
  el.lostRetry.hidden = !retry;
  el.lostRetry.textContent = retry ?? '';
  if (kind === 'sniped' || kind === 'taken') goneEverywhere(s.hit.address);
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
    const base = new URL(state.config.explorer);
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

function win(data) {
  const s = state.stage;
  s.phase = 'won';
  const address = kindOf(data.address) ? data.address : s.hit.address;
  const hash = /^[0-9a-f]{64}$/i.test(data.tx_hash ?? '') ? data.tx_hash : null;
  slam('YOURS', 'is-yours');
  el.hero.classList.add('is-won');
  el.deal.hidden = true;
  el.yours.replaceChildren();
  if (hash) line('TX', short(hash).toLowerCase(), { href: explorer(`tx/${hash}`), copy: hash });
  if (data.kind === 'C') {
    line('CONTRACT', address, { copy: address });
    if (/^[0-9a-f]{64}$/i.test(data.salt ?? '')) line('SALT', data.salt, { copy: data.salt });
    const deploy = data.deploy ?? {};
    for (const [key, term] of [['cli', 'CLI'], ['js', 'JS'], ['factory', 'FACTORY']]) {
      if (typeof deploy[key] === 'string') line(term, deploy[key], { copy: deploy[key], wide: true });
    }
  } else {
    line('ACCOUNT', address, { href: explorer(`account/${address}`), copy: address });
    line('SIGNER', state.wallet ?? '');
  }
  el.yours.hidden = false;
  s.receipt = {
    ...data,
    kind: data.kind === 'C' || data.kind === 'G' ? data.kind : s.hit.kind,
    address,
    order: data.order ?? s.order?.order,
    price: amount(data.price) ?? amount(s.order?.price) ?? s.hit.price,
    wallet: data.wallet ?? state.wallet,
    deployer: data.deployer ?? (s.hit.kind === 'C' ? state.deployer : null),
    funding: s.hit.kind === 'G' ? s.funding : null,
  };
  el.yoursAct.hidden = false;
  goneEverywhere(address);
  el.yours.querySelector('a, button')?.focus({ preventScroll: true });
}

// ── the receipt: printed, never shown ─────────────────────────────────────

const text = (v) => (typeof v === 'string' && v.trim() ? v.trim() : null);
const hexOf = (v, len) => (typeof v === 'string' && new RegExp(`^[0-9a-f]{${len}}$`, 'i').test(v) ? v.toLowerCase() : null);

function receiptLine(term, ...values) {
  const parts = values.filter((v) => v != null && v !== '');
  if (!parts.length) return;
  const d = node('div');
  const dd = node('dd');
  for (const v of parts) dd.append(typeof v === 'string' ? node('span', null, v) : v);
  d.append(node('dt', null, term), dd);
  el.rcLines.append(d);
}

const mono = (v) => (text(v) ? node('span', 'mono', v) : null);
const utc = (when) => `${when.toISOString().slice(0, 19).replace('T', ' ')} UTC`;

/** The order as a receipt: lines the server left out are left out. */
function fillReceipt(r) {
  const seller = state.config?.seller ?? {};
  el.rcSeller.replaceChildren();
  if (text(seller.name)) el.rcSeller.append(node('p', 'rc-name', text(seller.name)));
  if (text(seller.address)) el.rcSeller.append(node('p', 'rc-addr', text(seller.address)));
  if (text(seller.vat_id)) el.rcSeller.append(node('p', null, `VAT ID ${text(seller.vat_id)}`));
  if (text(seller.email)) el.rcSeller.append(node('p', null, text(seller.email)));
  el.rcSeller.hidden = !el.rcSeller.childElementCount;

  el.rcLines.replaceChildren();
  receiptLine('Order', mono(r.order));
  if (Number.isFinite(r.created)) {
    const when = new Date(r.created * 1000);
    const zone = Intl.DateTimeFormat().resolvedOptions().timeZone;
    receiptLine('Date', utc(when),
      `${new Intl.DateTimeFormat(undefined, { dateStyle: 'long', timeStyle: 'long' }).format(when)}${zone ? ` (${zone})` : ''}`);
  }
  const contract = r.kind === 'C';
  receiptLine('Item', contract ? 'Vanity Stellar contract address (salt)' : 'Vanity Stellar account');
  receiptLine(contract ? 'Contract address' : 'Account', mono(kindOf(r.address) ? r.address : null));
  if (contract) {
    receiptLine('Salt', mono(hexOf(r.salt, 64)));
    receiptLine('Deployer', mono(kindOf(r.deployer ?? '') ? r.deployer : null));
  }
  receiptLine('Buyer wallet', mono(kindOf(r.wallet ?? '') ? r.wallet : null));
  receiptLine('Price', amount(r.price) ? `${r.price} XLM` : null);
  // Fiat, when the server knows the rate: data only, nothing when it does not.
  const figure = (v) => (Number.isFinite(v) ? String(v) : amount(v));
  receiptLine('Price in EUR', figure(r.price_eur) ? `${figure(r.price_eur)} EUR` : null);
  receiptLine('VAT rate', figure(r.vat_rate) ? `${figure(r.vat_rate)}%` : null);
  receiptLine('VAT included', figure(r.vat_xlm) ? `${figure(r.vat_xlm)} XLM` : null);
  receiptLine('VAT included in EUR', figure(r.vat_eur) ? `${figure(r.vat_eur)} EUR` : null);
  receiptLine('Exchange rate', figure(r.eur_per_xlm) ? `${figure(r.eur_per_xlm)} EUR per XLM` : null);
  receiptLine('Rate time', Number.isFinite(r.rate_time) ? utc(new Date(r.rate_time * 1000)) : text(r.rate_time));
  receiptLine('Rate source', text(r.rate_source));
  if (!contract && amount(r.funding)) {
    receiptLine('Account funding', `${r.funding} XLM`);
  }
  receiptLine('Paid to', mono(kindOf(r.pay_to ?? '') ? r.pay_to : kindOf(state.config?.pay_to ?? '') ? state.config.pay_to : null));
  receiptLine('Network', text(r.network) ? `Stellar ${text(r.network)}` : null);
  const hash = hexOf(r.tx_hash, 64);
  let link = null;
  try { link = new URL(r.explorer).protocol === 'https:' ? r.explorer : null; } catch {}
  receiptLine('Transaction', mono(hash), hash ? mono(link ?? explorer(`tx/${hash}`)) : null);
  receiptLine('On-chain memo (hash)', mono(hexOf(r.memo, 64)));
}

/**
 * RECEIPT fills the receipt and prints it; it never shows on screen. A 202
 * left the row without its receipt fields: the server has them once it settles.
 */
async function printReceipt() {
  const s = state.stage;
  if (!s?.receipt) return;
  if (!Number.isFinite(s.receipt.created) && s.receipt.order) {
    try {
      const res = await fetch(`/orders/${encodeURIComponent(s.receipt.order)}`);
      const row = res.ok ? await res.json() : null;
      if (row?.status === 'delivered') s.receipt = { ...s.receipt, ...row, funding: s.receipt.funding };
    } catch {}
  }
  if (state.stage !== s) return;
  fillReceipt(s.receipt);
  el.receipt.hidden = false;
  el.body.classList.add('has-receipt');
  window.print();
}

window.addEventListener('afterprint', () => {
  el.receipt.hidden = true;
  el.body.classList.remove('has-receipt');
});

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
    const first = state.places.find((p) => !p.rare && !p.bad);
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
  el.connect.addEventListener('click', () => (state.wallet ? disconnectWallet() : connectWallet()));
  el.act.addEventListener('click', onAct);
  el.back.addEventListener('click', closeStage);
  el.lostBack.addEventListener('click', closeStage);
  el.print.addEventListener('click', printReceipt);
  el.lostRetry.addEventListener('click', () => {
    const s = state.stage;
    if (!s) return;
    el.stamp.hidden = true;
    el.hero.classList.remove('is-lost');
    el.lost.hidden = true;
    el.deal.hidden = false;
    s.phase = 'ready';
    grab(s);
  });
}

async function boot() {
  wire();
  try {
    const res = await fetch('/config');
    if (!res.ok) throw new Error(String(res.status));
    state.config = await res.json();
    el.word.maxLength = limits().maxPrefix;
  } catch {
    setEmpty('SERVER DOWN');
    splash.down();
    return;
  }
  openFeed();
}

// A stranger's first visit: GAUDY in front of the drop, which boots underneath.
// For a returning buyer this is a no-op; ?card renders the social card alone.
const splash = createSplash({
  art: painterArt({ src: './assets/painter.webp' }),
  onGrab: (hit) => openStage(hit, null),
});
if (!splash.card) boot();

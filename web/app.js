/**
 * The drop. The visitor's machine grinds in Web Workers (src/grind): the feed
 * rains addresses, a hunt keeps finding one word, and either goes huge to be
 * bought, and comes back yours. YOURS lists what a wallet bought, GALLERY the
 * campaign's NFTs, and the same card opens each. The module (pkg/gaudy.js) prices, builds and
 * checks every sale; src/net reads the chain and src/sale runs the two sales.
 * Every visual decision lives in theme.css; this file sets classes and text.
 * The wallet kit (dist/wallet.js) loads on the first CONNECT.
 */
import init, * as gaudy from './pkg/gaudy.js';
import { ALPHABET, LEN, kindOf, litMask } from './strkey.js';
import { createSplash } from './splash.js';
import { painterArt } from './art-painter.js';
import { ibexArt } from './art-ibex.js';
import { createDrips } from './drips.js';
import { reloadIfPending, startReload } from './reload.js';
import { createGrinder } from './src/grind/grinder.js';
import { handheld } from './src/grind/pool.js';
import { paintToken } from './src/campaign/token.js';
import { createCache } from './src/net/cache.js';
import { createCampaign } from './src/net/campaign.js';
import { createHorizon } from './src/net/horizon.js';
import { createLiveRate } from './src/net/rate.js';
import { createTaken } from './src/net/registry.js';
import { createRpc } from './src/net/rpc.js';
import { createStellar } from './src/net/stellar.js';
import { createTokens } from './src/net/tokens.js';
import { offerAccount, payAccount } from './src/sale/account.js';
import { offerContract, payContract, settlePending } from './src/sale/contract.js';
import { createDeliveries, createEscrows } from './src/sale/escrows.js';
import { toBase64 } from './src/net/bytes.js';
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
  found: $('found'), foundSay: $('found-say'), foundAddr: $('found-addr'), foundPrice: $('found-price'), foundEur: $('found-eur'),
  pager: $('pager'), foundPrev: $('found-prev'), foundCount: $('found-count'), foundNext: $('found-next'), foundNewest: $('found-newest'),
  foundFunding: $('found-funding'), foundGrab: $('found-grab'), foundX: $('found-x'), foundArt: $('found-art'), foundWhat: $('found-what'), foundTraits: $('found-traits'),
  frozen: $('frozen'), missed: $('missed'), missedN: $('missed-n'),
  feedDown: $('feed-down'), feed: $('feed'),
  empty: $('feed-empty'), emptyBig: $('empty-big'),
  nav: [...document.querySelectorAll('.nav [data-to]')], navHelp: $('nav-help'),
  views: { feed: $('view-feed'), gallery: $('view-gallery'), yours: $('view-yours') },
  galleryCount: $('gallery-count'), galleryMsg: $('gallery-msg'), galleryCrews: $('gallery-crews'), galleryLevels: $('gallery-levels'), galleryList: $('gallery-list'),
  yoursTitle: $('yours-title'), yoursMsg: $('yours-msg'), yoursConnect: $('yours-connect'), yoursList: $('yours-list'), disconnect: $('disconnect'),
  stage: $('stage'), back: $('stage-back'), stageWallet: $('stage-wallet'), how: $('how'), stageHelp: $('stage-help'),
  heroWrap: $('hero-wrap'), hero: $('hero'), heroPre: $('hero-pre'), heroWord: $('hero-word'), heroPost: $('hero-post'), stamp: $('stamp'), what: $('what'),
  member: $('member'), nft: $('nft'), nftArt: $('nft-art'), nftTag: $('nft-tag'),
  about: $('about'), nftFacts: $('nft-facts'), nftWhat: $('nft-what'), nftTraits: $('nft-traits'), nftState: $('nft-state'),
  deal: $('deal'), price: $('price'), funding: $('funding'), act: $('act'), status: $('status'),
  consent: $('consent'), consentBox: $('consent-box'),
  lost: $('lost'), lostWhy: $('lost-why'), lostDetail: $('lost-detail'), lostRetry: $('lost-retry'), lostBack: $('lost-back'),
  own: $('own'), ownNote: $('own-note'), copy: $('copy'), send: $('send'), deploy: $('deploy'),
  watch: $('watch'), share: $('share'), print: $('print'), tx: $('tx'), yours: $('yours'),
  lore: $('lore'), loreBack: $('lore-back'), loreArt: $('lore-art'), loreTitle: $('lore-title'), loreAt: $('lore-at'), descent: $('descent'), loreHunt: $('lore-hunt'), galleryLore: $('gallery-lore'),
  help: $('help'), helpBack: $('help-back'), helpPlain: $('help-c-plain'), helpPlaced: $('help-c-placed'), helpCampaign: $('help-campaign'),
  receipt: $('receipt'), receiptBack: $('receipt-back'), receiptOut: $('receipt-out'),
  paper: $('paper'), rcSeller: $('rc-seller'), rcLines: $('rc-lines'),
};

const drips = createDrips(el.heroWord, $('drips'));

const MAX_ROWS = 48;
/** Finds after which a hunt ends: it has shown enough to pick from. */
const MAX_FINDS = 20;
/** The page's network (gate.js), and its module: the same code, compiled for each. */
const { network } = document.documentElement.dataset;
const wasmUrl = network === 'testnet' ? new URL('./pkg/gaudy_bg.wasm', import.meta.url) : new URL('./pkg/mainnet_bg.wasm', import.meta.url);
if (network === 'testnet') document.querySelector('.mark').href = './?network=testnet';
const reduced = matchMedia('(prefers-reduced-motion: reduce)');
const narrow = matchMedia('(max-width: 900px)');

/** The module's config, the chain, what the browser keeps and the grinder, once `boot` has them. */
const app = {
  site: null, rpc: null, chain: null, horizon: null, escrows: null, deliveries: null, rate: null, grinder: null,
  // While a campaign runs: its settings, its server, and whether a word is taken.
  campaign: null, server: null, taken: null, tokens: null,
  /** Its last NFT is out: nothing to hunt or buy. */
  over: false,
};

const state = {
  /** What shows under the card: the feed, the gallery or YOURS. */
  view: 'feed',
  /** The gallery's filters. */
  crew: null,
  level: null,
  mode: 'G',
  /** The second character of a from-the-top placement: any of A–D, the buyer's pick. */
  second: 'A',
  deployer: null,
  paused: false,
  held: [],
  missed: 0,
  queue: [],
  hits: new Map(),
  /** The words on the rows still for sale: each shows once at a time. */
  words: new Set(),
  /** When each word last went on a row, for its cool-down. */
  shownAt: new Map(),
  /** This window's find, the first (the best while the splash is up): it goes on a row when the window closes. */
  next: null,
  wallet: null,
  kit: null,
  kps: 0,
  tried: 0,
  /** The live rate's inputs (`src/net/rate.js`), once read. */
  quote: null,
  /** Stroops a G buyer also puts into the new account, from the ledger. */
  funding: null,
  places: [],
  /** The live hunt: its placement, when it started, and its ETA. */
  hunt: null,
  /** The splash shows its find: the grinders rest until ENTER. */
  resting: false,
  /**
   * The id of the last hunt. Only its finds count, the stragglers of one
   * that just ended too; counting on drops them all.
   */
  huntId: 0,
  /** That hunt as a campaign's token records it: its word as typed, and where it was placed. */
  typed: null,
  finds: [],
  shown: 0,
  stage: null,
  /** What opened Help, to focus again. */
  helpFrom: null,
  /** This session's sales: they show in YOURS before Horizon has them. */
  sales: [],
  /** Salts of sales closed tabs left, waiting for their card. */
  recovered: [],
  /** The receipt asked for last, and the button that asked; none once its card closes. */
  receipt: null,
};

// ── small things ───────────────────────────────────────────────────────────

const short = (a) => `${a.slice(0, 4)}…${a.slice(-4)}`;
const nf = new Intl.NumberFormat('en-US');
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
  if (s < 5400) return `${Math.round(s / 60)} MIN`;
  if (s < 172800) return `${Math.round(s / 3600)}H`;
  if (s < 3.15e7) return `${Math.round(s / 86400)}D`;
  return `${si(s / 3.156e7)}Y`;
}

/** The same for a screen reader: "5 minutes". */
function etaWords(s) {
  if (!Number.isFinite(s)) return 'an unknown time';
  const [n, unit] = s < 90 ? [s, 'second'] : s < 5400 ? [s / 60, 'minute'] : s < 172800 ? [s / 3600, 'hour'] : s < 3.15e7 ? [s / 86400, 'day'] : [s / 3.156e7, 'year'];
  const r = Math.max(1, Math.round(n));
  return `${nf.format(r)} ${unit}${r === 1 ? '' : 's'}`;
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

/** The XLM a G buyer puts into the new account, on top of the price. */
function paintFunding(target, stroops) {
  target.hidden = !stroops;
  target.textContent = stroops ? `+${xlm(stroops)} XLM INTO YOUR ACCOUNT` : '';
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
  b.setAttribute('aria-label', `${wordsOf(hit).join(' ')}, ${hit.address}`);
  const addr = node('span', 'addr');
  paintAddress(addr, hit);
  // The cost column stays empty until the row is sold.
  b.append(addr, node('span', 'cost'));
  li.append(b);
  return li;
}

const wordsOf = (hit) => hit.words.map((w) => w.word);

/** Its words may go on another row. */
function freeWords(hit) {
  for (const w of wordsOf(hit)) state.words.delete(w);
}

function place(hit) {
  // One row per word: the same word twice on screen reads as spam. Only
  // rows still for sale hold their word; a sold row gives way to a fresh hit.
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
  for (const w of words) state.words.add(w);
  el.feed.prepend(row(hit));
  if (hit.kind === 'G') {
    splash.offer(hit);
    // The splash shows one find: the grinders rest until ENTER.
    if (splash.up && splash.hit && !state.resting) {
      state.resting = true;
      rest();
      // Finds already waiting for their turn stay unseen too.
      for (const waiting of state.queue.splice(0)) drop(waiting);
      drop(state.next);
      state.next = null;
    }
  }
  while (el.feed.children.length > MAX_ROWS) {
    const last = el.feed.lastElementChild;
    const old = state.hits.get(last.firstElementChild?.dataset.id);
    if (old && !old.sold) freeWords(old);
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

/** Bought by this visitor (`yours`), or taken by another: the address shows as sold everywhere. */
function markSold(address, yours) {
  for (const hit of [...state.hits.values(), ...state.finds]) {
    if (hit.address !== address || hit.sold) continue;
    hit.sold = yours ? 'YOURS' : 'TAKEN';
    const button = el.feed.querySelector(`[data-id="${hit.id}"]`);
    if (!button) continue;
    button.classList.add('is-gone');
    button.classList.toggle('is-yours', yours);
    button.disabled = true;
    button.setAttribute('aria-label', `${button.getAttribute('aria-label')}, ${hit.sold.toLowerCase()}`);
    freeWords(hit);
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

/** Highest tier first, then price: by price alone, long plain words from the top would come first. */
function better(a, b) {
  const rank = (hit) => [tierOf(hit), hit.price, hit.bits];
  const [x, y] = [rank(a), rank(b)];
  const k = x.findIndex((v, i) => v !== y[i]);
  return k >= 0 && x[k] > y[k];
}

/**
 * A feed find: the window keeps its first one whose words are not cooling
 * down, so a legendary word or a Molten one is as rare on the rows as in the
 * grind. The splash, which shows one find, gets the best of its window. The
 * others go at once, not when the window closes: an engine holds only so many
 * finds, a hunt's included.
 */
function onFeed(hit) {
  // Resting on the splash's find: one still in flight from a worker stays unseen.
  if (state.resting) return drop(hit);
  const now = performance.now();
  const cooldown = app.site.feed.cooldownSecs * 1000;
  const cooling = wordsOf(hit).some((w) => now - (state.shownAt.get(w) ?? -Infinity) < cooldown);
  if (cooling || (state.next && !(splash.up && better(hit, state.next)))) return drop(hit);
  drop(state.next);
  state.next = hit;
}

/** The end of a feed window: its find goes on a row. */
function closeWindow() {
  const hit = state.next;
  if (!hit) return;
  state.next = null;
  for (const w of wordsOf(hit)) state.shownAt.set(w, performance.now());
  onHit(hit);
}

/** Since when the grinders rest, or null while they grind. */
let restedAt = null;
/**
 * The grinders rest while the splash shows its find, while the page is
 * hidden, and under a card, in the gallery and in YOURS unless a hunt runs:
 * nobody looks, and they take the whole machine. The feed holds still under a
 * card, so its row is still there after. Their finds stay for sale, and a
 * hunt goes on from where it was.
 */
function rest() {
  const on = state.resting || document.hidden || ((state.view !== 'feed' || !!state.stage) && !state.hunt);
  if (!app.grinder || on === (restedAt !== null)) return;
  app.grinder.rest(on);
  const now = performance.now();
  if (on) {
    restedAt = now;
    return;
  }
  // The rest counts neither in a hunt's ETA nor in the rate.
  if (state.hunt) state.hunt.t0 += now - restedAt;
  state.tried = 0;
  rated = now;
  restedAt = null;
}
document.addEventListener('visibilitychange', rest);

let rated = performance.now();
function tickRate() {
  if (restedAt !== null) return;
  const now = performance.now();
  const kps = (state.tried * 1000) / (now - rated);
  state.tried = 0;
  rated = now;
  state.kps = kps;
  el.kps.textContent = si(kps);
}

function clearFeed() {
  const hits = [...state.queue, ...state.held, state.next, ...state.hits.values()];
  state.queue = [];
  state.held = [];
  state.next = null;
  state.missed = 0;
  state.hits.clear();
  state.words.clear();
  hits.forEach(drop);
  el.feed.replaceChildren();
  paintMissed();
}

/** (Re)starts the grinders for the mode: G, or C for the deployer. `boot` opens it first. */
function openFeed() {
  if (!app.grinder || app.over) return;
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
  el.pause.setAttribute('aria-pressed', String(paused));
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
/** Whether something lies over the feed that Escape and the browser's Back lead out of. */
const inside = () => !splash.up && (covered() || state.view !== 'feed');

/** Out of the topmost thing: the receipt, Help, the lore, the card, then the view. */
function goBack() {
  if (!el.receipt.hidden) closeReceipt();
  else if (!el.help.hidden) closeHelp();
  else if (!el.lore.hidden) closeLore();
  else if (!el.stage.hidden) closeStage();
  else openView(app.over ? 'gallery' : 'feed');
}

/**
 * The browser's Back does what Escape does instead of leaving the site, which
 * would lose the finds: while something is open, one entry of history stands
 * for it.
 */
function guardBack() {
  if (inside() && !history.state?.inside) history.pushState({ inside: true }, '');
}
addEventListener('popstate', () => {
  if (!inside()) return;
  goBack();
  guardBack();
});

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape' && inside()) {
    e.preventDefault();
    // A held key would close the next salt's card too, and its record with it.
    if (e.repeat) return;
    goBack();
    return;
  }
  if (e.key !== ' ' || covered() || state.view !== 'feed') return;
  if (e.target.closest?.('a, button, input, textarea, select, [contenteditable="true"]')) return;
  e.preventDefault();
  if (!e.repeat) setPaused(!state.paused);
});

// ── mode and deployer ──────────────────────────────────────────────────────

function setMode(mode) {
  if (mode === state.mode) return;
  state.mode = mode;
  for (const b of el.modes) b.setAttribute('aria-pressed', String(b.dataset.mode === mode));
  // A campaign's C addresses are deployed by its NFT contract: nobody types a deployer.
  el.deployer.hidden = mode !== 'C' || !!app.campaign;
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
  if (/[^A-Z2-7?]/.test(word)) return tell('A–Z and 2–7 only. ? stands for any character.', 'bad');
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
    el.chips.querySelector('.second')?.focus();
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
    const where = p.prefix ? ['as its first letters', 'from the top', 'after the first two characters'][p.from] : 'at the end';
    const eur = euro(p.price);
    chip.setAttribute('aria-label', `Hunt ${p.prefix || p.suffix}, ${where}, about ${etaWords(secs)}, ${xlm(p.price)} XLM${eur ? `, about ${eur}` : ''}`);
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
  state.hunt = { ...p, t0: performance.now(), eta: state.kps ? 2 ** p.bits / state.kps : NaN };
  state.places = [];
  tell('');
  paintChips();
  paintFound();
  paintHunting();
  // The chip that was pressed is gone.
  if (document.activeElement === el.body) el.huntStop.focus();
  app.grinder.hunts([{ id: ++state.huntId, prefix: p.prefix, suffix: p.suffix }]);
  // Its finds keep it.
  state.typed = { id: state.huntId, word: typed(el.word), prefix: p.prefix, suffix: p.suffix };
  if (p.word) stopIfTaken(p, state.huntId);
}

/** A campaign's word sells once: nobody grinds for one that is taken. */
async function stopIfTaken(p, id) {
  const taken = await app.taken(state.mode, p).catch(() => false);
  if (!taken || state.huntId !== id) return;
  endHunt();
  // No longer the hunt's: finds still on their way from the workers are dropped.
  state.huntId++;
  clearFinds();
  paintFound();
  tell(`${p.word} is taken: each word sells once.`, 'bad');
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
  const found = state.finds.length;
  const finding = found > 0;
  const spent = (performance.now() - h.t0) / 1000;
  const left = h.eta - spent;
  const late = !finding && !(left > 0);
  el.hunting.classList.toggle('is-finding', finding);
  el.hunting.classList.toggle('is-late', late);
  if (finding) {
    el.huntingBar.style.width = `${(found / MAX_FINDS) * 100}%`;
    el.huntingEta.replaceChildren(node('b', null, String(found)), `/${MAX_FINDS} FOUND`);
    return;
  }
  el.huntingBar.style.width = Number.isFinite(h.eta) ? `${Math.min(spent / h.eta, 1) * 100}%` : '0%';
  el.huntingEta.textContent = late ? 'OVERDUE' : eta(left);
}

/** The hunt is over (its ✕, or enough finds): the grinders stop hunting, the finds stay. */
function endHunt() {
  if (!state.hunt) return;
  state.hunt = null;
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
 * A find of the last hunt: it lands in the card under the input, paused feed
 * or not. The first one opens the card; later ones only bump its count, so
 * the find being read stays put.
 */
function onFind(hit) {
  const stale = hit.kind !== state.mode || hit.hunt !== state.huntId;
  if (stale || state.finds.length === MAX_FINDS || state.finds.some((f) => f.address === hit.address)) return drop(hit);
  if (state.typed?.id === hit.hunt) hit.typed = state.typed;
  state.finds.push(hit);
  if (state.finds.length === MAX_FINDS) endHunt();
  else tickHunting();
  needRate();
  paintFound();
  if (state.finds.length > 1) return;
  el.foundSay.textContent = `Found ${wordsOf(hit).join(' ')}, ${xlm(hit.price)} XLM.`;
  if (narrow.matches) {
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
    paintFoundMember(hit);
  }
  el.foundPrice.textContent = xlm(hit.price);
  el.foundEur.replaceChildren(eurTag(hit.price));
  paintFunding(el.foundFunding, hit.kind === 'G' ? state.funding : null);
  el.found.classList.toggle('is-gone', !!hit.sold);
  el.found.classList.toggle('is-yours', hit.sold === 'YOURS');
  el.foundGrab.disabled = hit.sold === 'TAKEN';
  el.foundGrab.textContent = hit.sold ?? 'GRAB';
  const last = n - 1;
  el.pager.hidden = n < 2;
  el.foundCount.replaceChildren(node('b', null, String(state.shown + 1)), `/${n}`);
  el.foundCount.setAttribute('aria-label', `Find ${state.shown + 1} of ${n}`);
  // aria-disabled, not disabled: the button keeps focus at either end.
  el.foundPrev.setAttribute('aria-disabled', String(state.shown === 0));
  el.foundNext.setAttribute('aria-disabled', String(state.shown === last));
  el.foundNewest.hidden = state.shown === last;
}

/** While a campaign runs, the find's member beside it: what this address would mint. */
function paintFoundMember(hit) {
  const on = !!app.campaign;
  const show = (shown) => {
    el.found.classList.toggle('has-art', shown);
    for (const n of [el.foundArt, el.foundWhat, el.foundTraits]) n.hidden = !shown;
  };
  show(on);
  if (!on) return;
  el.foundArt.getContext('2d').clearRect(0, 0, el.foundArt.width, el.foundArt.height);
  el.foundArt.removeAttribute('aria-label');
  delete el.foundArt.dataset.address;
  el.foundWhat.textContent = '';
  el.foundTraits.replaceChildren();
  memberOf(hit).then((m) => {
    if (el.foundAddr.dataset.address !== hit.address) return;
    el.foundWhat.textContent = memberName(hit.kind, m.claim);
    el.foundArt.setAttribute('aria-label', `With it: ${el.foundWhat.textContent}, wearing ${m.claim.word}`);
    paintTraits(el.foundTraits, m.drawn);
    return paintMember(el.foundArt, hit, m).then(() => {
      // the address whose member the canvas now shows
      if (el.foundAddr.dataset.address === hit.address) el.foundArt.dataset.address = hit.address;
    });
  }).catch(() => {
    // no picture: the find takes the card's whole width again
    if (el.foundAddr.dataset.address !== hit.address) return;
    show(false);
  });
}

function showFind(i) {
  state.shown = Math.max(0, Math.min(i, state.finds.length - 1));
  paintFound();
}

/** The card's ✕: done with this word. A hunt still running stops with it. */
function dismissFound() {
  endHunt();
  state.huntId++;
  clearFinds();
  paintFound();
  onWord();
  el.word.focus();
  reloadIfPending();
}

/** A new mode or deployer: nothing of the old hunt carries over. */
function resetHunt() {
  state.hunt = null;
  state.huntId++;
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
    // Kept, so the card shows what comes with the address before it can be bought.
    if (state.stage?.token) state.stage.token.checking = checkToken(state.stage).catch(() => {});
  } catch {
    // Closing the picker rejects too: that is a cancel, not an error worth shouting.
    const down = !state.kit;
    if (down) say('The wallets did not load. Press CONNECT again.');
    if (down && !state.stage) {
      el.connect.disabled = false;
      el.connect.textContent = 'NOT LOADED';
      el.connect.classList.add('is-bad');
      setTimeout(() => { el.connect.classList.remove('is-bad'); paintWallet(); }, 1800);
      return;
    }
  }
  el.connect.disabled = false;
  paintWallet();
  LOADS[state.view]();
  if (state.view === 'yours' && state.wallet && !state.stage) el.yoursTitle.focus();
}

/** DISCONNECT takes the place of the address, in the same box. */
function placeDisconnect() {
  const { left, top, width, height } = el.connect.getBoundingClientRect();
  Object.assign(el.disconnect.style, { left: `${left}px`, top: `${top}px`, width: `${width}px`, height: `${height}px` });
}

async function disconnectWallet() {
  el.disconnect.hidePopover();
  state.wallet = null;
  paintWallet();
  LOADS[state.view]();
  try {
    await (await kit()).disconnect();
  } catch {
    // The page has forgotten the wallet either way.
  }
}

function paintWallet() {
  el.connect.textContent = state.wallet ? short(state.wallet) : 'CONNECT';
  el.connect.setAttribute('aria-label', state.wallet ? `${short(state.wallet)}: your wallet` : 'Connect a wallet');
  // Connected, a press opens DISCONNECT; the browser closes it on the next press anywhere.
  el.connect.popoverTargetElement = state.wallet ? el.disconnect : null;
  el.connect.classList.toggle('is-on', !!state.wallet);
  el.useWallet.hidden = !state.wallet || state.mode !== 'C';
  el.stageWallet.textContent = state.wallet ? `WALLET ${short(state.wallet)}` : '';
  if (state.stage) paintAct();
}

/**
 * Signs a sale's envelope in the wallet. Whatever stops the wallet is a
 * cancel, with its own reason if it gives one: nothing was signed.
 */
async function signWith(envelope) {
  let reason = '';
  try {
    const signed = await (await kit()).sign(envelope, { networkPassphrase: app.site.passphrase, address: state.wallet });
    if (typeof signed === 'string' && signed) return signed;
  } catch (error) {
    if (typeof error?.message === 'string') reason = error.message;
  }
  throw Object.assign(new Error(reason), { name: 'cancelled' });
}

// ── the stage: buy ─────────────────────────────────────────────────────────

/** The card's price: XLM large, the euro value small beside it, the funding a G buyer adds under them. */
function paintPrice(hit) {
  const x = node('span', 'amount', xlm(hit.price));
  x.append(node('small', null, 'XLM'));
  el.price.replaceChildren(x, eurTag(hit.price));
  paintFunding(el.funding, hit.kind === 'G' ? state.funding : null);
}

/**
 * The part of an address the card sets large: the span that prices it, or for
 * one read from the chain the first place its word stands. None for an address
 * without a word.
 */
function mainSpan({ address, words, word }) {
  if (words?.length) {
    const rank = (w) => [w.word === word ? 1 : 0, TIERS[w.tier] ?? 0, w.len];
    const over = (a, b) => { const k = a.findIndex((v, i) => v !== b[i]); return k >= 0 && a[k] > b[k]; };
    return words.reduce((best, w) => (over(rank(w), rank(best)) ? w : best));
  }
  const start = word ? address.indexOf(word) : -1;
  return start < 0 ? null : { start, len: word.length };
}

/**
 * The address on the card: its word as wide as the card, with the letters
 * before it when they are only its first one or two, and the rest set as wide,
 * two rows under it, or over it for a word at the end.
 */
function paintHero(hit) {
  const { address } = hit;
  const span = mainSpan(hit) ?? { start: 0, len: 0 };
  const lit = litMask(hit.words ?? []);
  const from = span.start <= 2 ? 0 : span.start;
  const to = span.start + span.len;
  const big = [...address.slice(from, to)].map((c, i) => node('span', from + i >= span.start ? 'w' : null, c));
  const small = (target, a, b) => {
    target.replaceChildren(...[...address.slice(a, b)].map((c, i) => (lit[a + i] ? node('b', null, c) : document.createTextNode(c))));
    // two even rows, or one of what is left beside a word in the middle
    target.style.setProperty('--n', b - a > 14 ? Math.ceil((b - a) / 2) : Math.max(b - a, 14));
  };
  small(el.heroPre, 0, from);
  small(el.heroPost, to, LEN);
  el.heroWord.replaceChildren(...big);
  el.heroWord.style.setProperty('--n', Math.max(big.length, 5));
  el.hero.className = 'hero';
  el.hero.setAttribute('aria-label', address);
}

/** The card, on `hit`, with nothing of the last one left on it. */
function openCard(hit, from, phase) {
  state.stage = { hit, phase, from };
  el.stage.dataset.kind = hit.kind;
  paintHero(hit);
  el.what.textContent = hit.kind === 'G' ? 'Stellar account' : app.campaign ? 'Stellar contract' : 'Stellar contract salt';
  el.back.textContent = state.view.toUpperCase();
  el.lost.hidden = true;
  el.own.hidden = true;
  el.deal.hidden = true;
  el.yours.replaceChildren();
  el.stamp.hidden = true;
  el.stage.hidden = false;
  el.stage.scrollTop = 0;
  cover();
  say('');
  paintWallet();
  requestAnimationFrame(() => { if (state.stage?.hit === hit) drips.draw(hit.address); });
}

function openStage(hit, from) {
  // Which of its words prices it: a campaign's NFT wears that one.
  hit.word ??= wordOf(hit.address, hit.typed);
  openCard(hit, from, 'ready');
  paintPrice(hit);
  needRate();
  // The funding a G buyer adds comes from the ledger's base reserve: read on
  // the first card, cached a minute.
  if (hit.kind === 'G') {
    app.chain.baseReserve().then((reserve) => {
      state.funding = gaudy.funding(reserve);
      if (state.stage?.hit === hit) paintFunding(el.funding, state.funding);
    }).catch(() => {});
  }
  openToken(state.stage);
  el.consentBox.checked = false;
  el.consent.classList.remove('is-asked');
  el.deal.hidden = false;
  paintAct();
  // Focused now: a frame later it would take the focus back from a buyer who
  // has already pressed something.
  el.act.focus({ preventScroll: true });
}

/** Whether a card or Help lies over the page. */
const covered = () => !el.stage.hidden || !el.help.hidden || !el.lore.hidden;

/** The page under a card or Help takes no focus and no clicks, nor the card under Help. */
function cover() {
  el.body.classList.toggle('is-staged', covered());
  for (const n of document.querySelectorAll('.chrome, .view, .legal')) n.inert = covered();
  el.stage.inert = !el.help.hidden;
  rest();
  guardBack();
}

/** A salt's card closed sooner was not read, whatever closed it: the salt shows again on the next visit. */
const READ_MS = 1000;

/** Phases the stage can close in: none from the wallet's signature to the chain's answer, which always shows. */
const CLOSABLE = new Set(['ready', 'connecting', 'check', 'lost', 'won', 'shown']);

function closeStage() {
  const s = state.stage;
  if (!s || !CLOSABLE.has(s.phase)) return;
  state.stage = null;
  el.stage.hidden = true;
  drips.clear();
  dropReceipt();
  cover();
  // Only a card that showed the salt lets it go.
  if (s.salted && performance.now() - s.wonAt >= READ_MS) forgetSalt(s.sale).catch(() => {});
  // Consented to, but never sent: the server has nothing to deliver.
  if (s.hit.claimed && !s.hit.sent) app.deliveries.delete(s.hit.address).catch(() => {});
  const kept = keepFind(s);
  drop(s.hit);
  if (state.view === 'yours' && s.phase === 'won') openYours();
  if (kept) el.foundGrab.focus();
  else if (s.from?.isConnected && !s.from.disabled) s.from.focus({ preventScroll: true });
  else el.views[state.view].querySelector('.hit:not(:disabled), .tile:not(:disabled)')?.focus({ preventScroll: true });
  if (!showRecovered()) reloadIfPending();
}

/**
 * A sale the buyer consented to that did not happen but can be tried again:
 * its find stays in the card under the input, and so holds off a reload,
 * which would lose its key. True if it stays.
 */
function keepFind({ hit, phase, retry }) {
  const again = phase === 'lost' ? retry : !['won', 'shown'].includes(phase) && el.consentBox.checked;
  if (!again || !hit.find) return false;
  if (!state.finds.includes(hit)) state.finds.push(hit);
  state.shown = state.finds.indexOf(hit);
  if (state.finds.length >= MAX_FINDS) endHunt();
  paintFound();
  return true;
}

const PHASES = {
  ready: (s) => [!state.wallet ? 'CONNECT' : asksName(s) ? 'SIGN THE NAME' : 'BUY NOW', false],
  connecting: () => ['CONNECTING…', true],
  check: () => ['CHECKING…', true],
  sign: () => ['CONFIRM IN YOUR WALLET', true],
  submit: () => ['SENDING…', true],
};

function setPhase(phase) {
  const s = state.stage;
  s.phase = phase;
  el.back.disabled = !CLOSABLE.has(phase);
  clearTimeout(slow);
  if (phase === 'submit') slow = setTimeout(() => state.stage === s && s.phase === 'submit' && say('No answer from the network yet. This can take five minutes. Keep this page open.'), SLOW_MS);
  paintAct();
}

function paintAct() {
  const s = state.stage;
  const paint = PHASES[s?.phase];
  if (!paint) return;
  const [label, busy] = paint(s);
  el.act.textContent = label;
  el.act.disabled = busy;
  el.act.setAttribute('aria-busy', String(s.phase !== 'ready' && busy));
  // BUY NOW stays focusable without the consent: a press shows what it waits for.
  el.act.setAttribute('aria-disabled', String(s.phase === 'ready' && !!state.wallet && !el.consentBox.checked));
  el.consentBox.disabled = !['ready', 'check'].includes(s.phase);
  // Disabled while it worked, the button lost the focus.
  if (!busy && document.activeElement === el.body && el.help.hidden) el.act.focus({ preventScroll: true });
}

/** Sending this long: the page says so. */
const SLOW_MS = 10_000;
let slow = 0;

/** BUY NOW pressed before the consent: the consent line lights up and takes the focus. */
function askConsent() {
  el.consent.classList.add('is-asked');
  say('Tick the box first.');
  el.consentBox.focus();
}

function say(text) {
  el.status.textContent = text;
  if (text) el.status.scrollIntoView({ block: 'nearest' });
}

/**
 * A press does one thing: it connects, signs the name, or pays. A browser lets
 * a page open a wallet's window only while it handles a press, and one per
 * press, so all that needs waiting for was done when the consent was ticked
 * (`prepare`).
 */
async function onAct() {
  const s = state.stage;
  if (!s || s.phase !== 'ready') return;
  if (!state.wallet) {
    setPhase('connecting');
    await connectWallet();
    if (state.stage !== s) return;
    // A campaign card shows what comes with the address before BUY NOW can be pressed.
    if (s.token?.checking) {
      setPhase('check');
      await s.token.checking;
      if (state.stage !== s) return;
    }
    setPhase('ready');
    if (s.token?.refused === 'word') return loseWord(s);
    return onConsent();
  }
  if (!el.consentBox.checked) return askConsent();
  if (!offered(s)) {
    await prepare(s);
    if (state.stage === s && s.phase === 'ready' && !el.status.textContent) say('Checked again. Press once more to open your wallet.');
    return;
  }
  say('');
  return asksName(s) ? signName(s) : saleStep(s, s.hit.kind === 'G' ? payAccount : payContract);
}

/** An offer older than this when its button is pressed is made again: the wallet needs time left to sign (`valid_secs`, five minutes). */
const OFFER_MS = 120_000;
const offered = (s) => !!s.offer && Date.now() - s.offeredAt < OFFER_MS;

/** The consent ticked: everything the wallet will be asked for is made ready. */
function onConsent() {
  el.consent.classList.remove('is-asked');
  if (el.consentBox.checked) say('');
  paintAct();
  const s = state.stage;
  if (el.consentBox.checked && state.wallet && s?.phase === 'ready' && !offered(s)) prepare(s);
}

/** Everything a sale needs but the wallet: the campaign's claim, the chain's answers and the transaction to sign. */
async function prepare(s) {
  const { hit } = s;
  say('');
  s.offer = null;
  setPhase('check');
  // A sale sent without an answer is tried again as it was: a new claim would date after its payment.
  if (s.token && !hit.unanswered && !(await claimToken(s))) return;
  const offer = await saleStep(s, hit.kind === 'G' ? offerAccount : offerContract);
  if (!offer) return;
  s.offer = offer;
  s.offeredAt = Date.now();
  setPhase('ready');
}

/**
 * One step of a sale: the module builds it (`offer…`), then the wallet signs
 * and the chain decides (`pay…`). Returns the offer, or nothing once the card
 * shows how the sale ended.
 */
async function saleStep(s, step) {
  const { hit, offer } = s;
  let result;
  try {
    result = await step({
      gaudy,
      chain: app.chain,
      engine: app.grinder.engineFor(hit.find),
      find: hit.find,
      wallet: state.wallet,
      deployer: state.deployer,
      offer,
      sign: signWith,
      hold: s.token ? (signed) => holdWord(hit, signed) : undefined,
      escrows: app.escrows,
      onStep: (phase) => {
        // From here on a payment may land, and the server has it to deliver.
        if (phase === 'submit') hit.sent = true;
        if (state.stage === s) setPhase(phase);
      },
    });
  } catch (error) {
    if (state.stage !== s) return null;
    // Nothing was signed: the same offer still stands.
    if (error.name === 'cancelled') {
      setPhase('ready');
      say(error.message ? `Not signed: ${error.message.slice(0, 160)}` : 'Not signed.');
      return null;
    }
    s.offer = null;
    if (error.name === 'unknown') {
      app.horizon.forget(state.wallet);
      hit.unanswered = true;
      // A C payment without an answer stays in its escrow: trying again waits for it.
      lose(hit.kind === 'C' ? 'pending' : 'unknown');
    } else lose(error.name, error.message);
    return null;
  }
  if (result.status === 'offer') return state.stage === s ? result : null;
  s.offer = null;
  if (result.status === 'bought' && s.token) deliver(s, result);
  if (state.stage !== s) return null;
  if (result.status === 'bought') win(result);
  else if (result.status === 'lowfunds') lose('lowfunds', `This takes ${xlm(result.needs)} XLM. Your wallet can spend ${xlm(result.has)}. Nothing moved.`);
  else lose(result.status);
  return null;
}

/** Why a sale did not happen, by the `status` it returned or the `name` of what it threw. */
const LOSSES = {
  taken: ['TAKEN', 'This address is already sold. Nothing moved.', null],
  expired: ['TOO SLOW', 'The transaction expired. Nothing moved.', 'TRY AGAIN'],
  failed: ['REKT', 'Refused by the network. Check that your wallet holds enough XLM. Nothing moved.', 'TRY AGAIN'],
  badsig: ['BAD SIG', 'The wallet changed the payment or signed with another account. Nothing moved.', 'TRY AGAIN'],
  lowfunds: ['NO FUNDS', '', 'TRY AGAIN'],
  noaccount: ['NO FUNDS', 'Your wallet has no XLM on this network. Add some, then try again. Nothing moved.', 'TRY AGAIN'],
  gone: ['GONE', 'This address is gone. Pick another.', null],
  mismatch: ['GONE', 'This address is gone. Pick another.', null],
  price: ['NEW PRICE', 'This page is out of date. Reload it. Nothing moved.', null],
  word: ['TAKEN', 'This word is taken: each word sells once. Nothing moved.', null],
  over: ['GONE', 'Every NFT is out: the drop is over. Nothing moved.', null],
  release: ['OLD PAGE', 'This page is out of date. Reload it. Nothing moved.', null],
  offline: ['NO SIGNAL', 'The network did not answer. Nothing moved.', 'TRY AGAIN'],
  unknown: ['NO SIGNAL', 'No answer from the network yet. If the payment lands, the address shows in YOURS.', null],
  pending: ['NO SIGNAL', 'No answer from the network yet. The payment may still land. TRY AGAIN asks again and never pays twice.', 'TRY AGAIN'],
  sealed: ['PAID', 'The payment went through, but the salt did not open. Keep this browser\'s data and write to us with the transaction.', null],
  error: ['BLOCKED', 'Refused.', 'TRY AGAIN'],
  server: ['NO SIGNAL', 'The server did not answer. Nothing moved.', 'TRY AGAIN'],
};

function lose(kind, detail) {
  const s = state.stage;
  if (!s) return;
  setPhase('lost');
  if (!(kind in LOSSES)) kind = 'error';
  // An account's payment that got no answer may still land, whatever a later try meets.
  if (s.hit.unanswered && s.hit.kind === 'G') kind = 'unknown';
  const [word, why, retry] = LOSSES[kind];
  s.retry = !!retry;
  slam(word, 'is-loss');
  el.hero.classList.add('is-lost');
  el.deal.hidden = true;
  el.lost.hidden = false;
  el.lostWhy.textContent = kind === 'lowfunds' ? detail : why;
  if (kind === 'sealed') el.lostDetail.textContent = `${app.site.seller.email} · ${detail}`;
  else el.lostDetail.textContent = kind === 'error' && typeof detail === 'string' ? detail : '';
  el.lostRetry.hidden = !retry;
  el.lostRetry.textContent = retry ?? '';
  if (kind === 'taken') markSold(s.hit.address, false);
  (retry ? el.lostRetry : el.lostBack).focus({ preventScroll: true });
}

function slam(word, cls) {
  // Won with a picture, it goes on the picture; without, beside the address. A loss goes over the address.
  if (cls === 'is-loss') el.heroWrap.append(el.stamp);
  else if (!el.nft.hidden) el.nftArt.after(el.stamp);
  else el.about.prepend(el.stamp);
  el.stamp.hidden = true;
  el.stamp.className = `stamp ${cls}`;
  el.stamp.textContent = word;
  void el.stamp.offsetWidth;
  el.stamp.hidden = false;
}

// ── the campaign: the NFT a sale delivers ──────────────────────────────────

const hexBytes = (hex) => Uint8Array.from(hex.match(/../g) ?? [], (b) => parseInt(b, 16));
const sleep = (ms) => new Promise((resolve) => setTimeout(resolve, ms));

/**
 * What a find would mint while a campaign runs: the module's claim of its
 * address and the token the session's luck draws for that address alone.
 * Kept on the hit for its session, so the card and the hunt show the same
 * member, and drawn again once the session changes. Rejects as the server did
 * when it gave no session (the next ask tries again).
 */
function memberOf(hit) {
  const session = app.server.luck();
  if (hit.memberOf !== session) {
    hit.memberOf = session;
    hit.member = session.then(({ seed }) => {
      const claim = gaudy.claim(hit.address, hit.typed);
      return { claim, drawn: gaudy.drawToken(gaudy.tokenSeed(hexBytes(seed), hit.address), hit.kind, claim.level, claim.tier) };
    });
    hit.member.catch(() => {});
  }
  return hit.member;
}

/** Draws `hit`'s member into `canvas`, its word on the patch. */
function paintMember(canvas, hit, { claim, drawn }) {
  const crew = crewOf(hit.kind);
  return paintToken(canvas, drawn, { word: claim.word, tier: claim.tier, at: crew.patch });
}

/**
 * The card's member while a campaign runs: drawn at once from the module and
 * the session's luck, then what the server says is still there.
 */
function openToken(s) {
  s.token = null;
  const on = !!app.campaign && !!s.hit.find;
  showNft(on);
  if (!on) return;
  const t = (s.token = {
    /** What the token records of the address, from the module. */
    claim: gaudy.claim(s.hit.address, s.hit.typed),
    /** The member: as drawn, and as the canvas shows it. */
    drawn: null,
    painted: null,
    /** Whether its word is taken, asked before any wallet: `null` for no answer. */
    taken: undefined,
    /** The server's claim, or why there is none: it does not answer, or it refused. */
    answer: null,
    down: false,
    refused: null,
    /** The wallet would not sign the name. */
    noName: false,
    /** Once sold: the delivery, and whether the server refused the name's signature. */
    delivery: null,
    dropped: false,
  });
  paintNft(s);
  // Whether its word is taken, from the chain itself, before any wallet: the
  // server checks it again at the claim.
  app.taken(s.hit.kind, t.claim).catch(() => null).then((taken) => {
    t.taken = taken;
    paintNft(s);
    if (taken) loseWord(s);
  });
  memberOf(s.hit).then(({ drawn }) => {
    t.drawn ??= drawn;
    paintNft(s);
  }).catch(() => {
    t.down = true;
    paintNft(s);
  });
  if (state.wallet) lookAtToken(s);
}

/** The card with its NFT's picture and facts, or without. */
function showNft(on) {
  el.member.classList.toggle('is-nft', on);
  el.nft.hidden = !on;
  el.nftFacts.hidden = !on;
  el.nftFacts.classList.toggle('is-line', state.stage.phase === 'ready');
  el.nftArt.getContext('2d').clearRect(0, 0, el.nftArt.width, el.nftArt.height);
}

/** The card's word is another's: it does not sell. A sale already sent goes on. */
function loseWord(s) {
  if (state.stage === s && s.phase === 'ready' && !s.hit.unanswered) lose('word');
}

/** The server's claim before the consent, for the card alone. */
function lookAtToken(s) {
  checkToken(s).catch((error) => error.code === 'word' && loseWord(s));
}

/** The server's claim of the card's address for the connected wallet: whether its NFT and its name are still there. */
async function checkToken(s, again = true) {
  const t = s.token;
  if (!t || !state.wallet) return null;
  paintNft(s);
  try {
    const answer = await app.server.claim({ address: s.hit.address, buyer: state.wallet, hunt: s.hit.typed });
    Object.assign(t, { answer, down: false, refused: null });
    // The server's draw is the one the token gets; the card shows it, and only a different one counts as a change.
    const looks = (d) => JSON.stringify([d?.background, d?.traits]);
    if (looks(answer.draw) !== looks(t.drawn)) t.drawn = answer.draw;
    paintNft(s);
    return answer;
  } catch (error) {
    // A session the server no longer knows: a new one, with new luck.
    if (error.code === 'session' && again) {
      app.server.forget();
      t.drawn = null;
      return checkToken(s, false);
    }
    if (error.code === 'down' || error.status >= 500) t.down = true;
    else t.refused = error.code;
    paintNft(s);
    throw error;
  }
}

/**
 * The campaign's side of a sale, once the consent is ticked: the server's
 * claim, asked afresh, and the name's consent for the wallet to sign when the
 * name comes with it. What changed shows before the wallet can be opened.
 * False: the sale does not go ahead.
 */
async function claimToken(s) {
  const { hit, token: t } = s;
  const shown = t.answer;
  const luck = t.drawn;
  let answer;
  try {
    answer = await checkToken(s);
  } catch (error) {
    if (state.stage !== s) return false;
    if (['taken', 'release', 'word', 'over'].includes(error.code)) lose(error.code);
    else if (t.down) lose('server');
    else lose('error', `The server refused (${error.code}). Nothing moved.`);
    return false;
  }
  if (state.stage !== s) return false;
  if (answer.price !== hit.price) {
    lose('price');
    return false;
  }
  if (shown && luck !== t.drawn) say('The NFT changed. Look at it before you buy.');
  let preimage = null;
  if (answer.consent) {
    // The wallet signs only the consent the module builds for this address and name.
    try {
      preimage = toBase64(gaudy.consentPreimage(hit.address, t.claim.name, answer.consentNonce, answer.consentUntil));
    } catch {
      // Said below.
    }
    if (preimage !== answer.consent) {
      lose('error', 'The campaign\'s server asked the wallet to sign something other than the name\'s consent.');
      return false;
    }
  }
  const { nonce } = await app.server.luck();
  // The server keeps the consent it offered, so a name already signed stays signed.
  const consent = hit.claimed?.preimage === preimage ? hit.claimed.consent : undefined;
  hit.claimed = { nonce, preimage, consent };
  await keepDelivery(hit);
  return true;
}

/** Two buyers may sign for one word: the server lets the first one's payment go out, and the other's stays here. */
async function holdWord(hit, { hash, maxTime }) {
  try {
    await app.server.hold({ nonce: hit.claimed.nonce, address: hit.address, buyer: state.wallet, hash, until: maxTime });
  } catch (error) {
    if (error.code === 'down') throw error;
    throw Object.assign(new Error(`The server refused (${error.code}). Nothing moved.`), { name: error.code });
  }
}

/** Whether the wallet has still to sign the name's consent: the card's next press. */
function asksName({ hit, offer, token }) {
  return !!offer && !!hit.claimed?.preimage && !hit.claimed.consent && !token?.noName;
}

/** The name refused, then wanted after all: the card's button asks for it again. */
function signAgain(s) {
  if (state.stage !== s || s.phase !== 'ready') return;
  s.token.noName = false;
  say('');
  paintNft(s);
  paintAct();
  el.act.focus({ preventScroll: true });
}

/** The wallet signs the name's consent, or the sale goes on without the name. */
async function signName(s) {
  const { hit, token: t } = s;
  say('');
  setPhase('sign');
  try {
    hit.claimed.consent = await (await kit()).signAuthEntry(hit.claimed.preimage, { networkPassphrase: app.site.passphrase, address: state.wallet });
    await keepDelivery(hit);
  } catch {
    t.noName = true;
    say('The wallet did not sign the name: BUY NOW buys the address and its NFT without it.');
  }
  paintNft(s);
  setPhase('ready');
  // The wallet took its time: BUY NOW gets a fresh offer rather than one more press.
  if (!offered(s)) await prepare(s);
}

/**
 * Keeps what a later visit needs to tell the server of a sale, before the
 * wallet signs it: a tab may close from then on. `sale`: its hash and salt,
 * once it landed. Returns the record. Its nonce and its consent are the
 * find's, so a card closed and opened again tells the server the same.
 */
async function keepDelivery(hit, sale) {
  const { nonce, consent } = hit.claimed;
  const record = { address: hit.address, nonce, hunt: hit.typed, consent, ...sale };
  await app.deliveries.put({ ...record, at: Date.now() }).catch(() => {});
  return record;
}

/**
 * Whether the server's answer to a payment leaves it to be told again: it was
 * not reached, was busy, or its node does not see the sale yet. Anything else
 * it says is final.
 */
function untold(error) {
  return ['down', 'unpaid', 'unsold'].includes(error.code) || error.status >= 500 || error.status === 429;
}

/** The sale landed: the server checks its payment, then delivers the token, the name and, for C, the placeholder. */
async function deliver(s, result) {
  const t = s.token;
  t.delivery = { state: 'paying' };
  paintNft(s);
  const body = await keepDelivery(s.hit, { hash: result.hash, salt: result.salt });
  for (let i = 1; ; i++) {
    try {
      const paid = await app.server.paid(body);
      t.dropped = !!body.consent && !paid.consent;
      break;
    } catch (error) {
      const later = untold(error);
      if (!later || i === 6) {
        // Refused: final. Unanswered: the next visit tells the server again.
        if (!later) app.deliveries.delete(s.hit.address).catch(() => {});
        t.delivery = { state: later ? 'later' : 'refused', note: error.code };
        paintNft(s);
        return;
      }
      await sleep(4000 * i);
    }
  }
  for (let i = 0; i < 100; i++) {
    try {
      t.delivery = await app.server.sale(s.hit.address);
    } catch {
      // Asked again.
    }
    paintNft(s);
    if (t.delivery.state === 'done') {
      app.deliveries.delete(s.hit.address).catch(() => {});
      app.tokens.forget();
      if (state.stage === s) paintDeploy(s);
      if (s.hit.kind === 'C') app.escrows.delete(result.hash).catch(() => {});
      return;
    }
    await sleep(3000);
  }
}

/** What the card says of its NFT, line by line: `[text, off, href, onPress]`. */
function tokenLines(s) {
  const t = s.token;
  const c = app.campaign;
  const a = t.answer;
  const d = t.delivery;
  if (d) {
    const unnamed = t.dropped ? 'NO NAME: THE WALLET\'S SIGNATURE WAS NOT VALID' : 'NO NAME';
    if (d.state === 'done') {
      const minted = d.token !== null ? [[`NFT #${d.token} DELIVERED`, false, d.image]] : [[`NO NFT: ${d.note ?? 'NOT DELIVERED'}`.toUpperCase(), true]];
      return [...minted, ...(d.named ? [[`NAMED ${d.name}`, false]] : d.token !== null ? [[unnamed, true]] : [])];
    }
    if (d.state === 'refused') return [[`NFT NOT DELIVERED (${d.note}): WRITE TO ${app.site.seller.email}`, true]];
    if (d.state === 'later') return [['NFT NOT DELIVERED YET: OPEN GAUDY AGAIN IN THIS BROWSER', true]];
    return [[d.tries ? `DELIVERING… THE SERVER TRIES AGAIN (${d.tries})` : 'DELIVERING…', false]];
  }
  if (t.down) return [['THE SERVER DOES NOT ANSWER: NOTHING SELLS NOW', true]];
  if (t.refused === 'over') return [[app.campaign.end.toUpperCase(), true]];
  if (t.refused) return [[`THE SERVER REFUSED (${t.refused}): RELOAD THE PAGE`, true]];
  if (!a) return [...(state.wallet ? [['CHECKING…', false]] : []), ...nameLine(t)];
  const lines = [[`${nf.format(a.left)} OF ${nf.format(c.supply)} LEFT`, false]];
  if (t.noName) lines.push(['NO NAME: NOT SIGNED', true], ['SIGN THE NAME', false, null, () => signAgain(s)]);
  else if (a.named) lines.push([`NAME ${a.name}`, false]);
  else lines.push([`NO NAME: ${a.name} CANNOT BE A NAME`, true]);
  return lines;
}

/** The card's word before the server's claim: what the chain said of it, nothing while it has not. */
function nameLine(t) {
  const { word, name, nameable } = t.claim;
  if (t.taken) return [[`${word} IS TAKEN`, true]];
  if (!nameable) return [[`NO NAME: ${name} CANNOT BE A NAME`, true]];
  if (t.taken === false) return [[`NAME ${name}`, false]];
  return [];
}

/** A member's level and crew. */
const memberName = (kind, { level }) => `${app.campaign.levels[level]} · ${crewOf(kind).name}`;

/**
 * What luck drew, a line each with its odds among the draws of its level and
 * its word's tier, the rarest first. The pieces that take work or a word are
 * lit. Left out: the slots that only show another trait (the back, after the
 * skin), a fur known by its number alone, and those that drew nothing.
 */
function paintTraits(list, drawn) {
  const odds = ([slot]) => drawn.odds[slot] ?? 1;
  list.replaceChildren(...drawn.traits
    .filter(([slot, piece]) => !/^(none|\d+)$/.test(piece) && !drawn.follows.includes(slot))
    .sort((a, b) => odds(b) - odds(a))
    .map((trait) => {
      const [slot, piece] = trait;
      const li = node('li', drawn.rare.includes(slot) ? 'is-rare' : null);
      li.append(node('span', null, slot), ' ', node('b', null, piece.replaceAll('-', ' ')), ' ', node('span', null, odds(trait) > 1 ? `1 in ${odds(trait)}` : 'always'));
      return li;
    }));
}

/** The member's level, crew and traits on the card. */
function paintFacts(kind, claim, drawn) {
  el.nftWhat.textContent = memberName(kind, claim);
  if (drawn) paintTraits(el.nftTraits, drawn);
  else el.nftTraits.replaceChildren();
  el.nftArt.setAttribute('aria-label', `${el.nftWhat.textContent}, its patch reads ${claim.word}`);
}

function paintNft(s) {
  const t = s?.token;
  if (!t || state.stage !== s) return;
  const { delivery } = t;
  el.nftTag.textContent = delivery?.state !== 'done' ? 'NFT INCLUDED' : delivery.token === null ? 'NO NFT' : `NFT #${delivery.token}`;
  paintFacts(s.hit.kind, t.claim, t.drawn);
  if (t.drawn && t.painted !== t.drawn) {
    t.painted = t.drawn;
    paintMember(el.nftArt, s.hit, { claim: t.claim, drawn: t.drawn }).catch(() => {});
  }
  el.nftState.replaceChildren(
    ...tokenLines(s).map(([text, off, href, onPress]) => {
      if (onPress) {
        const b = node('button', 'again', text);
        b.type = 'button';
        b.addEventListener('click', onPress);
        return b;
      }
      if (!href) return node('span', off ? 'is-off' : null, text);
      const a = node('a', null, text);
      a.href = href;
      a.target = '_blank';
      a.rel = 'noopener';
      return a;
    }),
  );
}

// ── yours ──────────────────────────────────────────────────────────────────

function explorer(path) {
  try {
    const base = new URL(app.site.explorer);
    if (base.protocol !== 'https:') return null;
    return `${base.href.replace(/\/$/, '')}/${path}`;
  } catch { return null; }
}

/**
 * Skychart watches the account, its words lit, once the buyer says yes there.
 * Both come after the #: the browser sends neither to a server.
 */
function skychart({ address, words }) {
  const lit = words.map(({ start, len }) => ['word', address.slice(start, start + len)]);
  return `https://skychart.dev/#${new URLSearchParams([['add', address], ...lit])}`;
}

function line(term, value) {
  const d = node('div');
  const dd = node('dd');
  dd.append(node('code', 'v', value));
  d.append(node('dt', null, term), dd);
  const b = node('button', 'btn btn-copy', 'COPY');
  b.type = 'button';
  b.addEventListener('click', () => copyText(value, b));
  d.append(b);
  el.yours.append(d);
}

/** Copies `text`; its button says so for a moment. */
async function copyText(text, button) {
  const label = (button.dataset.label ??= button.textContent);
  try {
    await navigator.clipboard.writeText(text);
    button.textContent = 'COPIED';
  } catch {
    button.textContent = 'NOT COPIED';
  }
  setTimeout(() => { button.textContent = label; }, 1400);
}

/** The commands that put the buyer's code at their contract, once something can. */
function deployCommand({ kind, address, wallet, deployer, salt }, token, delivered) {
  if (kind !== 'C') return null;
  const at = `--network ${app.site.network}`;
  const upload = `stellar contract upload ${at} --source <you> --wasm <your.wasm>`;
  if (token || (delivered && ofCampaign({ address, deployer }))) {
    return [
      upload,
      `stellar contract invoke ${at} --source ${wallet} --sign-with-lab --id ${address} -- upgrade --wasm_hash <hash>`,
    ].join('\n');
  }
  // The CLI deploys from an account; a contract deployer uses its own code.
  if (!salt || ofCampaign({ address, deployer }) || kindOf(deployer ?? '') !== 'G') return null;
  return [upload, `stellar contract deploy ${at} --source ${deployer} --sign-with-lab --salt ${salt} --wasm-hash <hash>`].join('\n');
}

function paintDeploy(s) {
  s.command = s.sale ? deployCommand(s.sale, s.nft, s.token?.delivery?.state === 'done') : null;
  el.deploy.hidden = !s.command;
}

/** What can be done with the address on the card. `sale`: the wallet's own purchase of it; without one, anyone's. */
function paintOwn(s) {
  const { hit, sale } = s;
  const account = hit.kind === 'G';
  el.own.hidden = false;
  el.ownNote.hidden = !s.salted || ofCampaign(sale);
  el.send.hidden = !account || !sale;
  if (sale) el.send.href = `https://stellar-stratum.xyz/?${new URLSearchParams({ address: hit.address, network: app.site.network })}`;
  el.watch.textContent = account ? 'Watch' : 'Explorer';
  el.watch.href = account ? skychart(hit) : explorer(`contract/${hit.address}`);
  el.print.hidden = !sale;
  el.tx.hidden = !sale;
  if (sale) el.tx.href = explorer(`tx/${sale.hash}`);
  paintDeploy(s);
}

/** Its public facts only: the address, and where the chain shows it. */
async function share(button) {
  const { hit } = state.stage;
  const url = explorer(`${hit.kind === 'G' ? 'account' : 'contract'}/${hit.address}`);
  if (!navigator.share) return copyText(`${hit.address}\n${url}`, button);
  // Closing the share sheet rejects too.
  return navigator.share({ title: hit.word ?? 'GAUDY', text: hit.address, url }).catch(() => {});
}

/** The sale landed: the address is yours. */
function win(result) {
  const s = state.stage;
  setPhase('won');
  s.wonAt = performance.now();
  const hit = s.hit;
  slam('YOURS', 'is-yours');
  el.nftFacts.classList.remove('is-line');
  el.deal.hidden = true;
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
  s.salted = !!result.salt;
  paintOwn(s);
  // The campaign deploys its contracts itself: their salt is of no use to the buyer.
  if (result.salt && !ofCampaign(s.sale)) {
    line('SALT', result.salt);
  }
  state.sales.unshift(s.sale);
  app.horizon.forget(result.wallet);
  markSold(hit.address, true);
  el.copy.focus({ preventScroll: true });
}

/** An address already sold on the card: `token`, its NFT, if it has one, and `sale`, if it is the wallet's own. */
function openSold({ token, sale }, from) {
  const { address } = sale ?? token;
  const hit = { kind: address[0], address, word: token?.word ?? wordOf(address), words: [] };
  const span = mainSpan(hit);
  if (span) hit.words = [{ word: hit.word, ...span }];
  openCard(hit, from, 'shown');
  const s = state.stage;
  s.sale = sale;
  s.nft = token;
  showNft(!!token);
  if (token) {
    const draw = drawOf(token);
    el.nftTag.textContent = `NFT #${token.id}`;
    paintFacts(hit.kind, token, draw);
    el.nftState.replaceChildren(...(token.named ? [node('span', null, `NAMED ${token.word.toLowerCase()}`)] : []));
    paintSold(el.nftArt, token, draw);
  }
  if (sale) slam('YOURS', 'is-yours');
  else el.what.textContent = hit.kind === 'G' ? 'Stellar account' : 'Stellar contract';
  paintOwn(s);
  el.copy.focus({ preventScroll: true });
}

/** The campaign's crew for a kind of address. */
const crewOf = (kind) => app.campaign.crews.find((k) => k.kind === kind);

/** The word that prices an address, the hunt's as typed; none if the module finds none. */
function wordOf(address, hunt) {
  try {
    return gaudy.claim(address, hunt).word;
  } catch {
    return null;
  }
}

/** A sold NFT's traits, from the seed the chain keeps, and its picture. */
const drawOf = (token) => gaudy.drawToken(hexBytes(token.seed), token.address[0], token.level, token.tier);

function paintSold(canvas, token, draw = drawOf(token)) {
  const crew = crewOf(token.address[0]);
  return paintToken(canvas, draw, { word: token.word, tier: token.tier, at: crew.patch }).catch(() => {});
}

// ── the views: the feed, the gallery, YOURS ───────────────────────────────

/** The last NFT is out: the splash closes the drop, and only the gallery and YOURS stay. A card already open says so itself. */
function closeDrop() {
  app.over = true;
  app.grinder?.stop();
  el.nav.find((b) => b.dataset.to === 'feed').hidden = true;
  if (splash.up) splash.end({ out: `${nf.format(app.campaign.supply)} OUT.`, left: '0 LEFT.', text: app.campaign.end, ways: [['GALLERY', 'gallery'], ['YOURS', 'yours']] });
  else if (!covered() && state.view === 'feed') openView('gallery');
}

const LOADS = { feed() {}, gallery: openGallery, yours: openYours };

function openView(view) {
  state.view = view;
  for (const b of el.nav) {
    if (b.dataset.to === view) b.setAttribute('aria-current', 'page');
    else b.removeAttribute('aria-current');
  }
  for (const [name, main] of Object.entries(el.views)) main.hidden = name !== view;
  el.body.dataset.view = view;
  scrollTo(0, 0);
  rest();
  guardBack();
  LOADS[view]();
  if (!showRecovered()) reloadIfPending();
}

const TILE_PX = 480;

/** Draws a tile's picture as it comes on screen, and lets it go once it is far off: a thousand canvases are a gigabyte. */
const seen = new IntersectionObserver((entries) => {
  for (const { target, isIntersecting } of entries) {
    if (isIntersecting === !!target.width) continue;
    target.width = target.height = isIntersecting ? TILE_PX : 0;
    if (isIntersecting) paintSold(target, target.token);
  }
}, { rootMargin: '400px' });

/** One tile: its picture, or its kind for an address without an NFT, then its word and a line. */
function tile({ token, kind, word, about, onOpen }) {
  const li = node('li');
  const b = node('button', 'tile');
  b.type = 'button';
  let art;
  if (token) {
    art = node('canvas', 'tile-art');
    art.token = token;
    art.width = art.height = 0;
    art.setAttribute('aria-hidden', 'true');
    seen.observe(art);
  } else art = node('span', 'tile-art tile-kind', kind);
  b.append(art, node('span', 'tile-word', word), about);
  b.addEventListener('click', () => onOpen(b));
  li.append(b);
  return li;
}

/** The tile of an address sold: `token`, its NFT, if it has one, and `sale`, if it is the wallet's own. */
function soldTile({ token, sale }) {
  const { address } = token ?? sale;
  const about = node('span', 'tile-about', token ? `#${token.id} · ${app.campaign.levels[token.level]}` : sale.time.slice(0, 10));
  if (token?.tier === 'legendary') about.append(' · ', node('b', null, 'legendary'));
  if (sale && state.view === 'gallery') about.append(' · ', node('b', 'is-own', 'yours'));
  return tile({ token, kind: address[0], word: token?.word ?? wordOf(address) ?? short(address), about, onOpen: (b) => openSold({ token, sale }, b) });
}

/** What `wallet` bought, newest first, or null without an answer. A sale of this session Horizon does not list yet is on top; the page knows more of its own. */
async function salesOf(wallet) {
  const listed = await purchases({ horizon: app.horizon, payTo: app.site.payTo, wallet }).catch(() => null);
  const own = state.sales.filter((s) => s.wallet === wallet);
  return listed && [...own, ...listed.filter((h) => !own.some((s) => s.hash === h.hash))];
}

function fillTiles(list, tiles) {
  for (const art of list.querySelectorAll('canvas')) seen.unobserve(art);
  list.replaceChildren(...tiles);
}

async function openYours() {
  const { wallet } = state;
  el.yoursConnect.hidden = !!wallet;
  fillTiles(el.yoursList, []);
  if (!wallet) {
    el.yoursMsg.textContent = 'Connect the wallet you paid with.';
    return;
  }
  el.yoursMsg.textContent = 'Reading the chain…';
  const [sales, tokens] = await Promise.all([
    salesOf(wallet),
    app.tokens ? app.tokens.all().catch(() => null) : [],
  ]);
  if (state.view !== 'yours' || state.wallet !== wallet) return;
  if (!sales) {
    el.yoursMsg.textContent = 'The network did not answer. Try again in a minute.';
    return;
  }
  const nfts = new Map((tokens ?? app.tokens.kept()).map((t) => [t.address, t]));
  el.yoursMsg.textContent = !sales.length ? 'Nothing bought with this wallet in the last year.' : tokens ? '' : 'The network did not answer: some pictures are missing.';
  fillTiles(el.yoursList, sales.map((sale) => soldTile({ token: nfts.get(sale.address), sale })));
}

async function openGallery() {
  el.galleryMsg.textContent = 'Reading the chain…';
  const { wallet } = state;
  const [tokens, sales] = await Promise.all([app.tokens.all().catch(() => null), wallet ? salesOf(wallet) : []]);
  if (state.view !== 'gallery' || state.wallet !== wallet) return;
  el.galleryMsg.textContent = !tokens ? 'The network did not answer. Try again in a minute.' : sales ? '' : 'The network did not answer: yours are not marked.';
  if (tokens) paintGallery(tokens, new Map((sales ?? []).map((sale) => [sale.address, sale])));
}

/** What a level's word takes, for the empty tile. */
function needs(level) {
  const { levelsFrom } = app.campaign;
  const [from, next] = levelsFrom.slice(level);
  if (level === 0) return `${next - 1} letters or fewer`;
  return next ? `${from} letters` : `${from} letters or more`;
}

/** `own`: the connected wallet's sales, by address. */
function paintGallery(tokens, own) {
  const { supply, crews, levels } = app.campaign;
  const left = supply - tokens.length;
  const again = () => paintGallery(tokens, own);
  el.galleryCount.replaceChildren(node('span', 'sr', 'Gallery: '), `${nf.format(tokens.length)} OUT.`, node('br'), node('b', null, `${nf.format(left)} LEFT.`));

  const toggle = (cls, on, onPick, ...content) => {
    const b = node('button', cls);
    b.type = 'button';
    b.setAttribute('aria-pressed', String(on));
    b.append(...content);
    b.addEventListener('click', () => {
      const at = [...b.parentNode.children].indexOf(b);
      const group = b.parentNode;
      onPick();
      again();
      group.children[at].focus({ preventScroll: true });
    });
    return b;
  };
  el.galleryCrews.replaceChildren(...crews.map((crew) => {
    const n = tokens.filter((t) => t.address[0] === crew.kind).length;
    const what = crew.kind === 'G' ? 'account' : 'contract';
    const on = state.crew === crew.kind;
    const img = node('img');
    Object.assign(img, { src: `./campaign/splash/${crew.id}-${levels.length - 1}.webp`, alt: '' });
    return toggle('crew', on, () => { state.crew = on ? null : crew.kind; }, img,
      node('span', 'crew-name', crew.name), node('span', 'crew-lore', crew.lore), node('span', 'crew-n', `${nf.format(n)} ${crew.kind} ${what}${n === 1 ? '' : 's'}`));
  }));
  const inCrew = tokens.filter((t) => !state.crew || t.address[0] === state.crew);
  el.galleryLevels.replaceChildren(...[null, ...levels.keys()].map((level) => {
    const n = level === null ? inCrew.length : inCrew.filter((t) => t.level === level).length;
    return toggle('level', state.level === level, () => { state.level = level; }, level === null ? 'ALL' : levels[level].toUpperCase(), node('small', null, nf.format(n)));
  }));

  const shown = inCrew.filter((t) => state.level === null || t.level === state.level).reverse();
  const tiles = shown.map((token) => soldTile({ token, sale: own.get(token.address) }));
  if (left > 0) {
    const need = state.level === null ? `${nf.format(supply)} ever, one per word` : needs(state.level);
    const next = tile({ kind: `#${tokens.length}`, word: 'HUNT A WORD', about: node('span', 'tile-about', need), onOpen: goHunt });
    next.firstChild.classList.add('is-next');
    tiles.unshift(next);
  }
  fillTiles(el.galleryList, tiles);
}

const TIER_NAMES = Object.keys(TIERS);
/** The level a member of the lore is drawn at where its piece asks for no more: Dripping. */
const LORE_LEVEL = 2;

/** A draw of `kind` from fresh luck, with `piece` in `slot` if they are given. */
function drawWith(kind, level, tier, slot, piece) {
  for (let i = 0; i < 20_000; i++) {
    const drawn = gaudy.drawToken(crypto.getRandomValues(new Uint8Array(32)), kind, level, tier);
    if (!piece || drawn.traits.some(([s, p]) => s === slot && p === piece)) return drawn;
  }
  throw new Error(`no ${piece} in ${slot}`);
}

/** A member of the lore in a frame: drawn once on screen, and another one at each press. */
function loreMember(stop, label) {
  const frame = node('button', 'lore-member');
  const canvas = node('canvas');
  canvas.width = canvas.height = 600;
  frame.type = 'button';
  frame.setAttribute('aria-label', `${label}: another one`);
  frame.append(canvas);
  frame.stop = stop;
  frame.paint = () => {
    const { kind, slot, piece } = stop;
    const tier = TIER_NAMES[stop.tier];
    const drawn = drawWith(kind, stop.level, tier, slot, piece);
    paintToken(canvas, drawn, { word: 'GAUDY', tier, at: crewOf(kind).patch }).catch(() => {});
    return drawn;
  };
  frame.addEventListener('click', frame.paint);
  return frame;
}

const metres = (at) => `${at > 0 ? '+' : at < 0 ? '−' : ''}${nf.format(Math.abs(at))} m`;

/** One stop on the way down: a piece worn by a member, or a crew's own member. */
function loreStop(stop) {
  const li = node('li', 'stop');
  li.dataset.at = stop.at;
  const text = node('div', 'stop-text');
  text.append(node('p', 'stop-at', metres(stop.at)), node('h2', null, stop.name));
  if (stop.piece) {
    const member = loreMember({ ...stop, level: Math.max(stop.level, LORE_LEVEL) }, stop.name);
    const takes = [stop.tier === TIERS.legendary && 'a legendary word', stop.level > 0 && `${app.campaign.levelsFrom[stop.level]} letters or more`].filter(Boolean);
    const odds = node('p', 'stop-odds');
    member.onSeen = () => {
      odds.textContent = [...takes, `1 in ${member.paint().odds[stop.slot]}`].join(', ');
      odds.classList.toggle('is-rare', takes.length > 0);
    };
    li.append(member, text);
    text.append(odds);
  } else {
    const img = Object.assign(node('img', 'stop-crew'), { src: `./campaign/splash/${crewOf(stop.kind).id}-0.webp`, alt: '', loading: 'lazy' });
    li.append(img, text);
  }
  text.append(node('p', null, stop.text));
  return li;
}

/** Sea level: the painter, and one member of each crew at the level the reader picks. */
function loreMelt(story) {
  const { levels, levelsFrom, crews } = app.campaign;
  const li = node('li', 'stop is-melt');
  li.dataset.at = 0;
  const pair = crews.map(({ kind, name }) => loreMember({ kind, level: 0, tier: 0 }, name));
  const members = node('div', 'melt-pair');
  members.append(...pair);
  const row = node('div', 'levels');
  const pick = (level) => {
    for (const [i, b] of [...row.children].entries()) b.setAttribute('aria-pressed', String(i === level));
    for (const member of pair) {
      member.stop.level = level;
      member.paint();
    }
  };
  row.append(...levels.map((name, level) => {
    const b = node('button', 'level', name.toUpperCase());
    b.type = 'button';
    b.append(node('small', null, level ? `${levelsFrom[level]}${level === levels.length - 1 ? '+' : ''}` : `<${levelsFrom[1]}`));
    b.addEventListener('click', () => pick(level));
    return b;
  }));
  pair[0].onSeen = () => pick(0);
  const text = node('div', 'stop-text');
  text.append(node('p', 'stop-at', metres(0)), node('h2', null, 'GAUDY'), node('p', null, story));
  li.append(text, row, members);
  return li;
}

/** Draws each member of the lore as it comes on screen. */
const loreSeen = new IntersectionObserver((entries) => {
  for (const { isIntersecting, target } of entries) {
    if (!isIntersecting) continue;
    loreSeen.unobserve(target);
    target.onSeen();
  }
}, { rootMargin: '400px' });

/** The altimeter: between two stops, as far as the screen's middle is between them. */
function paintAltitude() {
  const middle = innerHeight / 2;
  const at = [...el.descent.children].map((li) => {
    const { top, height } = li.getBoundingClientRect();
    return [top + height / 2, Number(li.dataset.at)];
  });
  const i = at.findIndex(([y]) => y > middle);
  const [[y0, a0], [y1, a1]] = i < 0 ? [at.at(-1), at.at(-1)] : [at[Math.max(0, i - 1)], at[i]];
  el.loreAt.textContent = metres(Math.round(y1 === y0 ? a0 : a0 + ((a1 - a0) * (middle - y0)) / (y1 - y0)));
}

function openLore() {
  if (!el.loreArt.firstChild) {
    const { story, crews, levels, descent } = app.campaign;
    const picture = (cls, src) => Object.assign(node('img', cls), { src, alt: '' });
    el.loreArt.append(node('div'));
    el.loreArt.firstChild.append(picture('lore-painter', './assets/painter.webp'),
      ...crews.map((crew) => picture(`is-${crew.id}`, `./campaign/splash/${crew.id}-${levels.length - 1}.webp`)));
    const [opening, ...poured] = story.split('\n\n');
    el.loreTitle.after(node('p', null, opening));
    el.descent.append(
      ...descent.filter((s) => s.at > 0).map(loreStop),
      loreMelt(poured.join(' ')),
      ...descent.filter((s) => s.at < 0).map(loreStop),
    );
  }
  el.lore.hidden = false;
  cover();
  el.lore.scrollTop = 0;
  for (const member of el.descent.querySelectorAll('.lore-member')) if (member.onSeen) loreSeen.observe(member);
  paintAltitude();
  el.loreBack.focus({ preventScroll: true });
}

function closeLore() {
  el.lore.hidden = true;
  cover();
  el.galleryLore.focus({ preventScroll: true });
}

function goHunt() {
  const mode = state.crew;
  openView('feed');
  if (mode) setMode(mode);
  el.word.focus();
}

// ── help ──────────────────────────────────────────────────────────────────

/** Help over the page, on the part for `kind`; closing it leaves everything under it as it was. */
function openHelp(from, kind) {
  // A contract sold outside the campaign has a salt, whatever runs now.
  const sale = kind === 'C' ? state.stage?.sale : null;
  const placed = sale ? !!state.stage.nft || ofCampaign(sale) : !!app.campaign;
  el.helpPlaced.hidden = !placed;
  el.helpPlain.hidden = placed;
  el.helpCampaign.hidden = !app.campaign;
  state.helpFrom = from;
  el.help.hidden = false;
  cover();
  el.help.scrollTop = 0;
  if (kind) $(`help-${kind.toLowerCase()}`).scrollIntoView();
  el.helpBack.focus({ preventScroll: true });
}

function closeHelp() {
  el.help.hidden = true;
  cover();
  state.helpFrom?.focus({ preventScroll: true });
  if (!showRecovered()) reloadIfPending();
}

// ── the receipt: printed, shown first on a phone ──────────────────────────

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

/** A receipt (`receiptFor`) as lines, with what the campaign's server delivered; what it lacks is left out. */
function fillReceipt(r, sale, token) {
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
  receiptLine('Item', contract ? `Vanity Stellar contract address${ofCampaign(sale) ? '' : ' (salt)'}` : 'Vanity Stellar account');
  receiptLine(contract ? 'Contract address' : 'Account', mono(sale.address));
  if (contract) {
    receiptLine('Salt', mono(sale.salt));
    receiptLine('Deployer', mono(sale.deployer));
  }
  if (token) receiptLine('NFT', `${app.campaign.name} #${token.id}, ${token.word}`);
  if (token?.named) receiptLine('Name', `${token.word.toLowerCase()}, in the Stellar Registry`);
  receiptLine('Buyer wallet', mono(sale.wallet));
  receiptLine('Price', `${xlm(r.price)} XLM`, r.eur ? euros(r.eur.price) : null);
  receiptLine('VAT rate', `${r.vatRate}%`);
  receiptLine('VAT included', `${xlm(r.vat)} XLM`, r.eur ? euros(r.eur.vat) : null);
  if (r.eur) {
    receiptLine('Exchange rate', `${r.eur.rate} EUR per XLM`);
    receiptLine('Rate source', `${r.eur.source}, ${utc(new Date(r.eur.timestamp * 1000))}`);
  }
  if (sale.funding) receiptLine('Starting balance', `${xlm(sale.funding)} XLM`);
  receiptLine('Paid to', mono(app.site.payTo));
  receiptLine('Network', `Stellar ${app.site.network}`);
  if (app.site.network !== 'mainnet') receiptLine('Testnet', 'Play money: nothing of value was sold, and the address does not exist on mainnet.');
  receiptLine('Transaction', mono(sale.hash), mono(explorer(`tx/${sale.hash}`)));
  receiptLine('Consent', 'Before buying, you agreed to immediate delivery and acknowledged that you lose your right of withdrawal once the transaction confirms.');
}

/**
 * RECEIPT: priced on click (Reflector, or Kraken for an old sale), filled and
 * printed. A phone may ignore a print that waited for the rate, and an
 * installed app any print, so a phone shows the receipt instead.
 */
async function openReceipt(sale, button) {
  const asked = { button };
  state.receipt = asked;
  // A campaign's NFT and name, as the chain has them; a sale without has none.
  const asks = app.tokens?.all().catch(() => app.tokens.kept());
  let r;
  let token;
  button.disabled = true;
  button.textContent = 'Loading…';
  try {
    r = await receiptFor({ gaudy, rpc: app.rpc, sale });
  } catch {
    r = gaudy.receipt(sale.price);
  } finally {
    token = (await asks)?.find((t) => t.address === sale.address);
    button.disabled = false;
    button.textContent = 'Receipt';
  }
  // Its card has closed, or another receipt was asked for.
  if (state.receipt !== asked) return;
  fillReceipt(r, sale, token);
  el.body.classList.add('has-receipt');
  if (!handheld()) return window.print();
  el.stage.inert = true;
  el.receipt.hidden = false;
  el.receipt.scrollTop = 0;
  el.receiptBack.focus({ preventScroll: true });
}

/** A phone's receipt goes out on a tap of its own: shared, or printed by a browser that cannot share. */
function sendReceipt() {
  if (!navigator.share) return window.print();
  // Closing the share sheet rejects too.
  navigator.share({ title: 'GAUDY receipt', text: el.paper.innerText }).catch(() => {});
}

function closeReceipt() {
  const { button } = state.receipt;
  dropReceipt();
  // The card is up again only now: a second tap on BACK lands on its FEED, and must not delete a salt.
  if (state.stage) state.stage.wonAt = performance.now();
  button.focus({ preventScroll: true });
}

/** With its card, not once printed: a phone may say so before it lays out the page. */
function dropReceipt() {
  state.receipt = null;
  el.receipt.hidden = true;
  el.stage.inert = false;
  el.body.classList.remove('has-receipt');
}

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
    if (hit?.sold) openView('yours');
    else if (hit) openStage(hit, el.foundGrab);
  });
  el.foundPrev.addEventListener('click', () => showFind(state.shown - 1));
  el.foundNext.addEventListener('click', () => showFind(state.shown + 1));
  el.foundNewest.addEventListener('click', () => showFind(state.finds.length - 1));
  el.foundX.addEventListener('click', dismissFound);
  el.deployerInput.addEventListener('input', onDeployer);
  el.useWallet.addEventListener('click', () => { el.deployerInput.value = state.wallet ?? ''; onDeployer(); });
  el.connect.addEventListener('click', (e) => {
    if (state.wallet) return;
    // A wallet that answers at once would have this same press open DISCONNECT.
    e.preventDefault();
    connectWallet();
  });
  el.disconnect.addEventListener('beforetoggle', placeDisconnect);
  for (const b of el.nav) b.addEventListener('click', () => openView(b.dataset.to));
  el.navHelp.addEventListener('click', () => openHelp(el.navHelp));
  for (const b of [el.stageHelp, el.how]) b.addEventListener('click', () => openHelp(b, state.stage?.hit.kind));
  el.helpBack.addEventListener('click', closeHelp);
  el.galleryLore.addEventListener('click', openLore);
  el.loreBack.addEventListener('click', closeLore);
  el.lore.addEventListener('scroll', paintAltitude, { passive: true });
  el.loreHunt.addEventListener('click', () => {
    closeLore();
    goHunt();
  });
  el.yoursConnect.addEventListener('click', connectWallet);
  // Not on the second press of a double-click, whose first one put it there.
  el.disconnect.addEventListener('click', (e) => { if (e.detail < 2) disconnectWallet(); });
  el.copy.addEventListener('click', () => state.stage && copyText(state.stage.hit.address, el.copy));
  el.deploy.addEventListener('click', () => state.stage?.command && copyText(state.stage.command, el.deploy));
  el.share.addEventListener('click', () => state.stage && share(el.share));
  el.consentBox.addEventListener('change', onConsent);
  el.act.addEventListener('click', onAct);
  // A double click's second click may land on the next salt's card.
  el.back.addEventListener('click', (e) => { if (e.detail < 2) closeStage(); });
  el.lostBack.addEventListener('click', closeStage);
  el.print.addEventListener('click', () => state.stage?.sale && openReceipt(state.stage.sale, el.print));
  el.receiptOut.textContent = navigator.share ? 'SHARE' : 'PRINT';
  el.receiptOut.addEventListener('click', sendReceipt);
  el.receiptBack.addEventListener('click', closeReceipt);
  el.lostRetry.addEventListener('click', () => {
    const s = state.stage;
    if (!s) return;
    el.stamp.hidden = true;
    el.hero.classList.remove('is-lost');
    el.lost.hidden = true;
    el.deal.hidden = false;
    s.phase = 'ready';
    // The buyer asks again: a read that failed a moment ago is not held against them.
    app.chain.retry();
    onConsent();
  });
}

/** C sales closed tabs left: each salt that is ready shows, one card after another. */
async function recover() {
  state.recovered = await settlePending({ gaudy, chain: app.chain, escrows: app.escrows });
  if (app.campaign) await redeliver(state.recovered).catch(() => {});
  showRecovered();
}

/** A pending delivery is dropped when its sale has not landed after this long. */
const NEVER_LANDED_MS = 24 * 3600 * 1000;

/**
 * Campaign sales a closed tab left before the server delivered them: each
 * is told to the server again, with its session's nonce, and its record goes
 * once delivered. A sale whose hash the tab never learnt is found on chain:
 * a C sale's in its escrow, a G sale's as the transaction that created the
 * account. One that never landed goes after a day; a read that failed says
 * nothing, and leaves it to a later visit.
 */
async function redeliver(recovered) {
  const escrows = await app.escrows.all();
  for (const d of await app.deliveries.all()) {
    let { hash, salt } = d;
    const kind = kindOf(d.address);
    if (kind === 'C') {
      const escrow = recovered.find((r) => r.address === d.address);
      hash ??= escrow?.hash;
      salt ??= escrow?.salt;
      // Its salt opens only once its payment landed. Until then its escrow stays, and so does this record.
      if (!salt) {
        if (!escrows.some((r) => r.address === d.address) && Date.now() - d.at > NEVER_LANDED_MS) await app.deliveries.delete(d.address);
        continue;
      }
    } else if (!hash) {
      try {
        hash = await app.horizon.created(d.address);
      } catch {
        continue;
      }
    }
    if (!hash) {
      if (Date.now() - d.at > NEVER_LANDED_MS) await app.deliveries.delete(d.address);
      continue;
    }
    try {
      await app.server.paid({ nonce: d.nonce, address: d.address, hash, salt, hunt: d.hunt, consent: d.consent });
    } catch (error) {
      // Refused for good (not its claim, not paid): nothing more to tell.
      if (!untold(error)) await app.deliveries.delete(d.address);
      continue;
    }
    const sale = await app.server.sale(d.address).catch(() => null);
    if (sale?.state === 'done') {
      await app.deliveries.delete(d.address);
      if (kind === 'C') await app.escrows.delete(hash).catch(() => {});
    }
  }
}

/** Whether `sale` is a C sale deployed by the running campaign's contract. */
function ofCampaign(sale) {
  return !!app.campaign && kindOf(sale.address) === 'C' && sale.deployer === app.campaign.nft;
}

/** A read salt's escrow goes; a campaign's stays while its delivery is pending, since the server deploys with it. */
async function forgetSalt(sale) {
  if (ofCampaign(sale) && (await app.deliveries.all()).some((d) => d.address === sale.address)) return;
  await app.escrows.delete(sale.hash);
}

/** Opens the next recovered salt, if any, once nothing covers its card: closing it deletes its record. */
function showRecovered() {
  if (splash.up || covered() || !state.recovered.length) return false;
  const sale = state.recovered.shift();
  const word = wordOf(sale.address);
  openCard({ kind: 'C', address: sale.address, words: [], word }, null, 'ready');
  showNft(false);
  win(sale);
  return true;
}

/** Whether a reload now would lose something. */
function busy() {
  return !!state.stage || !!state.hunt || !!state.finds.length || state.paused || (state.view !== 'feed' && !app.over) || !el.help.hidden || el.connect.disabled;
}

async function boot() {
  wire();
  try {
    await init({ module_or_path: wasmUrl });
    app.site = gaudy.site();
    // Never one network's sales under the other's marker.
    if (app.site.network !== network) throw new Error(`the ${network} page loaded ${app.site.network}'s module`);
    app.rpc = createRpc(app.site.rpc);
    const cache = createCache();
    app.horizon = createHorizon(app.site.horizon, cache);
    app.chain = createStellar({ gaudy, rpc: app.rpc, horizon: app.horizon, cache });
    app.rate = createLiveRate({ gaudy, rpc: app.rpc, cache });
    app.escrows = createEscrows(app.site.network);
    app.deliveries = createDeliveries(app.site.network);
    app.campaign = gaudy.campaign();
    loaded({ campaign: gaudy.landing() });
    if (app.campaign) {
      app.server = createCampaign({ gaudy, server: app.campaign.server });
      app.taken = createTaken({ gaudy, rpc: app.rpc, cache });
      app.tokens = createTokens({ gaudy, rpc: app.rpc, cache });
      state.deployer = app.campaign.nft;
      el.nav.find((b) => b.dataset.to === 'gallery').hidden = false;
    }
    // Before the grinders: a browser that cannot grind still gives its salts back.
    recover().catch(() => {});
    // One small read; without an answer the drop is as open as it was.
    app.tokens?.over().then((over) => over && closeDrop()).catch(() => {});
    app.grinder = await createGrinder({
      wasmUrl,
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
    setEmpty('GAUDY DID NOT START. RELOAD THE PAGE.');
    return;
  }
  startReload({ busy });
  setInterval(closeWindow, app.site.feed.windowMs);
  setInterval(tickRate, 1000);
  openFeed();
  // A page opened in a background tab waits for its first look.
  rest();
  onWord();
}

/** The module, loaded: the campaign's splash waits on it for its words. */
let loaded;
const ready = new Promise((resolve) => { loaded = resolve; });

// Every load opens on GAUDY in front of the drop, which boots underneath;
// ?card renders the social card alone. The campaign's landing (dev.ts and
// build.ts mark the page with it) is the same on both networks.
const splash = createSplash({
  art: document.documentElement.dataset.campaign
    ? ibexArt({ painter: painterArt({ src: './assets/painter.webp' }), ready })
    : painterArt({ src: './assets/painter.webp' }),
  onEnter(hit, grabbed, to) {
    state.resting = false;
    rest();
    if (to) {
      drop(hit);
      return openView(to);
    }
    if (grabbed) return openStage(hit, null);
    drop(hit);
    if (!showRecovered()) el.views.feed.focus({ preventScroll: true });
  },
});
if (!splash.card) boot();
// The card draws from the campaign's texts alone: no network, no grinder.
else init({ module_or_path: wasmUrl }).then(() => loaded({ campaign: gaudy.landing() }));

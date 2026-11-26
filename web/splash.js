/**
 * The splash in front of the drop.
 *
 * A stranger sees it once. The drop boots and streams underneath from the
 * first paint; the splash lifts like a curtain onto it. A returning buyer never
 * sees it, `?splash` forces it, `?card` renders the 1200×630 social card.
 *
 * The flow lives here; the picture is an `art` object, any of whose methods
 * may be left out:
 *   mount(root, ctx)  draw into root; ctx = { card, reduced, grab(hit), enter() }
 *   offer(hit)        every live hit, for art that streams them
 *   show(hit | null)  the hit the splash presents, or none yet
 *   sold(hit)         the presented hit was sold or dumped
 *   rate(kps)         keys per second
 *   down()            /config failed: stop moving
 *   stop()            the splash is gone: clear timers
 *
 * app.js feeds it from its own handlers: offer, rate, gone, down. Nothing
 * here waits on the network. Styles are in theme.css, under "the splash".
 */

export const KEY = 'gaudy.entered';

// the page's own legal line: the Impressum has to be reachable from every page a visitor lands on
const LEGAL = [
  ['Impressum', './legal/impressum.html'],
  ['Privacy', './legal/privacy.html'],
  ['Terms', './legal/terms.html'],
];

const NOOP = { up: false, card: false, offer() {}, rate() {}, gone() {}, down() {}, enter() {} };

/** The priciest hit of a burst: the replay sends the shop's best first. */
const byPrice = (pool) => pool.reduce((a, h) => (!a || Number(h.price) > Number(a.price) ? h : a), null);

export function createSplash({ art = {}, markSrc = './assets/gaudy.svg', pick = byPrice, onEnter, onGrab } = {}) {
  const root = document.documentElement;
  const mode = root.dataset.splash;
  if (mode !== 'on' && mode !== 'card') return NOOP;
  const card = mode === 'card';
  const reduced = matchMedia('(prefers-reduced-motion: reduce)').matches;

  // ── the page ────────────────────────────────────────────────────────────
  const el = document.createElement('section');
  el.className = 'splash';
  el.setAttribute('role', 'dialog');
  el.setAttribute('aria-modal', 'true');
  el.setAttribute('aria-label', 'GAUDY');

  const head = document.createElement('h1');
  head.className = 'splash-mark';
  const mark = document.createElement('img');
  mark.src = markSrc;
  mark.alt = 'GAUDY';
  mark.width = 996;
  mark.height = 345;
  head.append(mark);

  const stage = document.createElement('div');
  stage.className = 'splash-art';

  const go = document.createElement('button');
  go.type = 'button';
  go.className = 'btn btn-acid btn-big splash-go';
  go.textContent = 'ENTER THE DROP';

  const legal = document.createElement('p');
  legal.className = 'legal splash-legal';
  LEGAL.forEach(([text, href], i) => {
    if (i) {
      const dot = document.createElement('span');
      dot.setAttribute('aria-hidden', 'true');
      dot.textContent = '·';
      legal.append(dot);
    }
    const a = document.createElement('a');
    a.href = href;
    a.textContent = text;
    legal.append(a);
  });

  el.append(head, stage);
  if (!card) el.append(go, legal);
  document.body.append(el);

  // ── state ───────────────────────────────────────────────────────────────
  const api = { up: true, card };
  let hit = null;
  let pool = [];
  let picking = false;
  let isDown = false;
  const timers = new Set();
  const later = (fn, ms) => {
    const t = setTimeout(() => { timers.delete(t); fn(); }, ms);
    timers.add(t);
  };
  const shown = () => el.classList.add('is-shown');

  const present = (h) => {
    if (isDown) return;
    hit = h ?? null;
    art.show?.(hit);
    shown();
  };

  // ── what the page feeds in ──────────────────────────────────────────────
  api.offer = (h) => {
    if (!api.up || isDown || card) return;
    art.offer?.(h);
    pool.push(h);
    if (pool.length > 24) pool.shift();
    if (!hit && !picking) {
      picking = true;
      // the stream's replay comes as one burst: wait a beat and take the best of it
      later(() => { picking = false; present(pick(pool)); }, 250);
    }
  };

  api.rate = (kps) => {
    if (api.up && !isDown && !card && Number.isFinite(kps)) art.rate?.(kps);
  };

  /** Sold or dumped, for everyone: the art marks it, then the next one goes up. */
  api.gone = (address) => {
    pool = pool.filter((h) => h.address !== address);
    if (!api.up || hit?.address !== address) return;
    const sold = hit;
    art.sold?.(sold);
    later(() => { if (hit === sold) present(pick(pool)); }, 2200);
  };

  /** /config failed: no pretty screen in front of a dead shop. */
  api.down = () => {
    if (!api.up) return;
    isDown = true;
    for (const t of timers) clearTimeout(t);
    timers.clear();
    art.down?.();
    go.textContent = 'RELOAD';
    shown();
  };

  // ── the one way out ─────────────────────────────────────────────────────
  const others = [...document.body.children].filter((n) => n !== el);
  let grabbing = null;

  api.enter = () => {
    if (!api.up || card) return;
    if (isDown) { location.reload(); return; }
    api.up = false;
    try { localStorage.setItem(KEY, String(Date.now())); } catch {}
    for (const t of timers) clearTimeout(t);
    timers.clear();
    art.stop?.();
    removeEventListener('keydown', onKey, true);
    removeEventListener('keyup', onKey, true);
    for (const n of others) n.inert = false;
    root.dataset.splash = 'leaving';
    let finished = false;
    const done = () => {
      if (finished) return;
      finished = true;
      el.remove();
      delete root.dataset.splash;
      onEnter?.(hit);
      if (grabbing) onGrab?.(grabbing);
    };
    if (reduced) { done(); return; }
    // only the curtain's own transition, not a child's fade bubbling up
    const onEnd = (e) => { if (e.target === el) { el.removeEventListener('transitionend', onEnd); done(); } };
    el.addEventListener('transitionend', onEnd);
    requestAnimationFrame(() => el.classList.add('is-leaving'));
    // a hidden tab gets no frames and runs no transitions: never leave the curtain half up
    setTimeout(done, 1000);
  };

  const ctx = {
    card,
    reduced,
    enter: api.enter,
    /** The art's hit was clicked: lift the curtain and open the grab for it. */
    grab(h) {
      if (!h || isDown) return;
      grabbing = h;
      api.enter();
    },
  };

  // ── input: nothing reaches the drop until the curtain is up ─────────────
  // Capture on window runs before the page's own document listeners (Space
  // pauses the feed there), and stopPropagation keeps them from ever firing.
  // Default actions still happen, so Space and Enter still press a focused button.
  function onKey(e) {
    if (!api.up) return;
    e.stopPropagation();
    if (e.type !== 'keydown') return;
    const onControl = e.target.closest?.('button, a');
    if (e.key === 'Escape' || (e.key === 'Enter' && !onControl)) {
      e.preventDefault();
      api.enter();
    }
  }

  if (!card) {
    for (const n of others) n.inert = true;
    addEventListener('keydown', onKey, true);
    addEventListener('keyup', onKey, true);
    go.addEventListener('click', () => api.enter());
    // a scroll down or a swipe up lifts the curtain
    let pull = 0;
    el.addEventListener('wheel', (e) => {
      pull = Math.max(0, pull + e.deltaY);
      if (pull > 90) api.enter();
    }, { passive: true });
    let y0 = null;
    el.addEventListener('touchstart', (e) => { y0 = e.touches[0].clientY; }, { passive: true });
    el.addEventListener('touchmove', (e) => {
      if (y0 != null && y0 - e.touches[0].clientY > 64) { y0 = null; api.enter(); }
    }, { passive: true });
    go.focus({ preventScroll: true });
    // nothing within 2.5 s: show what there is, still grinding
    later(() => { if (!hit) present(null); }, 2500);
  }

  art.mount?.(stage, ctx);
  if (card) present(null);
  return api;
}

/**
 * The splash in front of the drop.
 *
 * Every load opens on it, a reload too. The drop boots and streams underneath
 * from the first paint; the splash lifts like a curtain onto it. `?card`
 * renders the 1200×630 social card.
 *
 * The picture is an `art` object:
 *   mount(root, ctx)  draws into root; ctx = { card, reduced, grab(), line },
 *                     line the splash's one line, which an art may reword
 *   show(hit)         presents the hit, the first one offered
 *   stop()            the splash leaves: clear timers
 *
 * Nothing here waits on the network. Styles are in theme.css, under "the splash".
 */

// the page's own legal line: the Impressum has to be reachable from every page a visitor lands on
const LEGAL = [
  ['Impressum', './legal/impressum.html'],
  ['Privacy', './legal/privacy.html'],
  ['Terms', './legal/terms.html'],
];

/**
 * `up` until the curtain is gone; `hit` is the one it presents, which the
 * page keeps for it. `onEnter(hit, grabbed)` runs once the curtain is gone.
 */
export function createSplash({ art, onEnter }) {
  const root = document.documentElement;
  const mode = root.dataset.splash;
  // The gate did not run: the drop, without a splash.
  if (mode !== 'on' && mode !== 'card') return { up: false, card: false, hit: null, offer() {} };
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
  mark.src = './assets/gaudy.svg';
  mark.alt = 'GAUDY';
  mark.width = 996;
  mark.height = 345;
  head.append(mark);

  const stage = document.createElement('div');
  stage.className = 'splash-art';

  const go = document.createElement('button');
  go.type = 'button';
  go.className = 'btn btn-acid btn-big splash-go';
  go.textContent = 'ENTER';

  // the one line on the splash, the same as the link preview's
  const line = document.createElement('p');
  line.className = 'splash-line';
  line.textContent = 'Dripping acid on chain';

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
    a.target = '_blank';
    a.rel = 'noopener';
    a.textContent = text;
    legal.append(a);
  });

  el.append(head, stage);
  if (!card) el.append(line, go, legal);
  document.body.append(el);

  // ── the one way out ─────────────────────────────────────────────────────
  let leaving = false;

  function enter(grabbed = false) {
    if (leaving) return;
    leaving = true;
    art.stop();
    removeEventListener('keydown', onKey, true);
    removeEventListener('keyup', onKey, true);
    root.dataset.splash = 'leaving';
    const done = () => {
      if (!api.up) return;
      api.up = false;
      el.remove();
      delete root.dataset.splash;
      const { hit } = api;
      api.hit = null;
      onEnter(hit, grabbed);
    };
    if (reduced) return done();
    // only the curtain's own transition, not a child's fade bubbling up
    el.addEventListener('transitionend', (e) => { if (e.target === el) done(); });
    requestAnimationFrame(() => el.classList.add('is-leaving'));
    // a hidden tab gets no frames and runs no transitions: never leave the curtain half up
    setTimeout(done, 1000);
  }

  // ── input: nothing reaches the drop until the curtain is up ─────────────
  // Capture on window runs before the page's own document listeners (Space
  // pauses the feed there), and stopPropagation keeps them from ever firing.
  // Default actions still happen, so Space and Enter still press a focused button.
  function onKey(e) {
    e.stopPropagation();
    if (e.type !== 'keydown') return;
    const onControl = e.target.closest?.('button, a');
    if (e.key === 'Escape' || (e.key === 'Enter' && !onControl)) {
      e.preventDefault();
      enter();
    }
  }

  if (!card) {
    addEventListener('keydown', onKey, true);
    addEventListener('keyup', onKey, true);
    go.addEventListener('click', () => enter());
    // a scroll down or a swipe up lifts the curtain
    let pull = 0;
    el.addEventListener('wheel', (e) => {
      pull = Math.max(0, pull + e.deltaY);
      if (pull > 90) enter();
    }, { passive: true });
    let y0 = null;
    el.addEventListener('touchstart', (e) => { y0 = e.touches[0].clientY; }, { passive: true });
    el.addEventListener('touchmove', (e) => {
      if (y0 != null && y0 - e.touches[0].clientY > 64) { y0 = null; enter(); }
    }, { passive: true });
    go.focus({ preventScroll: true });
  }
  art.mount(stage, { card, reduced, grab: () => enter(true), line });

  const api = {
    up: true,
    card,
    hit: null,
    /** A live hit: the first one goes up. */
    offer(hit) {
      if (leaving || api.hit) return;
      api.hit = hit;
      art.show(hit);
    },
  };
  return api;
}

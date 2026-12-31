/**
 * The goo: the lit word melts when an address goes huge.
 *
 * The lit letters are redrawn in an SVG layer under the address with two or
 * three drips, and one filter (blur, then a hard alpha threshold) melts the
 * letters' feet and the drips into one outline: each drip leaves its letter
 * with a wide shoulder, thins, and ends in a drop barely wider than the
 * stream. The goo runs behind the bone letters below. Drips hang only from a
 * letter's feet, found by rasterising the glyph once.
 */
const NS = 'http://www.w3.org/2000/svg';
const reduced = matchMedia('(prefers-reduced-motion: reduce)');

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

/**
 * Draws the goo of the address in `hero` into `svg`, again each time the
 * address settles at another size, as with the window or the deal under it.
 */
export function createDrips(hero, svg) {
  let shown = null;
  /** The size it was last drawn for. */
  let drawn = '';
  const size = () => {
    const r = hero.getBoundingClientRect();
    return `${r.width}x${r.height}`;
  };

  function clear() {
    shown = null;
    svg.replaceChildren();
    hero.classList.remove('is-goo');
  }

  async function paint(animate) {
    const address = shown;
    clear();
    shown = address;
    drawn = size();
    await document.fonts.ready;
    if (shown !== address) return;
    const wrap = svg.parentElement.getBoundingClientRect();
    const lit = [...hero.querySelectorAll('.w')];
    if (!wrap.width || !lit.length) return;
    svg.setAttribute('viewBox', `0 0 ${wrap.width} ${wrap.height}`);
    svg.setAttribute('width', wrap.width);
    svg.setAttribute('height', wrap.height);
    const em = parseFloat(getComputedStyle(hero).fontSize);
    // The baseline, from a zero-height box sitting on it.
    const probe = Object.assign(document.createElement('span'), { className: 'probe' });
    lit[0].before(probe);
    const baseline = probe.getBoundingClientRect().top - lit[0].getBoundingClientRect().top;
    probe.remove();

    const blur = Math.max(1.5, em * 0.03);
    const m = em * 2;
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

    const seed = [...address].reduce((a, c) => (a * 31 + c.charCodeAt(0)) >>> 0, 7);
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
      t.setAttribute('font-size', em);
      t.textContent = ch.textContent;
      feet.append(t.cloneNode(true));
      crisp.append(t);
      if (!rows.has(y)) {
        rows.add(y);
        const cut = document.createElementNS(NS, 'rect');
        cut.setAttribute('x', -m);
        cut.setAttribute('y', y - em * 0.24);
        cut.setAttribute('width', wrap.width + 2 * m);
        cut.setAttribute('height', em * 0.24 + 1);
        band.append(cut);
      }
      for (const [a, b] of feetOf(ch.textContent, em)) {
        if (b - a >= em * 0.12) spots.push({ x0, y, a, b });
      }
    }

    // Two or three drips, from the widest feet, never side by side: one long run, the rest short.
    const want = lit.length >= 5 ? 3 : 2;
    const ranked = spots.map((f) => [(f.b - f.a) / em + rand() * 0.35, f]).sort((p, q) => q[0] - p[0]).map(([, f]) => f);
    const chosen = [];
    for (const f of ranked) {
      const x = f.x0 + (f.a + f.b) / 2;
      if (chosen.every((c) => Math.abs(c.x0 + (c.a + c.b) / 2 - x) > em * 1.2)) chosen.push(f);
      if (chosen.length === want) break;
    }
    const lengths = [0.95 + rand() * 0.45, 0.38 + rand() * 0.22, 0.2 + rand() * 0.12].slice(0, chosen.length);
    for (let i = lengths.length - 1; i > 0; i--) {
      const j = Math.floor(rand() * (i + 1));
      [lengths[i], lengths[j]] = [lengths[j], lengths[i]];
    }
    // They end above what is under the word, which stays readable.
    const under = hero.nextElementSibling?.textContent ? hero.getBoundingClientRect().bottom - wrap.top + parseFloat(getComputedStyle(hero.nextElementSibling).paddingTop) - 2 : wrap.height - 4;
    const room = under;
    chosen.forEach((f, i) => {
      const footW = f.b - f.a;
      const foot = Math.min(footW, em * 0.42);
      const x = f.x0 + (f.a + f.b) / 2;
      const stream = Math.max(em * 0.13, Math.min(foot * 0.6, em * 0.2));
      const length = Math.min(em * lengths[i], room - f.y);
      if (length < em * 0.16) return;
      const d = document.createElementNS(NS, 'g');
      d.setAttribute('class', 'drop');
      d.style.setProperty('--delay', `${i * 220 + ((rand() * 200) | 0)}ms`);
      const p = document.createElementNS(NS, 'path');
      p.setAttribute('d', dripShape(x, f.y, foot, stream, length, em));
      d.append(p);
      goo.append(d);
    });
    svg.append(goo, crisp);
    hero.classList.add('is-goo');
    svg.classList.toggle('is-still', !animate || reduced.matches);
  }

  let resizing = 0;
  new ResizeObserver(() => {
    clearTimeout(resizing);
    resizing = setTimeout(() => { if (shown && size() !== drawn) paint(false); }, 120);
  }).observe(hero);

  return {
    /** Draws the goo of `address`, now in `hero`. */
    draw(address) {
      shown = address;
      return paint(true);
    },
    clear,
  };
}

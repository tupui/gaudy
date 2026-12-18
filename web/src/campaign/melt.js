/**
 * GAUDY melts on the campaign's members: every drop off him is simulated,
 * nothing is keyframed. In his picture's pixels (1536 × 864) and seconds.
 *
 * A drop swells at a tip of his paint (his chin's drip, the underside of his
 * palm, four drips of his jaw). It hangs by a neck that holds it with a force
 * growing with its stretch and its cross-section; stretching thins the neck,
 * so its hold has a ceiling, and once the fed drop outweighs it (Tate's law)
 * the neck runs away, slowed by the goo's viscosity, until it pinches or the
 * drop touches what is under it. The drop falls under gravity with a small
 * satellite; the neck's upper half springs back into a new bulb.
 *
 * A drop that lands on a member throws a few droplets and sends a wave of goo
 * down it: from where it landed it spreads to both sides and runs down, its
 * edge fingering into drips with long tails, over the member's body alone
 * (its connected parts, not a snowflake or a star), so it lies on the member
 * and never hangs beside it. Each wave leaves the member's next level behind
 * it, its edge hidden under the goo; the last, the thickest, covers the
 * member from side to side and leaves its top level, Molten. Where a finger
 * runs off the body (a brim, a chin) a drip lets go. The goo runs out at the
 * member's foot, so what is left at rest is the Molten frame itself.
 *
 * The goo is SVG: circles and trails merged by one filter into one liquid
 * with depth, lit as he is painted, from the upper left: shaded, glossed,
 * inked with his dark rim, casting a soft shadow on what it lies on (the
 * colours are theme.css's --goo-*).
 * Where a drop leaves his paint, its neck fades in over a few pixels and a
 * patch of his paint's colour covers his outline there, so it runs out of him
 * instead of sitting on him. A member's levels are drawn on a canvas while
 * the waves run.
 *
 * The variety (a wave's fingers, a splash's droplets) comes from a fixed
 * sequence, the same on every visit: this is drawing, not randomness.
 */

const W = 1536, H = 864;
const G = 2400; // px/s², a pixel of his picture being about 4 mm
const DT = 1 / 240;
const LAST = 16; // s: whatever has not settled by then is settled
const NS = 'http://www.w3.org/2000/svg';

/**
 * Where he drips from, on his picture: the tip's centre x and the row where
 * it leaves his paint (y), the neck's radius at the root (R), the bulb that
 * just outweighs the hold (Rc), viscosity, feed (px³/s), drops, and when it
 * starts. The front ones pour on the members, the back ones fall behind them.
 */
const SOURCES = [
  { layer: 'front', x: 1282, y: 444, R: 6.5, Rc: 11, eta: 1.5e4, feed: 6200, drops: 4, delay: 0.25 },
  { layer: 'front', x: 934, y: 395, R: 6.5, Rc: 12, eta: 1.5e4, feed: 8200, drops: 4, delay: 0.7 },
  { layer: 'back', x: 1195, y: 390, R: 5, Rc: 7.5, eta: 1e4, feed: 1700, drops: 2, delay: 0 },
  { layer: 'back', x: 903, y: 328, R: 5, Rc: 7.5, eta: 1e4, feed: 1500, drops: 2, delay: 0.9 },
  { layer: 'back', x: 971, y: 348, R: 4.2, Rc: 7, eta: 1e4, feed: 1400, drops: 2, delay: 1.8 },
  { layer: 'back', x: 1145, y: 351, R: 5, Rc: 7.5, eta: 1e4, feed: 1600, drops: 2, delay: 2.6 },
];
/** A drip off a member's edge: the bulb it lets go at, and how many a wave may start. */
const EDGE_RC = 4.6, EDGE_DRIPS = 7;
/** A wave: how fast it spreads to its sides and runs down (px/s), and how far its fingers run ahead (px). */
const SPREAD = 330, RUN = 165, FINGER = 105;
/** A wave's columns are 2 px wide. */
const COL = 2;

const ball = (v) => Math.cbrt((3 * v) / (4 * Math.PI));
const vol = (r) => (4 / 3) * Math.PI * r ** 3;

/** A fixed sequence in [0, 1) (mulberry32). */
function sequence(seed) {
  return () => {
    seed = (seed + 0x6d2b79f5) | 0;
    let t = Math.imul(seed ^ (seed >>> 15), 1 | seed);
    t = (t + Math.imul(t ^ (t >>> 7), 61 | t)) ^ t;
    return ((t ^ (t >>> 14)) >>> 0) / 4294967296;
  };
}

/** One drip: a bulb on a neck of fixed volume, fed at its source or holding what ran into it. */
class Drip {
  constructor({ layer, x, y, R, Rc, eta, feed, drops, delay = 0, V }) {
    Object.assign(this, { layer, x, y: y - 1, R, eta, feed, drops, delay });
    this.L0 = 5;
    this.rmin = 0.8;
    this.k = (vol(Rc) * G) / (R * R * this.L0);
    this.v0 = vol(R * 1.05);
    this.V = V ?? this.v0;
    this.ext = 0;
    this.vel = 0;
    this.t = 0;
    this.n = 0;
  }
  get rb() { return ball(this.V); }
  get rn() { return this.R * Math.sqrt(this.L0 / (Math.max(this.ext, 0) + this.L0)); }
  get by() { return this.y + this.rb + this.ext; }
  get done() { return this.n >= this.drops; }
  get still() { return Math.abs(this.vel) < 2 && (this.done || !this.feed); }

  /** A step; a drop it lets go of, or null. `floor` is the surface under it. */
  step(dt, floor) {
    this.t += dt;
    if (this.t < this.delay) return null;
    if (!this.done) this.V += this.feed * dt;
    const m = this.V, rn2 = this.rn ** 2;
    const c = (this.eta * rn2) / ((Math.max(this.ext, 0) + this.L0) * m);
    this.vel = (this.vel + (G - (this.k * rn2 * this.ext) / m) * dt) / (1 + c * dt);
    this.ext += this.vel * dt;
    const touched = this.by + this.rb >= floor;
    if (this.done || (this.rn >= this.rmin && !touched)) return null;
    const drop = { x: this.x, y: this.by, vy: this.vel, r: this.rb, V: this.V, neck: this.ext, satellite: this.rn * 1.6, touched };
    this.n += 1;
    this.V = this.v0;
    this.ext = Math.min(this.ext * 0.15, 6);
    this.vel = -260;
    return drop;
  }

  /** The neck's radius at s ∈ [0, 1], root to bulb: a smooth taper into the bulb. */
  profile(s) {
    const rn = this.rn;
    return Math.max(rn + (this.R - rn) * (1 - s) ** 1.3, this.rb * 0.85 * s ** 10);
  }
}

/** A member's body: the connected parts of its Clean frame big enough to be part of it. */
function body(img, s) {
  const c = Object.assign(document.createElement('canvas'), { width: s, height: s });
  const g = c.getContext('2d', { willReadFrequently: true });
  g.drawImage(img, 0, 0, s, s);
  const px = g.getImageData(0, 0, s, s).data;
  const out = new Uint8Array(s * s), seen = new Uint8Array(s * s);
  const stack = [];
  for (let i = 0; i < s * s; i++) {
    if (seen[i] || px[i * 4 + 3] <= 110) continue;
    const part = [];
    stack.push(i);
    seen[i] = 1;
    while (stack.length) {
      const j = stack.pop();
      part.push(j);
      const x = j % s;
      for (const k of [x > 0 ? j - 1 : -1, x < s - 1 ? j + 1 : -1, j - s, j + s]) {
        if (k >= 0 && k < s * s && !seen[k] && px[k * 4 + 3] > 110) { seen[k] = 1; stack.push(k); }
      }
    }
    if (part.length >= s * s * 0.01) for (const j of part) out[j] = 1;
  }
  return out;
}

/** A body's rows in each column, as [first, last] spans, a gap of a few px bridged. */
function columns(shape, s) {
  return Array.from({ length: Math.ceil(s / COL) }, (_, i) => {
    const x = Math.min(s - 1, i * COL + 1), spans = [];
    for (let y = 0; y < s; y++) {
      if (!shape[y * s + x]) continue;
      const at = spans[spans.length - 1];
      if (at && y - at[1] <= 4) at[1] = y;
      else spans.push([y, y]);
    }
    return spans;
  });
}

const svg = (tag, attrs = {}) => {
  const el = document.createElementNS(NS, tag);
  for (const [k, v] of Object.entries(attrs)) el.setAttribute(k, v);
  return el;
};
const f2 = (n) => n.toFixed(2);
const circle = (x, y, r) => (r > 0.2 ? `M${f2(x - r)} ${f2(y)}a${f2(r)} ${f2(r)} 0 1 0 ${f2(2 * r)} 0a${f2(r)} ${f2(r)} 0 1 0 ${f2(-2 * r)} 0` : '');

/**
 * The goo's filter: shapes merged into one liquid with depth, lit as he is
 * (from the upper left): the shape's blurred alpha is its height, which a
 * light shades and a second light glosses, inked with his dark rim, and it
 * casts a soft shadow down to the right onto what it lies on.
 */
function gooFilter() {
  // only where goo can be: under his drips and over the members (it costs per pixel)
  const f = svg('filter', { id: 'melt-goo', filterUnits: 'userSpaceOnUse', x: 600, y: 280, width: W - 600 + 20, height: H - 280 + 60, 'color-interpolation-filters': 'sRGB' });
  const add = (tag, attrs, light) => {
    const el = svg(tag, attrs);
    if (light) el.append(svg('feDistantLight', light));
    f.append(el);
  };
  add('feGaussianBlur', { in: 'SourceAlpha', stdDeviation: '1.4', result: 'b' });
  add('feColorMatrix', { in: 'b', type: 'matrix', values: '0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 16 -6', result: 'a' });
  // its height: round, highest in its thick middle
  add('feGaussianBlur', { in: 'a', stdDeviation: '2.4', result: 'h' });
  add('feDiffuseLighting', { in: 'h', surfaceScale: '5', diffuseConstant: '1', result: 'diffuse', class: 'light' }, { azimuth: '225', elevation: '48' });
  add('feFlood', { class: 'body' }); add('feComposite', { in2: 'a', operator: 'in', result: 'fill' });
  add('feComposite', { in: 'fill', in2: 'diffuse', operator: 'arithmetic', k1: '0.75', k2: '0.38', result: 'lit' });
  add('feSpecularLighting', { in: 'h', surfaceScale: '5', specularConstant: '1.3', specularExponent: '60', result: 'spec', class: 'gloss' }, { azimuth: '225', elevation: '58' });
  add('feComposite', { in: 'spec', in2: 'a', operator: 'in', result: 'shine' });
  add('feComposite', { in: 'shine', in2: 'lit', operator: 'arithmetic', k2: '0.45', k3: '1', result: 'wet' });
  add('feComposite', { in: 'wet', in2: 'a', operator: 'in', result: 'goo' });
  add('feMorphology', { in: 'a', operator: 'dilate', radius: '0.9', result: 'ad' });
  add('feFlood', { class: 'ink' }); add('feComposite', { in2: 'ad', operator: 'in', result: 'rim' });
  add('feOffset', { in: 'a', dx: '2.2', dy: '3.4', result: 'down' });
  add('feGaussianBlur', { in: 'down', stdDeviation: '2.2', result: 'soft' });
  add('feFlood', { class: 'shadow' }); add('feComposite', { in2: 'soft', operator: 'in', result: 'cast' });
  const merge = svg('feMerge');
  for (const n of ['cast', 'rim', 'goo']) merge.append(svg('feMergeNode', { in: n }));
  f.append(merge);
  return f;
}

/** A layer of goo over his picture: each source's neck opens into him and fades into his paint. */
function layer(name, sources, defs) {
  const el = svg('svg', { class: `melt is-${name}`, viewBox: `0 0 ${W} ${H}`, 'aria-hidden': 'true' });
  const d = svg('defs');
  if (defs) d.append(gooFilter());
  // everything but a box above each source's row, so a neck's top opens into him
  const clip = svg('clipPath', { id: `melt-${name}-clip` });
  clip.append(svg('path', {
    'clip-rule': 'evenodd',
    d: `M-200 -200H${W + 200}V${H + 400}H-200Z` + sources.map((s) => `M${s.x - s.R - 6} ${s.y - 40}h${2 * s.R + 12}v40h${-2 * s.R - 12}Z`).join(''),
  }));
  d.append(clip);
  el.append(d);
  const g = svg('g', { filter: 'url(#melt-goo)', 'clip-path': `url(#melt-${name}-clip)` });
  const path = svg('path', { fill: '#fff' });
  g.append(path);
  el.append(g);
  // over each root, his paint's lime fading into the neck: it leaves him without a seam
  sources.forEach((s, i) => {
    const id = `melt-${name}-root-${i}`;
    const grad = svg('linearGradient', { id, gradientUnits: 'userSpaceOnUse', x1: 0, x2: 0, y1: s.y - 6, y2: s.y + 5 });
    grad.append(svg('stop', { offset: 0, class: 'melt-root' }), svg('stop', { offset: 1, class: 'melt-root is-out' }));
    d.append(grad);
    el.append(svg('ellipse', { class: 'melt-patch', fill: `url(#${id})`, cx: s.x, cy: s.y - 1, rx: s.R - 0.6, ry: 6 }));
  });
  return { el, path };
}

/**
 * Pours on the members, in `scene` (his picture's box). Each member is
 * `{ el, levels }`: its box in the scene and its stacked level images, all
 * decoded. Calls `done` once everything has settled, the members at their top
 * level and nothing of the waves left; `stop()` ends it early.
 */
export function pour(scene, members, { done }) {
  const next = sequence(7);

  // his eyes, behind everything else he does
  const eyes = svg('svg', { class: 'melt-eyes', viewBox: `0 0 ${W} ${H}`, 'aria-hidden': 'true' });
  const grad = svg('radialGradient', { id: 'melt-glow' });
  for (const [o, cls] of [['0', 'hot'], ['.25', 'lit'], ['1', 'out']]) grad.append(svg('stop', { offset: o, class: cls }));
  const eyeDefs = svg('defs');
  eyeDefs.append(grad);
  eyes.append(eyeDefs);
  const glows = [[1068, 108, 62], [1170, 110, 48]].map(([cx, cy, r]) => svg('circle', { cx, cy, r, fill: 'url(#melt-glow)', opacity: 0 }));
  eyes.append(...glows);

  const back = layer('back', SOURCES.filter((s) => s.layer === 'back'), true);
  const front = layer('front', SOURCES.filter((s) => s.layer === 'front'), false);
  scene.prepend(eyes, back.el);
  scene.append(front.el);

  // each member where it stands in his picture (its layout box, not where an
  // entrance has it this frame), with its body and a canvas for its levels
  const k = W / scene.clientWidth;
  const ms = members.map(({ el, levels }, i) => {
    const s = Math.round(el.offsetWidth * k);
    const px = Math.min(levels[0].naturalWidth, Math.round(el.offsetWidth * devicePixelRatio));
    const canvas = Object.assign(document.createElement('canvas'), { width: px, height: px });
    canvas.setAttribute('aria-hidden', 'true');
    canvas.getContext('2d').drawImage(levels[0], 0, 0, px, px);
    el.append(canvas);
    const x = el.offsetLeft * k, y = el.offsetTop * k;
    // its goo, in its own box: it sinks into the dark where the member does
    const goo = svg('svg', { class: 'melt is-on', viewBox: `${f2(x)} ${f2(y)} ${s} ${s}`, 'aria-hidden': 'true' });
    const g = svg('g', { filter: 'url(#melt-goo)' });
    const path = svg('path', { fill: '#fff' });
    g.append(path);
    goo.append(g);
    el.append(goo);
    const shape = body(levels[0], s);
    return { key: `m${i}`, levels, canvas, goo, s, x, y, path, body: shape, columns: columns(shape, s), level: 0, landed: 0, waves: [] };
  });
  const layers = { front, back };
  for (const m of ms) layers[m.key] = m;
  /** The member whose body is at (x, y), or null. */
  const at = (x, y) => {
    for (const m of ms) {
      const lx = Math.floor(x - m.x), ly = Math.floor(y - m.y);
      if (lx >= 0 && ly >= 0 && lx < m.s && ly < m.s && m.body[ly * m.s + lx]) return m;
    }
    return null;
  };
  /** The first body at or under (x, y), as a row, or Infinity. */
  const below = (x, y) => {
    for (let yy = Math.max(0, Math.floor(y)); yy < H + 40; yy++) if (at(x, yy)) return yy;
    return Infinity;
  };

  let drips = SOURCES.map((s) => new Drip(s));
  const floors = new Map();
  let drops = [], threads = [], beads = [];
  let t = 0;

  /** A wave's fingers, about `gap` columns apart: in each column, 0 between them to 1 at a finger's middle, and where those are. */
  function fingers(n, gap) {
    const f = new Float32Array(n), middles = [];
    for (let c = next() * gap; c < n; c += gap * (0.75 + next() * 0.7)) {
      const w = gap * (0.42 + next() * 0.25), h = 0.45 + next() * 0.55;
      middles.push({ i: Math.round(Math.min(n - 1, c)), r: 4.2 + h * 3.2, len: 45 + next() * 70 });
      for (let i = Math.max(0, Math.ceil(c - w)); i <= Math.min(n - 1, c + w); i++) {
        f[i] = Math.max(f[i], h * (0.5 + 0.5 * Math.cos((Math.PI * (i - c)) / w)) ** 0.7);
      }
    }
    return { f, middles };
  }

  /** Goo lands on a member at (x, y): droplets, and a wave for each of his drops. */
  function impact(m, x, y, vy, V, main) {
    const r = ball(V);
    // a few droplets thrown up and out, more the bigger and faster it came
    const n = main ? 4 + Math.round(next() * 3) : Math.round(next() * 2);
    const power = Math.min(1.2, Math.abs(vy) / 400);
    for (let i = 0; i < n; i++) {
      const a = -Math.PI * (0.15 + (0.7 * (i + next() * 0.8)) / Math.max(1, n));
      const sp = (60 + next() * 160) * (0.4 + power);
      beads.push({ x, y: y - 2, vx: Math.cos(a) * sp, vy: Math.sin(a) * sp, r: 0.8 + next() * 1.6 * Math.min(1, r / 6) });
    }
    if (!main) return;
    m.landed += 1;
    const top = m.levels.length - 1;
    const drops = SOURCES.find((s) => s.layer === 'front').drops;
    const level = Math.min(top, Math.round((m.landed * top) / drops));
    const size = m.columns.length, last = level === top;
    // the last covers the member; those before it run in rivulets, more each time
    const { f: finger, middles } = fingers(size, last ? 17 : 30 - 4 * level);
    m.waves.push({
      level, last, born: t, x: (x - m.x) / COL, y: y - m.y, r, drips: 0,
      finger, middles, tail: fingers(size, 19).f,
      front: new Float32Array(size).fill(-1), thick: new Float32Array(size),
    });
  }

  /** A wave runs: where its front is in each column, and how much goo lies behind it. */
  function run(m, wave) {
    const { finger, tail, front, thick } = wave;
    for (let i = 0; i < front.length; i++) {
      const age = t - wave.born - (Math.abs(i - wave.x) * COL) / SPREAD;
      if (age <= 0) continue;
      const was = front[i];
      // it starts quick, off the drop's fall, and runs on at its own pace
      const ahead = FINGER * (1 - Math.exp(-age * 1.1)) * finger[i];
      front[i] = wave.y + 14 * (1 - Math.exp(-age * 6)) + RUN * age + ahead;
      // the last is a curtain its fingers hang from; the others are only their rivulets
      thick[i] = wave.last ? Math.min(1, age / 0.35) * (26 + 22 * tail[i]) + ahead : 0;
      // a finger that runs off the body lets a drip go there
      if (!wave.last || wave.drips >= EDGE_DRIPS || finger[i] < 0.5 || finger[i] < finger[i - 1] || finger[i] < finger[i + 1]) continue;
      const end = m.columns[i].find(([, b]) => was < b && front[i] >= b);
      if (!end || end[1] > m.s * 0.9) continue;
      wave.drips += 1;
      drips.push(new Drip({ layer: m.key, x: m.x + i * COL + 1, y: m.y + end[1] - 1, R: 2.6, Rc: EDGE_RC, eta: 1.2e4, feed: 0, drops: 1, V: vol(EDGE_RC * 1.15) }));
    }
  }

  function step(dt) {
    t += dt;
    for (const d of drips) {
      if (!floors.has(d)) floors.set(d, d.layer !== 'back' ? below(d.x, d.y + 2) : Infinity);
      const drop = d.step(dt, floors.get(d));
      if (!drop) continue;
      // the neck's upper half springs back, its lower half trails the drop
      threads.push({ x: d.x, y: d.y, len: drop.neck * 0.55, r: drop.satellite / 1.6, age: 0, layer: d.layer });
      const main = d.drops > 1;
      if (drop.touched) {
        const y = floors.get(d);
        impact(at(drop.x, y), drop.x, y, drop.vy, drop.V, main);
        continue;
      }
      drops.push({ ...drop, layer: d.layer, main, tail: drop.neck * 0.45, age: 0 });
      drops.push({ x: d.x, y: d.y + drop.neck * 0.55, vy: drop.vy * 0.4, r: drop.satellite, V: vol(drop.satellite), layer: d.layer, main: false, tail: 0, age: 0 });
    }
    for (const d of drops) {
      d.age += dt;
      d.vy += G * dt;
      const y = d.y + d.vy * dt;
      if (d.layer !== 'back') {
        for (let yy = Math.floor(d.y + d.r); yy <= y + d.r; yy++) {
          const m = at(d.x, yy);
          if (m) { impact(m, d.x, yy, d.vy, d.V, d.main); d.gone = true; break; }
        }
      }
      d.y = y;
      if (d.y > H + 40) d.gone = true;
    }
    drops = drops.filter((d) => !d.gone);
    for (const th of threads) th.age += dt;
    threads = threads.filter((th) => th.age < 0.12);
    for (const b of beads) {
      b.vy += G * dt; b.x += b.vx * dt; b.y += b.vy * dt;
      const on = b.vy > 0 && at(b.x, b.y);
      if (on || b.y > H + 20) b.gone = true;
    }
    beads = beads.filter((b) => !b.gone);
    // a drip off a member that has let go is gone: its level has its own
    drips = drips.filter((d) => !d.done || d.drops > 1);
    for (const m of ms) {
      for (const wave of m.waves) run(m, wave);
      // a wave past the member's foot is over: its level stands
      while (m.waves.length && m.waves[0].front.every((y) => y >= 0 && y > m.s + 130)) m.level = m.waves.shift().level;
    }
  }

  const settled = () => t >= LAST || (drips.every((d) => d.still) && !drops.length && !threads.length && !beads.length && ms.every((m) => m.level === m.levels.length - 1 && !m.waves.length));

  function strand(d) {
    if (d.t < d.delay) return '';
    let p = circle(d.x, d.y, d.R);
    const len = d.by - d.y, steps = Math.max(4, Math.ceil(len / 0.8));
    for (let i = 1; i < steps; i++) p += circle(d.x, d.y + (i / steps) * len, d.profile(i / steps));
    return p + circle(d.x, d.by, d.rb);
  }

  /** A wave's goo: in each column, what lies behind its front, on the body alone. */
  function wavePath(m, wave) {
    let d = '';
    const { front, thick } = wave, n = front.length;
    // the edge between two columns lies halfway, so the goo's sides slope instead of stepping
    const between = (a, b, at) => (b < 0 || b >= n || thick[b] <= 0.5 ? at(a) : (at(a) + at(b)) / 2);
    const bottom = (i) => front[i], top = (i) => front[i] - thick[i];
    for (let i = 0; i < n; i++) {
      if (thick[i] <= 0.5) continue;
      const x = m.x + i * COL;
      const l0 = between(i, i - 1, top), r0 = between(i, i + 1, top), l1 = between(i, i - 1, bottom), r1 = between(i, i + 1, bottom);
      for (const [a, b] of m.columns[i]) {
        if (Math.max(l1, r1) <= a || Math.min(l0, r0) >= b + 1) continue;
        const y = (v) => f2(m.y + Math.min(b + 1, Math.max(a, v)));
        d += `M${f2(x - 0.1)} ${y(l0)}V${y(l1)}L${f2(x + COL + 0.1)} ${y(r1)}V${y(r0)}Z`;
      }
    }
    // a rivulet, or a finger of the last wave: a round head, its tail thinning up to nothing
    for (const { i, r, len } of wave.middles) {
      const head = wave.front[i] - r, long = Math.min(len, (wave.front[i] - wave.y) * 0.8);
      if (wave.front[i] <= 0 || long <= 0) continue;
      const x = m.x + i * COL;
      const on = (y) => (!wave.last || y > wave.front[i] - wave.thick[i]) && m.columns[i].some(([a, b]) => y >= a && y <= b);
      for (let y = 0; y < long; y += 1.2) {
        const u = y / long;
        if (on(head - y)) d += circle(x + Math.sin((head - y) * 0.045 + i) * 1.6, m.y + head - y, r * Math.max(0.5 * (1 - u) ** 0.6, 1 - (y / r) ** 2 * 0.35));
      }
    }
    const age = t - wave.born;
    if (age < 0.3) {
      // the drop that has just landed, slumping into its wave
      const h = wave.r * (1 - age / 0.3) ** 1.5;
      d += circle(m.x + wave.x * COL, m.y + wave.y - h * 0.6, h);
    }
    return d;
  }

  function drawGoo() {
    const paths = {};
    for (const name in layers) paths[name] = '';
    for (const d of drips) paths[d.layer] += strand(d);
    for (const th of threads) {
      const left = 1 - th.age / 0.12;
      for (let y = 0; y < th.len * left; y += 0.8) paths[th.layer] += circle(th.x, th.y + y, Math.max(0.9, th.r * left));
    }
    for (const d of drops) {
      // falling, a drop stretches along its speed, and its tail joins it
      const stretch = Math.min(d.r * 1.4, d.vy * 0.006);
      let p = circle(d.x, d.y, d.r) + circle(d.x, d.y - stretch * 0.6, d.r * 0.82) + circle(d.x, d.y - stretch, d.r * 0.6);
      const tail = d.tail * Math.max(0, 1 - d.age / 0.09);
      for (let y = 0; y < tail; y += 0.8) p += circle(d.x, d.y - d.r - y, Math.max(0.9, d.r * 0.22 * (1 - y / tail)));
      paths[d.layer] += p;
    }
    for (const b of beads) paths.front += circle(b.x, b.y, b.r);
    for (const m of ms) for (const wave of m.waves) paths[m.key] += wavePath(m, wave);
    for (const name in layers) layers[name].path.setAttribute('d', paths[name]);
    const glow = t < 0.1 ? 0 : t < 0.5 ? ((t - 0.1) / 0.4) * (0.7 + 0.3 * Math.sin(t * 90)) : 0.8 + 0.12 * Math.sin(t * 5.3);
    glows[0].setAttribute('opacity', glow.toFixed(3));
    glows[1].setAttribute('opacity', (glow * 0.9).toFixed(3));
  }

  /** A member: the level it stands at, and each wave's level where that wave has passed. */
  function drawMember(m) {
    if (!m.waves.length && m.drawn === m.level) return;
    const px = m.canvas.width, q = px / m.s;
    const g = m.canvas.getContext('2d');
    g.setTransform(1, 0, 0, 1, 0, 0);
    g.clearRect(0, 0, px, px);
    g.drawImage(m.levels[m.level], 0, 0, px, px);
    for (const wave of m.waves) {
      g.save();
      g.beginPath();
      // its edge lies under the goo, a little behind the front
      for (let i = 0; i < wave.front.length; i++) {
        const y = wave.front[i] - Math.min(10, wave.thick[i] / 2);
        if (wave.front[i] > 0) g.rect(Math.floor(i * COL * q), 0, Math.ceil(COL * q) + 1, y * q);
      }
      g.clip();
      g.clearRect(0, 0, px, px);
      g.drawImage(m.levels[wave.level], 0, 0, px, px);
      g.restore();
    }
    m.drawn = m.level;
  }

  let raf = 0, last = 0, acc = 0, over = false;
  function frame(now) {
    acc += last ? Math.min(0.05, (now - last) / 1000) : 0;
    last = now;
    while (acc >= DT) { step(DT); acc -= DT; }
    drawGoo();
    for (const m of ms) drawMember(m);
    if (settled()) {
      // the members' own top level takes over: nothing of the waves is left
      over = true;
      done();
      for (const m of ms) { m.canvas.remove(); m.goo.remove(); }
      return;
    }
    raf = requestAnimationFrame(frame);
  }
  raf = requestAnimationFrame(frame);

  return {
    /** Ends it where it is. */
    stop() {
      if (over) return;
      over = true;
      cancelAnimationFrame(raf);
    },
  };
}

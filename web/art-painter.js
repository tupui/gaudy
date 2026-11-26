/**
 * The splash's art: GAUDY, the melted painter.
 *
 * He fills the splash. Over the empty dark beside him hangs his latest find:
 * the live hit, set like a poster. Every character shown is real. Until a hit
 * arrives, the poster shows what grinding is: real Stellar addresses, keys made
 * on this machine and thrown away; a hit then types itself over the last one.
 * A browser that cannot make Ed25519 keys shows nothing until a hit.
 * Clicking the find lifts the curtain and opens the grab. The card shows him alone.
 *
 * Plugs into createSplash({ art: painterArt({ src }) }); styles in theme.css.
 */
import { LEN, VERSION, seal } from './strkey.js';

function litMask(hit) {
  const m = new Array(LEN).fill(false);
  for (const w of hit.words) {
    const start = Math.max(0, w.start | 0);
    for (let i = start; i < Math.min(LEN, start + (w.len | 0)); i++) m[i] = true;
  }
  return m;
}

/** A real G address: a fresh Ed25519 key made by the browser, its secret never kept. */
async function realAddress() {
  const pair = await crypto.subtle.generateKey({ name: 'Ed25519' }, true, ['sign', 'verify']);
  const raw = new Uint8Array(35);
  raw[0] = VERSION.G;
  raw.set(new Uint8Array(await crypto.subtle.exportKey('raw', pair.publicKey)), 1);
  return seal(raw);
}

export function painterArt({ src = './assets/painter.webp' } = {}) {
  let ctx, poster, addr, cost, current = null;
  let timer = 0, trying = 0, candidate = '', canMake = true;

  /** The first `n` characters of the hit, the rest still the key it is replacing. */
  function paint(text, mask, n, under) {
    addr.replaceChildren();
    let i = 0;
    const kind = (k) => (k >= n ? 'try' : mask[k] ? 'w' : '');
    while (i < LEN) {
      let j = i;
      while (j < LEN && kind(j) === kind(i)) j++;
      const k = kind(i);
      const part = (k === 'try' ? under : text).slice(i, j);
      if (k) {
        const s = document.createElement('span');
        s.className = k;
        s.textContent = part;
        addr.append(s);
      } else {
        addr.append(part);
      }
      i = j;
    }
  }

  const blank = new Array(LEN).fill(false);

  /** Before a hit: real keys, one after another, as the grinder tries them. */
  function tryKeys() {
    clearInterval(timer);
    clearInterval(trying);
    if (!canMake || ctx.reduced) { poster.hidden = true; return; }
    let busy = false;
    const next = async () => {
      if (busy) return;
      busy = true;
      try {
        candidate = await realAddress();
        if (!current) { poster.hidden = false; paint('', blank, 0, candidate); }
      } catch {
        // no Ed25519 in this browser: show nothing rather than something made up
        canMake = false;
        clearInterval(trying);
        if (!current) poster.hidden = true;
      } finally {
        busy = false;
      }
    };
    next();
    trying = setInterval(next, 120);
  }

  return {
    mount(root, c) {
      ctx = c;
      root.classList.add('is-painter');

      const img = document.createElement('img');
      img.className = 'painter';
      img.src = src;
      img.alt = '';
      img.decoding = 'async';
      root.append(img);

      if (ctx.card) return;

      poster = document.createElement('button');
      poster.type = 'button';
      poster.className = 'painter-hit';
      poster.disabled = true;
      poster.hidden = true;
      addr = document.createElement('span');
      addr.className = 'painter-addr';
      cost = document.createElement('span');
      cost.className = 'painter-cost';
      poster.append(addr, cost);
      poster.addEventListener('click', () => { if (current && !current.gone) ctx.grab(current); });
      root.append(poster);
      tryKeys();
    },

    show(hit) {
      if (!poster) return;
      current = hit;
      poster.classList.remove('is-gone');
      poster.disabled = !hit;
      if (!hit) {
        cost.textContent = '';
        poster.removeAttribute('aria-label');
        tryKeys();
        return;
      }
      clearInterval(trying);
      poster.hidden = false;
      const words = hit.words.map((w) => w.word).join(' ');
      poster.setAttribute('aria-label', `${words}, ${hit.price} XLM, ${hit.address}. Grab it.`);
      const b = document.createElement('b');
      b.textContent = hit.price;
      cost.replaceChildren(b, ' XLM');
      const mask = litMask(hit);
      clearInterval(timer);
      if (ctx.reduced || !candidate) { paint(hit.address, mask, LEN, ''); return; }
      // the hit types itself over the last key tried, two characters a frame
      const under = candidate;
      let n = 0;
      timer = setInterval(() => {
        n = Math.min(LEN, n + 2);
        paint(hit.address, mask, n, under);
        if (n >= LEN) clearInterval(timer);
      }, 22);
    },

    sold(hit) {
      if (!poster || current !== hit) return;
      hit.gone = true;
      poster.classList.add('is-gone');
      poster.disabled = true;
      cost.textContent = 'SOLD';
    },

    stop() {
      clearInterval(timer);
      clearInterval(trying);
    },
  };
}

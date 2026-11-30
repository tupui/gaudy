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
import { LEN, VERSION, litMask, seal } from './strkey.js';

/** A real G address: a fresh Ed25519 key made by the browser, its secret never kept. */
async function realAddress() {
  const pair = await crypto.subtle.generateKey({ name: 'Ed25519' }, true, ['sign', 'verify']);
  const raw = new Uint8Array(35);
  raw[0] = VERSION.G;
  raw.set(new Uint8Array(await crypto.subtle.exportKey('raw', pair.publicKey)), 1);
  return seal(raw);
}

export function painterArt({ src }) {
  let ctx, poster, addr, current = null;
  let timer = 0, trying = 0, candidate = '';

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
    let busy = false;
    const next = async () => {
      if (busy) return;
      busy = true;
      try {
        candidate = await realAddress();
        if (!current) { poster.hidden = false; paint('', blank, 0, candidate); }
      } catch {
        // no Ed25519 in this browser: show nothing rather than something made up
        clearInterval(trying);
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
      poster.append(addr);
      poster.addEventListener('click', ctx.grab);
      root.append(poster);
      if (!ctx.reduced) tryKeys();
    },

    show(hit) {
      current = hit;
      clearInterval(trying);
      poster.hidden = false;
      poster.disabled = false;
      poster.setAttribute('aria-label', `${hit.words.map((w) => w.word).join(' ')}, ${hit.address}. Grab it.`);
      const mask = litMask(hit.words);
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

    stop() {
      clearInterval(timer);
      clearInterval(trying);
    },
  };
}

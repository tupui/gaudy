/**
 * The splash's art: GAUDY, the melted painter.
 *
 * He fills the splash. Over the empty dark beside him hangs his latest find:
 * the live hit, set like a poster, spinning like the grinder until it locks.
 * Clicking it lifts the curtain and opens the grab. The card shows him alone.
 *
 * Plugs into createSplash({ art: painterArt({ src }) }); styles in theme.css.
 */

const LEN = 56;
const A32 = 'ABCDEFGHIJKLMNOPQRSTUVWXYZ234567';
const rc = () => A32[(Math.random() * 32) | 0];

function litMask(hit) {
  const m = new Array(LEN).fill(false);
  for (const w of hit.words) {
    const start = Math.max(0, w.start | 0);
    for (let i = start; i < Math.min(LEN, start + (w.len | 0)); i++) m[i] = true;
  }
  return m;
}

export function painterArt({ src = './assets/painter.webp' } = {}) {
  let ctx, poster, addr, cost, timer = 0, current = null;

  /** The first `n` characters of the hit, the rest still spinning. */
  function paint(text, mask, n) {
    addr.replaceChildren();
    let i = 0;
    const kind = (k) => (k >= n ? 'spin' : mask[k] ? 'w' : '');
    while (i < LEN) {
      let j = i;
      while (j < LEN && kind(j) === kind(i)) j++;
      const k = kind(i);
      const part = k === 'spin' ? Array.from({ length: j - i }, rc).join('') : text.slice(i, j);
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

  function spin() {
    clearInterval(timer);
    const blank = new Array(LEN).fill(false);
    paint('', blank, 0);
    if (!ctx.reduced) timer = setInterval(() => paint('', blank, 0), 70);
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
      addr = document.createElement('span');
      addr.className = 'painter-addr';
      cost = document.createElement('span');
      cost.className = 'painter-cost';
      poster.append(addr, cost);
      poster.addEventListener('click', () => { if (current && !current.gone) ctx.grab(current); });
      root.append(poster);
      spin();
    },

    show(hit) {
      if (!poster) return;
      current = hit;
      poster.classList.remove('is-gone');
      poster.disabled = !hit;
      if (!hit) {
        cost.textContent = '';
        poster.removeAttribute('aria-label');
        spin();
        return;
      }
      const words = hit.words.map((w) => w.word).join(' ');
      poster.setAttribute('aria-label', `${words}, ${hit.price} XLM, ${hit.address}. Grab it.`);
      const b = document.createElement('b');
      b.textContent = hit.price;
      cost.replaceChildren(b, ' XLM');
      const mask = litMask(hit);
      clearInterval(timer);
      if (ctx.reduced) { paint(hit.address, mask, LEN); return; }
      // lock two characters a frame from the left
      let n = 0;
      timer = setInterval(() => {
        n = Math.min(LEN, n + 2);
        paint(hit.address, mask, n);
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

    // no grinder, no find: the painter stands alone
    down() {
      clearInterval(timer);
      if (poster) poster.hidden = true;
    },

    stop() { clearInterval(timer); },
  };
}

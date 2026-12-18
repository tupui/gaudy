// A campaign token drawn on a canvas, as the module's `drawToken` lays it
// out: the background, then the layers bottom first, the word's patch where
// the draw puts it. The files come from the campaign's folder, served under
// ./campaign/.

const images = new Map();

function image(path) {
  if (!images.has(path)) {
    images.set(path, new Promise((resolve, reject) => {
      const i = new Image();
      i.decoding = 'async';
      i.onload = () => resolve(i);
      i.onerror = () => { images.delete(path); reject(new Error(`no ${path}`)); };
      i.src = `./campaign/${path}`;
    }));
  }
  return images.get(path);
}

/** The word on its patch, at `[x, y, rotation]` on a 1000-wide frame, stitched in `thread`. */
function patch(x, word, [px, py, rot], scale, { cloth, thread }) {
  const q = Math.min(31, 230 / word.length);
  const wd = word.length * q + 30;
  x.save();
  x.scale(scale, scale);
  x.translate(px, py);
  x.rotate((rot * Math.PI) / 180);
  x.fillStyle = cloth;
  x.strokeStyle = cloth;
  x.lineWidth = 10;
  x.lineJoin = 'round';
  x.beginPath();
  x.rect(-wd / 2, -27, wd, 54);
  x.stroke();
  x.fill();
  x.strokeStyle = thread;
  x.lineWidth = 3;
  x.setLineDash([8, 5]);
  x.strokeRect(-wd / 2 + 7, -20, wd - 14, 40);
  x.fillStyle = thread;
  x.font = `${q * 1.1}px "Rubik Mono One", "Arial Black", sans-serif`;
  x.textAlign = 'center';
  x.textBaseline = 'middle';
  x.fillText(word, 0, 2, wd - 30);
  x.restore();
}

/**
 * Paints `drawn` (from `drawToken`) with `word` on its patch into `canvas`.
 * Resolves once painted; a newer paint of the same canvas wins.
 */
export async function paintToken(canvas, drawn, { word, tier, at, bare = false }) {
  const run = (canvas.dataset.run = String(Number(canvas.dataset.run ?? 0) + 1));
  const files = await Promise.all(drawn.layers.map((p) => (p === null ? null : image(p))));
  if (canvas.dataset.run !== run) return;
  const n = canvas.width;
  const x = canvas.getContext('2d');
  // The patch's colours are the theme's: its cloth, and a thread per tier.
  const css = getComputedStyle(canvas);
  const colours = { cloth: css.getPropertyValue('--void').trim(), thread: css.getPropertyValue(`--patch-${tier}`).trim() };
  // bare: the member alone, on whatever is behind the canvas
  x.clearRect(0, 0, n, n);
  if (!bare) {
    x.fillStyle = drawn.background;
    x.fillRect(0, 0, n, n);
  }
  for (const f of files) {
    if (f) x.drawImage(f, 0, 0, n, n);
    else patch(x, word, at, n / 1000, colours);
  }
}

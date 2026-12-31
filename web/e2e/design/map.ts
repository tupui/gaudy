// The map of the flows, the canvas's first board: what leads where, each step
// named as its boards are. Boxes and arrows are separate elements, so that
// each can be moved on the canvas.

const [W, H, GAP] = [224, 116, 136];
const TOP = [264, 484, 704];
const LANE = 216;
const at = (col: number, row: number) => ({ x: 64 + col * (W + GAP), y: TOP[row]! });

type Box = { col: number; row: number; title: string; text: string; tone?: string };
const BOXES: Record<string, Box> = {
  splash: { col: 0, row: 0, title: 'SPLASH', text: 'Every load. The painter, one member of each crew, one live find.' },
  over: { col: 0, row: 1, title: 'DROP OVER', text: 'The splash once every NFT is out. No hunt.' },
  feed: { col: 1, row: 0, title: 'FEED', text: 'One find a second or so. Space pauses it.' },
  gallery: { col: 1, row: 2, title: 'GALLERY', text: 'Every NFT that is out, by crew and level.' },
  hunt: { col: 2, row: 0, title: 'HUNT', text: 'Where the word goes, with its time and price.' },
  sold: { col: 2, row: 1, title: 'WORD TAKEN', text: 'Each word sells once. The hunt stops.' },
  one: { col: 2, row: 2, title: 'ONE NFT', text: 'Public facts. Copy, Watch, Share.' },
  finds: { col: 3, row: 0, title: 'FINDS', text: 'Up to 20, each with its NFT and its price.' },
  card: { col: 4, row: 0, title: 'CARD', text: 'What it is, its NFT, the price. No wallet yet.' },
  help: { col: 4, row: 2, title: 'HELP', text: 'From ? on any screen. Closes back onto it.' },
  wallet: { col: 5, row: 0, title: 'CONNECTED', text: 'How many NFTs are left, and the consent.' },
  name: { col: 6, row: 0, title: 'NAME', text: 'The wallet signs the name of a G. It is free.' },
  ready: { col: 7, row: 0, title: 'READY TO PAY', text: 'One press, one wallet window, one payment.', tone: 'acid' },
  stop: { col: 7, row: 1, title: 'STOPPED', text: 'From the box on: a stamp, why, whether money moved.', tone: 'hazard' },
  own: { col: 8, row: 0, title: 'YOURS CARD', text: 'The address, its NFT and name, once delivered.' },
  list: { col: 8, row: 2, title: 'YOURS', text: 'From the nav: what the wallet bought in the last year.' },
  use: { col: 9, row: 0, title: 'USE IT', text: 'A transaction in Stratum, watch in Skychart, a receipt. A C: its deploy command.' },
};

export function map(commit: string, colours: Record<string, string>) {
  const w = 64 * 2 + 10 * W + 9 * GAP;
  const h = TOP[2]! + H + 64;
  const { bone, ash, sludge, line, void: ground } = colours;
  const out: string[] = [];
  let heads = 0;

  /** A straight segment from (x1, y1) to (x2, y2), with a head at its end if it is `named`. */
  function segment(x1: number, y1: number, x2: number, y2: number, named?: string) {
    const flat = y1 === y2;
    const n = Math.abs(flat ? x2 - x1 : y2 - y1);
    const back = flat ? x2 < x1 : y2 < y1;
    const stop = named ? 4 : 0;
    const [a, b] = back ? [n, stop] : [0, n - stop];
    const [bw, bh] = flat ? [n, 8] : [8, n];
    const id = `dc-arrow-head-filled-${++heads}`;
    const head = named ? `<defs><marker id="${id}" orient="auto" markerWidth="5" markerHeight="5" refX="2" refY="2" overflow="visible"><path d="M0 0 L4 2 L0 4 Z" fill="${ash}" stroke="none" style="stroke: none; fill: ${ash}; fill: context-stroke"/></marker></defs>` : '';
    out.push(`<svg ${named ? `role="img" aria-label="${named}"` : 'aria-hidden="true"'} width="${bw}" height="${bh}" viewBox="0 0 ${bw} ${bh}" preserveAspectRatio="none" style="position: absolute; left: ${Math.min(x1, x2) - (flat ? 0 : 4)}px; top: ${Math.min(y1, y2) - (flat ? 4 : 0)}px; width: ${bw}px; height: ${bh}px; overflow: visible; fill: none; stroke: ${ash}; stroke-width: 2; stroke-linecap: round; stroke-linejoin: round">${head}<path d="${flat ? `M ${a} 4 L ${b} 4` : `M 4 ${a} L 4 ${b}`}"${named ? ` marker-end="url(#${id})"` : ''}></path></svg>`);
  }
  const labels: string[] = [];
  function label(text: string, x: number, y: number, centred = true) {
    const width = Math.ceil(text.length * 7.7) + 8;
    labels.push(`<div style="position: absolute; left: ${Math.round(centred ? x - width / 2 : x)}px; top: ${y}px; width: ${width}px; text-align: ${centred ? 'center' : 'left'}; font-size: 14px; line-height: 16px; white-space: nowrap">${text}</div>`);
  }
  const box = (name: string) => {
    const b = BOXES[name]!;
    const { x, y } = at(b.col, b.row);
    return { ...b, x, y, cx: x + W / 2, cy: y + H / 2, right: x + W, bottom: y + H };
  };

  const across = (from: string, to: string, text: string) => {
    const [a, b] = [box(from), box(to)];
    segment(a.right, a.cy, b.x - 1, b.cy, `From ${a.title} to ${b.title}: ${text}`);
    label(text, (a.right + b.x) / 2, a.cy - 28);
  };
  const down = (from: string, to: string, text: string) => {
    const [a, b] = [box(from), box(to)];
    const up = a.y > b.y;
    segment(a.cx, up ? a.y : a.bottom, a.cx, up ? b.bottom + 1 : b.y - 1, `From ${a.title} to ${b.title}: ${text}`);
    label(text, a.cx + 12, (up ? a.y + b.bottom : a.bottom + b.y) / 2 - 8, false);
  };
  /** Over the top, by the lane. */
  const over = (from: string, to: string, text: string) => {
    const [a, b] = [box(from), box(to)];
    segment(a.cx, a.y, a.cx, LANE);
    segment(a.cx, LANE, b.cx, LANE);
    segment(b.cx, LANE, b.cx, b.y - 1, `From ${a.title} to ${b.title}: ${text}`);
    label(text, (a.cx + b.cx) / 2, LANE - 28);
  };

  across('splash', 'feed', 'ENTER');
  across('feed', 'hunt', 'type a word');
  across('hunt', 'finds', 'pick a place');
  across('finds', 'card', 'GRAB');
  across('card', 'wallet', 'CONNECT');
  across('wallet', 'name', 'tick the box');
  across('name', 'ready', 'SIGN THE NAME');
  across('ready', 'own', 'BUY NOW');
  across('own', 'use', 'any time');
  across('gallery', 'one', 'tap one');
  over('feed', 'card', 'tap a row');
  over('wallet', 'ready', 'a C, or no name to sign');
  down('splash', 'over', 'last NFT out');
  down('feed', 'gallery', 'the nav');
  down('hunt', 'sold', 'already sold');
  down('ready', 'stop', 'anything fails');
  down('list', 'own', 'tap one');
  // From the end of the drop to the gallery, and from a stopped sale back to its card.
  const [end, gallery, stop, wallet] = [box('over'), box('gallery'), box('stop'), box('wallet')];
  segment(end.cx, end.bottom, end.cx, gallery.cy);
  segment(end.cx, gallery.cy, gallery.x - 1, gallery.cy, 'From DROP OVER to GALLERY');
  label('GALLERY', (end.cx + gallery.x) / 2, gallery.cy - 28);
  segment(stop.x, stop.cy, wallet.cx, stop.cy);
  segment(wallet.cx, stop.cy, wallet.cx, wallet.bottom + 1, 'From STOPPED back to CONNECTED: TRY AGAIN');
  label('TRY AGAIN, where it can work', (stop.x + wallet.cx) / 2, stop.cy - 28);

  const boxes = Object.keys(BOXES).map((name) => {
    const b = box(name);
    return `<div style="position: absolute; left: ${b.x}px; top: ${b.y}px; width: ${W}px; height: ${H}px; box-sizing: border-box; padding: 12px 16px; display: flex; align-items: center; background: ${sludge}; border: 2px solid ${b.tone ? colours[b.tone] : line}"><span><b style="font: 400 15px/1.3 'Rubik Mono One', sans-serif">${b.title}</b><br>${b.text}</span></div>`;
  });
  return {
    w,
    h,
    body: `<div style="position: relative; width: ${w}px; height: ${h}px; background: ${ground}; color: ${bone}; font: 400 15px/1.3 'Anonymous Pro', monospace">
${out.join('\n')}
<h1 style="position: absolute; left: 64px; top: 56px; margin: 0; font: 400 40px/1 'Rubik Mono One', sans-serif">GAUDY DESIGN</h1>
<div style="position: absolute; left: 64px; top: 112px; font-size: 20px">The flows of gaudy.dev, then each one's screens in the rows below. Drawn from commit ${commit}.</div>
${boxes.join('\n')}
${labels.join('\n')}
</div>`,
  };
}

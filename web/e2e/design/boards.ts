// Writes the design canvas's boards (AGENTS.md, Design) into
// design-out/project/: a picture's board for each screen capture.ts took and
// uploads.json names, the map of the flows, every way a sale stops and the
// look, the last two read from the page's own source. Then the index: a board
// or a title already on the canvas stays where it is.
//
//   bun design/boards.ts <the canvas's canvas.json> <commit>

import { existsSync, mkdirSync, readFileSync, writeFileSync } from 'node:fs';

import { map } from './map';
import { ROWS } from './screens';

const [indexPath, commit] = process.argv.slice(2);
if (!indexPath || !commit) throw new Error('bun design/boards.ts <canvas.json> <commit>');
const OUT = 'design-out/project';
const read = (path: string) => readFileSync(path, 'utf8');
/** Each picture's url on the canvas, by board; and the fonts', by file. */
const uploads: Record<string, string> = JSON.parse(read('design-out/uploads.json'));
const fonts: Record<string, string> = JSON.parse(read('design/fonts.json'));
const css = read('../theme.css');

const colours = Object.fromEntries([...css.match(/^:root \{[^]*?^\}/m)![0].matchAll(/--([\w-]+):\s*(#[0-9A-Fa-f]{6})/g)].map((m) => [m[1]!, m[2]!]));
const { void: ground, bone, ash, rot, acid } = colours;

const faces = Object.entries(fonts)
  .map(([file, url]) => `@font-face{font-family:'${file.startsWith('rubik') ? 'Rubik Mono One' : 'Anonymous Pro'}';font-weight:${file.match(/\d+/)![0]};src:url(${url}) format('woff2')}`)
  .join('\n');

function board(name: string, title: string, w: number, h: number, body: string, drawn = true) {
  writeFileSync(`${OUT}/${name}.dc.html`, `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<title>${title}</title>
<script src="./support.js"></script>
</head>
<body>
<x-dc>
<helmet>
<style>
${drawn ? `${faces}\n` : ''}body{margin:0;background:${ground}}
</style>
</helmet>
${body}
</x-dc>
<script type="text/x-dc" data-dc-script data-props='{"$preview":{"width":${w},"height":${h}}}'>
class Component extends DCLogic {
  renderVals() { return {}; }
}
</script>
</body>
</html>
`);
  return { w, h, title };
}

const page = (w: number, h: number, title: string, body: string) =>
  `<div style="width: ${w}px; height: ${h}px; box-sizing: border-box; padding: 64px; background: ${ground}; color: ${bone}; font: 400 18px/1.4 'Anonymous Pro', monospace">
<h1 style="margin: 0 0 40px; font: 400 40px/1 'Rubik Mono One', sans-serif">${title}</h1>
${body}
</div>`;

/** Every stamp, its sentence and its button, from app.js. */
function stops() {
  const source = read('../app.js').match(/^const LOSSES = (\{[^]*?^\});/m)![1]!;
  const losses: Record<string, [string, string, string | null]> = new Function(`return ${source}`)();
  losses.lowfunds![1] = 'This takes [price and deposit] XLM. Your wallet can spend [balance]. Nothing moved.';
  losses.error![1] += ' The reason follows, as the wallet, the server or the network gave it.';
  losses.sealed![1] += ' The address to write to follows.';
  // Two causes may read the same on the page: one row says both.
  const said = new Map(Object.values(losses).map((loss) => [loss.join('|'), loss]));
  const rows = [...said.values()].map(([stamp, why, retry]) =>
    `<div style="display: grid; grid-template-columns: 220px minmax(0, 1fr) 140px; gap: 24px; padding: 14px 0; border-top: 2px solid ${rot}"><b style="color: ${colours.hazard}; font: 400 20px/1.3 'Rubik Mono One', sans-serif">${stamp}</b><span>${why}</span><b>${retry ?? 'FEED only'}</b></div>`);
  const h = 168 + rows.length * 72;
  return board('Stops', 'Every way a sale stops', 1280, h, page(1280, h, 'WHEN A SALE STOPS', rows.join('\n')));
}

function look() {
  const uses: Record<string, string> = {
    void: 'The page', sludge: 'Fields', rot: 'Dividers, disabled buttons', ash: 'Secondary text', bone: 'Text, borders of buttons',
    acid: 'The word, the action that spends money, what is on', hazard: 'Loss, danger, testnet', line: 'Borders of controls', lore: 'The NFT on a card',
    'patch-plain': 'Patch of a plain word', 'patch-cool': 'Patch of a cool word', 'patch-legendary': 'Patch of a legendary word',
  };
  const swatches = Object.entries(colours).map(([name, hex]) =>
    `<div><div style="height: 88px; background: ${hex}; border: 2px solid ${colours.line}"></div><p style="margin: 8px 0 0"><b>${name}</b> ${hex.toUpperCase()}<br><span style="color: ${ash}">${uses[name] ?? ''}</span></p></div>`);
  const button = (label: string, style: string) => `<div style="height: 64px; box-sizing: border-box; padding: 20px 28px 0; border: 2px solid ${bone}; font: 400 20px/1 'Rubik Mono One', sans-serif; ${style}">${label}</div>`;
  return board('Look', 'The look', 1280, 1140, page(1280, 1140, 'THE LOOK', `<div style="display: grid; grid-template-columns: repeat(4, minmax(0, 1fr)); gap: 24px">
${swatches.join('\n')}
</div>
<p style="margin: 48px 0 8px; font: 400 56px/1 'Rubik Mono One', sans-serif">G<span style="color: ${acid}">MOLTEN</span></p>
<p style="margin: 0 0 32px; color: ${ash}">Rubik Mono One shouts: the mark, buttons, titles, stamps, a card's address.</p>
<p style="margin: 0 0 8px; font-size: 24px">GAXPWQH7AFLS4O6T<b style="color: ${acid}">COPIUM</b>GAEEBHX4DZBPIHX4FMPIUOY3RDODHY6QRZ</p>
<p style="margin: 0 0 40px; color: ${ash}">Anonymous Pro reads: the feed at 24 px, everything small.</p>
<div style="display: flex; gap: 24px">
${button('BUY NOW', `background: ${acid}; border-color: ${acid}; color: ${ground}`)}
${button('NEW TX', `background: transparent; color: ${bone}`)}
</div>`));
}

mkdirSync(OUT, { recursive: true });
const index = JSON.parse(read(indexPath));
index.title = 'Gaudy design';
const GAP = 80;
let y = 0;
type Size = { w: number; h: number; title: string };
function place(name: string, size: Size, x: number) {
  const file = `${name}.dc.html`;
  index.boards[file] = { x, y, ...index.boards[file], ...size };
  if (!index.order.includes(file)) index.order.push(file);
}

const drawing = map(commit, colours);
place('Main', board('Main', 'Map', drawing.w, drawing.h, drawing.body), 0);
place('Look', look(), drawing.w + GAP);
y += drawing.h + 520;
for (const row of ROWS) {
  let x = 0;
  let tallest = 0;
  for (const { name, title } of row.boards) {
    let size: Size;
    if (name === 'Stops') size = stops();
    else {
      const url = uploads[name];
      const shot = `design-out/shots/${name}.png`;
      if (!url || !existsSync(shot)) {
        // Not taken this time: the canvas keeps its board.
        size = index.boards[`${name}.dc.html`];
        if (!size) throw new Error(`${name} is on no canvas yet, and has no picture or upload`);
        x += size.w + GAP;
        tallest = Math.max(tallest, size.h);
        continue;
      }
      const png = readFileSync(shot);
      const [w, h] = [png.readUInt32BE(16) / 2, png.readUInt32BE(20) / 2];
      size = board(name, title, w, h, `<div style="width: ${w}px; height: ${h}px; background: ${ground}"><img src="${url}" alt="${title}" style="display: block; width: ${w}px; height: ${h}px"></div>`, false);
    }
    place(name, size, x);
    x += size.w + GAP;
    tallest = Math.max(tallest, size.h);
  }
  index.notes[row.id] ??= { kind: 'title1', x: 0, y: y - 260, maxW: Math.max(x - GAP, 1280), text: row.title };
  y += tallest + 520;
}
writeFileSync(`${OUT}/canvas.json`, `${JSON.stringify(index, null, 1)}\n`);

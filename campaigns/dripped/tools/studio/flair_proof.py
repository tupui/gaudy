# /// script
# dependencies = ["numpy", "pillow", "playwright"]
# ///
"""Proof sheets of the eyes and horn decorations on all five skins.

    uv run flair_proof.py OUT.png SIZE [eyes,..] [horns,..] [level] [mode]

mode:
  eyes      (default) rows are eye options, columns the five skins, horn
            decorations dealt round the cells, at `level`
  horns     rows are horn decorations, eyes dealt round
  zoom      the eyes at SIZE, cropped, on skins 0..4; hzoom the near horn
  sheet-eyes / sheet-horns
            the final sheet: every option on every skin at Clean, then one
            row at Soaked and one at Molten (options dealt round)
  hats      every eye option under the felt hat and the headlamp
  edges     no picture: each option's alpha nearest the top, left and right
            edges of the 900 px render, at every level
"""
import io
import sys

import numpy as np
from PIL import Image, ImageDraw
from playwright.sync_api import sync_playwright

import flair
import hut
import hut_rig as R

BG = ['#e9a13b', '#8fb3ad', '#cdb88a', '#b4553d', '#a9bccb', '#e3a7a0']
WEAR = ['jumper', 'puffer', 'rope', 'hoodie2', 'jumper2']
LEVEL = ['Clean', 'Splashed', 'Dripping', 'Soaked', 'Molten']

out = sys.argv[1]
size = int(sys.argv[2]) if len(sys.argv) > 2 else 240
eyes = sys.argv[3].split(',') if len(sys.argv) > 3 and sys.argv[3] else list(flair.EYES)
horns = sys.argv[4].split(',') if len(sys.argv) > 4 and sys.argv[4] else list(flair.HORNS) or [None]
horns = [None if h == 'none' else h for h in horns]
level = int(sys.argv[5]) if len(sys.argv) > 5 and sys.argv[5] else 0
mode = sys.argv[6] if len(sys.argv) > 6 else 'eyes'


def draw(e, h, k, lv, hat=None):
    c = R.member(R.Rig(31 + k), face=None, wear=WEAR[k], level=lv, i=k, **R.SKINS[k])
    if e:
        flair.eyes(c, e, lv)
    if h:
        flair.horn(c, h, lv)
    if hat:
        hut.HATS[hat](c, c.r)
    return c


def svg(c, px, bg):
    s = c.svg(px)
    return s.replace('<defs>', f'<defs></defs><rect width="1000" height="1000" fill="{bg}"/><defs>', 1) if bg else s


def shoot(cells, px, clip=None, alpha=False):
    ims = []
    with sync_playwright() as p:
        b = p.chromium.launch(channel='chrome')
        pg = b.new_page(viewport={'width': px, 'height': px})
        for n, s in cells:
            pg.set_content('<style>html,body{margin:0;background:transparent}svg{display:block}</style>' + s)
            im = Image.open(io.BytesIO(pg.screenshot(clip=clip, omit_background=alpha)))
            ims.append((n, im if alpha else im.convert('RGB')))
        b.close()
    return ims


def grid(ims, cols, cw, ch, label=True, title=None):
    rows = (len(ims) + cols - 1) // cols
    top = 30 if title else 0
    W = Image.new('RGB', (cols * (cw + 8), top + rows * (ch + (22 if label else 8))), '#1b1d1a')
    dr = ImageDraw.Draw(W)
    if title:
        dr.text((6, 8), title, fill='#eee')
    for i, (n, im) in enumerate(ims):
        x, y = (i % cols) * (cw + 8), top + (i // cols) * (ch + (22 if label else 8))
        W.paste(im, (x, y))
        if label:
            dr.text((x + 4, y + ch + 5), n, fill='#ddd')
    return W


if mode in ('eyes', 'horns'):
    cells = []
    rows = eyes if mode == 'eyes' else horns
    for i, row in enumerate(rows):
        for k in range(5):
            e = row if mode == 'eyes' else eyes[(i * 5 + k) % len(eyes)]
            h = row if mode == 'horns' else horns[(i * 5 + k) % len(horns)]
            cells.append((f'{e} / {h}', svg(draw(e, h, k, level), size, BG[(i + k) % 6])))
    grid(shoot(cells, size), 5, size, size).save(out)
elif mode in ('zoom', 'hzoom'):
    # the eyes and the near horn, from the 1000 frame scaled by FIT
    def px(v, axis):
        return (500 + (v - 500) * R.FIT) * size / 1000 if axis == 0 else (1000 - (1000 - v) * R.FIT) * size / 1000
    x0, y0, x1, y1 = (px(280, 0), px(300, 1), px(700, 0), px(560, 1)) if mode == 'zoom' else (px(560, 0), px(-60, 1), px(990, 0), px(320, 1))
    clip = dict(x=x0, y=y0, width=x1 - x0, height=y1 - y0)
    cells = []
    for i, e in enumerate(eyes):
        for k in range(5):
            h = horns[(i * 5 + k) % len(horns)]
            cells.append((f'{e} / {h} / {k}', svg(draw(e, h, k, level), size, BG[(i + k) % 6])))
    ims = shoot(cells, size, clip)
    grid(ims, 5, ims[0][1].width, ims[0][1].height).save(out)
elif mode == 'hats':
    cells = []
    for i, e in enumerate(eyes):
        for k, hat in enumerate(['felt', 'headlamp', 'felt', 'headlamp', 'goggles']):
            if hat == 'goggles':
                hat = None
            cells.append((f'{e} / {hat}', svg(draw(e, horns[i % len(horns)], k, level, hat), size, BG[(i + k) % 6])))
    grid(shoot(cells, size), 5, size, size).save(out)
elif mode.startswith('sheet'):
    by = mode.split('-')[1]
    rows = eyes if by == 'eyes' else horns
    cells = []
    for i, row in enumerate(rows):
        for k in range(5):
            e = row if by == 'eyes' else eyes[(i * 5 + k) % len(eyes)]
            h = row if by == 'horns' else horns[(i + k) % len(horns)]
            cells.append((f'{row}' if k == 0 else '', svg(draw(e, h, k, 0), size, BG[(i + k) % 6])))
    for lv in (3, 4):
        for k in range(5):
            row = rows[(k + lv) % len(rows)]
            e = row if by == 'eyes' else eyes[(k * 3 + lv) % len(eyes)]
            h = row if by == 'horns' else horns[(k + lv) % len(horns)]
            cells.append((f'{row} @ {LEVEL[lv]}', svg(draw(e, h, k, lv), size, BG[(lv + k) % 6])))
    grid(shoot(cells, size), 5, size, size, title=f'ibex {by}: {", ".join(rows)}').save(out)
elif mode == 'edges':
    cells = []
    for e in eyes:
        for h in horns:
            for lv in range(5):
                cells.append((f'{e} {h} @{lv}', None, e, h, lv))
    # only the flair layer: a member drawn, then everything before the flair cut away
    worst = {}
    docs = []
    for n, _, e, h, lv in cells:
        c = R.member(R.Rig(31), face=None, wear='jumper', level=lv, i=0, **R.SKINS[0])
        cut = len(c.o)
        if e:
            flair.eyes(c, e, lv)
        if h:
            flair.horn(c, h, lv)
        c.o = c.o[cut:]
        docs.append((n, c.svg(900)))
    for n, im in shoot(docs, 900, alpha=True):
        a = np.asarray(im)[:, :, 3]
        ys, xs = np.nonzero(a > 8)
        if len(xs):
            worst[n] = (int(ys.min()), int(xs.min()), int(899 - xs.max()))
    bad = {n: v for n, v in worst.items() if min(v) < 4}
    print('nearest (top, left, right):', min(v[0] for v in worst.values()), min(v[1] for v in worst.values()), min(v[2] for v in worst.values()))
    print('under 4 px:', bad or 'none')
    sys.exit(0)
print(out)

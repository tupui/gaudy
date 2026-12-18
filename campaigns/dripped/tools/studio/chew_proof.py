# /// script
# dependencies = ["numpy", "pillow", "playwright"]
# ///
"""A proof sheet of what the ibex chews, on all five skins.

    uv run tools/studio/chew_proof.py out.png [size] [chews,...] [mode]

mode:
  0..4    rows are chews, columns the five skins, at that level
  levels  rows are chews, columns the levels 0..4 (skins dealt round)
  zoom    the mouth at 4x: each chew on skin 0 and skin 1, cropped
  sheet   the 240 px sheet: every chew on every skin, then each at Molten
  LIP=1 in the environment draws the lip change proposed for hut_rig.head
  over each member: a scratch prototype only, never for the sheet.
  edges   no picture: each chew's distance to the top, left and right edges
          of the 900 px render, on every skin and level
"""
import io
import os
import sys

from PIL import Image, ImageDraw
from playwright.sync_api import sync_playwright

import chew
import hut_rig as R
import pen

# the Rig takes pen.py's calls; the acid's cast shadow needs its clip group
if not hasattr(R.Rig, 'clip'):
    R.Rig.clip = pen.Doc.clip

BG = ['#a9bccb', '#e3a7a0', '#cdb88a', '#c96f3d', '#8fb3ad', '#d8cfbd']
WEAR = ['jumper', 'puffer', 'rope', 'hoodie2', 'jumper2']
LEVEL = ['Clean', 'Splashed', 'Dripping', 'Soaked', 'Molten']

out = sys.argv[1]
size = int(sys.argv[2]) if len(sys.argv) > 2 else 240
chews = sys.argv[3].split(',') if len(sys.argv) > 3 and sys.argv[3] else list(chew.CHEWS)
mode = sys.argv[4] if len(sys.argv) > 4 else '0'


def lip(c, sk, level):
    """The proposed head change at the mouth: the lips' line carried to the
    corner at full weight, and the lower lip's corner rounding under the stem."""
    from ink import shape, stroke
    mz = R.look(sk, level)['muzzle']
    c.o.append(f'<path d="M222 712 L206 718 L201 728 L208 738 L226 744 L238 736 L236 716Z" fill="{mz}"/>')
    stroke(c, [(219, 715), (206, 719), (201, 729), (209, 739), (228, 745), (242, 744)], 12, taper=(1, 1))
    stroke(c, [(212, 705), (240, 704), (272, 703), (300, 704)], 13, taper=(0, 1))


def draw(name, k, level, px, bg=None):
    sk = dict(R.SKINS[k], chew=None if name == 'none' else name)
    c = R.member(R.Rig(31 + k), face='deadpan', wear=WEAR[k], level=level, i=k, **sk)
    if os.environ.get('LIP'):
        lip(c, dict(sk, i=k), level)
    s = c.svg(px)
    if bg:
        s = s.replace('<defs>', f'<defs></defs><rect width="1000" height="1000" fill="{bg}"/><defs>', 1)
    return s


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


def grid(ims, cols, cw, ch, path):
    rows = (len(ims) + cols - 1) // cols
    W = Image.new('RGB', (cols * (cw + 8), rows * (ch + 22)), '#1b1d1a')
    dr = ImageDraw.Draw(W)
    for i, (n, im) in enumerate(ims):
        x, y = (i % cols) * (cw + 8), (i // cols) * (ch + 22)
        W.paste(im, (x, y))
        dr.text((x + 4, y + ch + 5), n, fill='#ddd')
    W.save(path)
    print(path)


if mode == 'edges':
    cells = [(f'{n} k{k} L{lv}', draw(n, k, lv, 900)) for n in chews for k in range(5) for lv in (0, 2, 3, 4)]
    worst = {}
    for n, im in shoot(cells, 900, alpha=True):
        a = im.getchannel('A').point(lambda v: 255 if v > 8 else 0)
        bb = a.getbbox()
        key = n.split()[0]
        m = (bb[1], bb[0], 900 - bb[2])
        worst[key] = tuple(min(x, y) for x, y in zip(worst.get(key, m), m))
    for k, (t, l, r) in worst.items():
        print(f'{k:12s} top {t:4d}  left {l:4d}  right {r:4d}' + ('   << TOO CLOSE' if min(t, l, r) < 4 else ''))
elif mode == 'zoom':
    # the mouth at 4x: in the 900 render it sits near (231, 670); a 300 px
    # window around it, drawn at 4x
    z = 4
    px = 900 * z
    clip = dict(x=40 * z, y=520 * z, width=300 * z, height=225 * z)
    cells = [(f'{n} / {k} / {LEVEL[lv]}', draw(n, k, lv, px, BG[k])) for n in chews for k, lv in ((0, 0), (1, 3), (2, 4))]
    ims = [(n, im.resize((600, 450), Image.LANCZOS)) for n, im in shoot(cells, px, clip)]
    grid(ims, 3, 600, 450, out)
elif mode == 'levels':
    cells = [(f'{n} / {LEVEL[lv]}', draw(n, (i + lv) % 5, lv, size, BG[(i + lv) % 6])) for i, n in enumerate(chews) for lv in range(5)]
    grid(shoot(cells, size), 5, size, size, out)
elif mode == 'sheet':
    cells = [(f'{n} / skin {k}', draw(n, k, 0, size, BG[(i + k) % 6])) for i, n in enumerate(chews) for k in range(5)]
    cells += [(f'{n} / Molten', draw(n, i % 5, 4, size, BG[i % 6])) for i, n in enumerate(chews)]
    cols = 5
    ims = shoot(cells, size)
    clean, molten = ims[:len(chews) * 5], ims[len(chews) * 5:]
    # Molten on rows of its own, five to a row
    mrows = (len(molten) + 4) // 5
    rows = len(chews) + mrows
    W = Image.new('RGB', (5 * (size + 8), rows * (size + 22) + 30), '#1b1d1a')
    dr = ImageDraw.Draw(W)
    for i, (n, im) in enumerate(clean):
        x, y = (i % 5) * (size + 8), (i // 5) * (size + 22)
        W.paste(im, (x, y))
        dr.text((x + 4, y + size + 5), n, fill='#ddd')
    y = len(chews) * (size + 22) + 30
    dr.text((4, y - 22), 'Molten (level 4)', fill='#ffb070')
    for i, (n, im) in enumerate(molten):
        x, yy = (i % 5) * (size + 8), y + (i // 5) * (size + 22)
        W.paste(im, (x, yy))
        dr.text((x + 4, yy + size + 5), n, fill='#ddd')
    W.save(out)
    print(out)
else:
    level = int(mode)
    cells = [(f'{n} / skin {k}', draw(n, k, level, size, BG[(i + k) % 6])) for i, n in enumerate(chews) for k in range(5)]
    grid(shoot(cells, size), 5, size, size, out)

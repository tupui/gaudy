# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "pillow", "playwright"]
# ///
"""Proves art/ whole and draws its contact sheets.

    uv run tools/studio/check.py           # the pixel checks, then the sheets
    uv run tools/studio/check.py --no-sheets

The pixel checks, on every file:
- the same size, RGBA, transparent corners;
- no alpha in a band of BAND px along the top, left and right edges;
- along the bottom, alpha only in the bust (20-outfit);
- the word's patch, at its widest (a word of 8 letters or more), lies wholly
  on every outfit and under nothing drawn after it, at any level.

The sheets are painted by the page's own web/src/campaign/token.js, at the
canvas sizes the page uses (240 for a hunt's find, 600 for the card), on
each level's backgrounds, and bare (the splash) on a dark and a light page.
"""
import json
import math
import os
import sys
import tomllib

import numpy as np
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ART = os.path.normpath(os.path.join(HERE, '..', '..', 'art'))
WEB = os.path.normpath(os.path.join(HERE, '..', '..', '..', '..', 'web'))
ALL = ['ibex', 'anglerfish']
# `check.py ibex` checks and draws one crew; with none named, both.
CREWS = [c for c in sys.argv[1:] if c in ALL] or ALL
LEVELS = ['Clean', 'Splashed', 'Dripping', 'Soaked', 'Molten']
BAND = 4
BUST = {'20-outfit'}


def files(crew):
    root = os.path.join(ART, crew)
    if not os.path.isdir(root):
        return
    for slot in sorted(os.listdir(root)):
        if slot[:2].isdigit():
            for f in sorted(os.listdir(os.path.join(root, slot))):
                if f.endswith('.webp'):
                    stem = f[:-5]
                    opt, _, lv = stem.partition('@')
                    yield slot, opt, int(lv or 0), os.path.join(root, slot, f)


def alpha(path):
    im = Image.open(path)
    assert im.mode == 'RGBA', f'{path}: {im.mode}'
    return np.asarray(im)[:, :, 3], im.size


def edges():
    bad = []
    sizes = set()
    n = 0
    for crew in CREWS:
        for slot, opt, lv, p in files(crew):
            a, size = alpha(p)
            sizes.add(size)
            n += 1
            rel = os.path.relpath(p, ART)
            h, w = a.shape
            for name, band in (('top', a[:BAND]), ('left', a[:, :BAND]), ('right', a[:, w - BAND:])):
                if band.max():
                    bad.append(f'{rel}: alpha {band.max()} on the {name} edge')
            if slot not in BUST and a[h - BAND:].max():
                bad.append(f'{rel}: alpha {a[h - BAND:].max()} on the bottom edge')
            for y, x in ((0, 0), (0, w - 1)):
                if a[y, x]:
                    bad.append(f'{rel}: corner not transparent')
    if len(sizes) != 1:
        bad.append(f'sizes differ: {sizes}')
    return n, sizes, bad


def patch_mask(at, size):
    """The patch at its widest: 260 x 54 units, its 10-unit outline round it."""
    x0, y0, rot = at
    k = size[0] / 1000
    hw, hh = (260 / 2 + 5), (54 / 2 + 5)
    yy, xx = np.mgrid[0:size[1], 0:size[0]] / k
    c, s = math.cos(math.radians(rot)), math.sin(math.radians(rot))
    u = (xx - x0) * c + (yy - y0) * s
    v = -(xx - x0) * s + (yy - y0) * c
    return (np.abs(u) <= hw) & (np.abs(v) <= hh)


def patches():
    bad = []
    for crew in CREWS:
        if not os.path.exists(os.path.join(ART, crew, 'art.toml')):
            continue
        art = tomllib.load(open(os.path.join(ART, crew, 'art.toml'), 'rb'))
        at, order = art['patch']['at'], art['patch']['order']
        size = None
        for slot, opt, lv, p in files(crew):
            a, size = alpha(p)
            m = patch_mask(at, size)
            num = int(slot[:2])
            rel = os.path.relpath(p, ART)
            if slot in BUST:
                if a[m].min() < 255:
                    bad.append(f'{rel}: the patch is not wholly on it ({(a[m] < 255).sum()} px off)')
            elif num > order and a[m].max():
                bad.append(f'{rel}: covers the patch ({(a[m] > 0).sum()} px)')
    return bad


# ---------- the draw, as the module lays it out

def art(crew):
    return tomllib.load(open(os.path.join(ART, crew, 'art.toml'), 'rb'))


def options(crew):
    out = {}
    for slot, opt, lv, p in files(crew):
        out.setdefault(slot, {}).setdefault(opt, []).append((lv, os.path.relpath(p, ART)))
    return out


def lay(crew, level, picks, bg):
    """The layers for one member: slot files in NN order, None where the patch goes."""
    a = art(crew)
    opts = options(crew)
    order = a['patch']['order']
    layers = []
    patched = False
    for slot in sorted(opts):
        num, name = int(slot[:2]), slot[3:]
        if num > order and not patched:
            layers.append(None)
            patched = True
        sl = a.get('slots', {}).get(name, {})
        if level < sl.get('from_level', 0):
            continue
        val = picks.get(name)
        if val is None:
            continue
        files_ = sorted(f for f in opts[slot].get(val, []) if f[0] <= level)
        if not files_:
            raise SystemExit(f'{crew} {slot}: nothing for {val} at level {level}')
        layers.append('art/' + files_[-1][1])
    if not patched:
        layers.append(None)
    return dict(layers=layers, background=bg)


WORDS = ['GM', 'DEGEN', 'MOON', 'GAUDY', 'ACID', 'LAMBO', 'HODLER', 'STELLAR', 'X', 'WAGMI', 'BIGBRAIN', 'MELTDOWN',
         'APEX', 'DRIP', 'GOLDEN', 'NIGHTOWL', 'ZEN', 'COPIUM', 'SOAKED', 'FROG', 'ALPINE', 'LUMEN', 'HUT', 'GRAIL']


def members(crew, level, n=24):
    a = art(crew)
    opts = options(crew)
    skins = a['traits']['skin']['options']
    cfg = a.get('slots', {})

    def may(slot, names, tier):
        # what the draw may deal here, as folder.rs's drawable(): a weight
        # above zero, and the option's needs met by the level and the tier
        sl = cfg.get(slot[3:], {})
        w, needs = sl.get('weights', {}), sl.get('needs', {})
        return sorted(o for o in names if w.get(o, 1) > 0
                      and needs.get(o, {}).get('level', 0) <= level and needs.get(o, {}).get('tier', 0) <= tier)

    hat_slot = next((s for s in opts if s.endswith('headwear')), None)
    splat_slot = next((s for s in opts if s.endswith('splat')), None)
    bgs = a['background']
    bg = bgs[str(max(int(k) for k in bgs if int(k) <= level))]
    out = []
    for i in range(n):
        tier = i % 3  # plain, cool, legendary, as the patch's thread below
        outfit = may('20-outfit', opts['20-outfit'], tier)
        hats = (may(hat_slot, opts[hat_slot], tier) if hat_slot else []) + [None]
        skin = skins[i % len(skins)]
        o = outfit[(i // len(skins) + i) % len(outfit)]
        h = hats[(i * 3 + i // 4) % len(hats)]
        sp = may(splat_slot, opts[splat_slot], tier) if splat_slot else []
        picks = dict(back=skin, neck=skin, head=skin, outfit=o, collar=o, splat=sp[(i + i // 3) % len(sp)] if sp else None, headwear=h)
        # every other slot (eyes, chew, horn) dealt round, 'none' among its options
        extra = []
        for j, slot in enumerate(sorted(opts)):
            name = slot[3:]
            if name in picks or not opts[slot]:
                continue
            ch = may(slot, opts[slot], tier) + ([None] if cfg.get(name, {}).get('none') else [])
            if not ch:
                continue
            picks[name] = ch[(i * (2 + j) + i // 5 + j) % len(ch)]
            extra.append(picks[name] or '-')
        m = lay(crew, level, picks, bg[i % len(bg)])
        m['picks'] = picks
        m.update(word=WORDS[(i * 7 + level) % len(WORDS)], tier=['plain', 'cool', 'legendary'][tier],
                 at=a['patch']['at'], label=' '.join([skin, o, h or '-'] + extra))
        out.append(m)
    return out


PAGE = '''<!doctype html><html><head><style>
@font-face{font-family:"Rubik Mono One";src:url(/font.woff2) format("woff2")}
:root{--void:#050604;--patch-plain:#c6ff1a;--patch-cool:#d8dde6;--patch-legendary:#ffc83d}
body{margin:0;background:#1b1d18;color:#d8dccb;font:13px/1.3 ui-monospace,Menlo,monospace}
h1{font:400 18px/1 "Rubik Mono One";margin:14px 16px;color:#c6ff1a}
.g{display:grid;gap:10px;padding:0 16px 16px}
figure{margin:0}figcaption{padding-top:3px;opacity:.75}
canvas{display:block}
.dark{background:#050604}.light{background:#eef3e2}
</style></head><body><h1 id="t"></h1><div class="g" id="g"></div>
<script type="module">
import { paintToken } from '/token.js';
window.paint = async (title, cols, size, items) => {
  document.getElementById('t').textContent = title;
  const g = document.getElementById('g');
  g.innerHTML = '';
  g.style.gridTemplateColumns = `repeat(${cols}, ${size}px)`;
  await document.fonts.load('31px "Rubik Mono One"');
  await Promise.all(items.map((m) => {
    const f = document.createElement('figure');
    if (m.page) f.className = m.page;
    const c = document.createElement('canvas');
    c.width = c.height = size;
    f.append(c);
    const cap = document.createElement('figcaption');
    cap.textContent = m.label;
    f.append(cap);
    g.append(f);
    return paintToken(c, m, { word: m.word, tier: m.tier, at: m.at, bare: !!m.bare });
  }));
};
</script></body></html>'''


def sheets():
    from playwright.sync_api import sync_playwright
    out = os.path.join(HERE, 'sheets')
    os.makedirs(out, exist_ok=True)
    token = open(os.path.join(WEB, 'src', 'campaign', 'token.js'), 'rb').read()
    font = open(os.path.join(WEB, 'assets', 'fonts', 'rubik-mono-one-400.woff2'), 'rb').read()

    def route(r):
        u = r.request.url.split('studio.test', 1)[1]
        if u == '/':
            return r.fulfill(body=PAGE, content_type='text/html')
        if u == '/token.js':
            return r.fulfill(body=token, content_type='text/javascript')
        if u == '/font.woff2':
            return r.fulfill(body=font, content_type='font/woff2')
        if u.startswith('/campaign/art/'):
            return r.fulfill(path=os.path.join(ART, u[len('/campaign/art/'):]), content_type='image/webp')
        return r.fulfill(status=404)

    made = []
    with sync_playwright() as p:
        b = p.chromium.launch(channel=os.environ.get('BROWSER_CHANNEL', 'chrome'))
        pg = b.new_page(viewport={'width': 1600, 'height': 900})
        pg.route('http://studio.test/**', route)
        pg.goto('http://studio.test/')

        def shoot(name, title, cols, size, items):
            pg.evaluate('([t,c,s,i]) => window.paint(t,c,s,i)', [title, cols, size, items])
            pg.wait_for_timeout(50)
            path = os.path.join(out, name)
            pg.screenshot(path=path, full_page=True)
            made.append(path)

        for crew in CREWS:
            if not os.path.isdir(os.path.join(ART, crew)) or not any(True for _ in files(crew)):
                continue
            for level in range(5):
                ms = members(crew, level)
                shoot(f'{crew}-{level}-{LEVELS[level].lower()}.png', f'{crew} · {LEVELS[level]} · the find, 240 px', 6, 240, ms)
            # wallet thumbnails, 120 px, every level
            thumbs = []
            for lv in range(5):
                for m in members(crew, lv, 8):
                    m = dict(m)
                    m['label'] = LEVELS[lv][:4]
                    thumbs.append(m)
            shoot(f'{crew}-thumbs.png', f'{crew} · wallet thumbnails, 120 px', 8, 120, thumbs)
            # the card, 600 px, one per level
            ms = [members(crew, lv, 6)[lv % 6] for lv in range(5)]
            shoot(f'{crew}-card.png', f'{crew} · the card, 600 px, Clean to Molten', 3, 600, ms[:3])
            shoot(f'{crew}-card-2.png', f'{crew} · the card, 600 px, Clean to Molten', 3, 600, ms[3:])
            # bare, as the splash draws it, on a dark and a light page
            bare = []
            for page in ('dark', 'light'):
                for lv in range(5):
                    # one member through the levels: Clean's draw, laid with each level's files
                    m = dict(members(crew, lv, 1)[0])
                    m.update(lay(crew, lv, members(crew, 0, 1)[0]['picks'], m['background']))
                    m.update(bare=True, page=page, word='GAUDY', tier='legendary', label=f'{LEVELS[lv]}, bare on {page}')
                    bare.append(m)
            shoot(f'{crew}-bare.png', f'{crew} · bare, as the splash draws it', 5, 300, bare)
        b.close()
    return made


def main():
    n, sizes, bad = edges()
    print(f'{n} files, size {sizes}; edge band {BAND} px')
    bad += patches()
    for line in bad:
        print('FAIL', line)
    print('pixel checks:', 'FAIL' if bad else 'pass')
    if '--no-sheets' not in sys.argv:
        for p in sheets():
            print('sheet', os.path.relpath(p, ART))
    return 1 if bad else 0


if __name__ == '__main__':
    sys.exit(main())

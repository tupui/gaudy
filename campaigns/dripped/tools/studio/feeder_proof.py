# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "pillow", "playwright"]
# ///
"""Proofs of the anglerfish straight from the drawing code, without
rendering art/: a grid of members, each its layers stacked on a
background, like the page stacks them (the patch after slot 35).

    uv run tools/studio/feeder_proof.py out.png eyes            # every eye option, levels 0 3 4
    uv run tools/studio/feeder_proof.py out.png eyes stare      # one option, every level
    uv run tools/studio/feeder_proof.py out.png all             # a mixed crowd, every level
    uv run tools/studio/feeder_proof.py out.png --size 240 ...  # tile size (default 300)
    uv run tools/studio/feeder_proof.py --check eyes            # check.py's pixel rules on one slot's layers

A member is the base fish (skin, oilskin, fangs, stare, bulb) with the
option under proof swapped in; skins and backgrounds rotate.
"""
import os
import sys

from playwright.sync_api import sync_playwright

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import angler  # noqa: E402
import feeder_rig as F  # noqa: E402

BG = {0: ['#e9a13b', '#8fb3ad', '#cdb88a', '#e3a7a0', '#a9bccb'],
      1: ['#c6ff1a', '#ff5a1f', '#eef3e2', '#050604', '#ff4f9a'],
      3: ['#ff5a1f', '#eef3e2', '#050604', '#ff4f9a'],
      4: ['#ff5a1f', '#050604', '#eef3e2', '#0b2a3a', '#2b1f3f']}


def bg(level, i):
    b = BG[max(k for k in BG if k <= level)]
    return b[i % len(b)]


def base(slots):
    pick = {}
    for slot, (opts, _) in slots.items():
        pick[slot] = next(iter(opts))
    for slot in ('gear', 'marks', 'headwear', 'murk'):
        pick[slot] = None
    pick['splat'] = 'spray'
    return pick


def member(level, skin, pick):
    docs = []
    patched = False
    for slot in sorted(angler.SLOT_NO, key=angler.SLOT_NO.get):
        if angler.SLOT_NO[slot] > 35 and not patched:
            docs.append(None)
            patched = True
        if slot == 'splat' and level < 1:
            continue
        opt = pick.get(slot) if slot not in ('back', 'head') else skin
        if opt is None or (slot not in ('back', 'head', 'splat') and slot not in SLOTS):
            continue
        if slot in SLOTS:
            levels = SLOTS[slot][1]
            lv = max(v for v in levels if v <= level) if any(v <= level for v in levels) else None
            if lv is None:
                continue
        elif slot == 'back':
            lv = max(v for v in (0, 2, 3, 4) if v <= level)
        else:
            lv = level
        docs.append(angler.make(slot, opt, lv, skin if slot in ('back', 'head') else 0).svg(900))
    return docs


PATCH = '''<div style="position:absolute;left:{x}%;top:{y}%;width:28.9%;height:6%;transform:translate(-50%,-50%) rotate({r}deg);
background:#050604;border:2px solid #000;box-sizing:border-box;outline:1px dashed #c6ff1a;outline-offset:-5px;
font:700 {f}px monospace;color:#c6ff1a;display:flex;align-items:center;justify-content:center">DEGEN</div>'''


def scoped(svg, n):
    """One layer's ids made its own, so the layers inlined on one page never share a clip."""
    import re
    svg = re.sub(r'id="([^"]+)"', lambda m: f'id="L{n}_{m.group(1)}"', svg)
    return re.sub(r'url\(#([^)]+)\)', lambda m: f'url(#L{n}_{m.group(1)})', svg)


def page(items, size):
    at = [300, 946, 4]
    cells = []
    n = 0
    for label, color, docs in items:
        scoped_docs = []
        for x in docs:
            n += 1
            scoped_docs.append(scoped(x, n) if x else x)
        docs = scoped_docs
        inner = ''.join(f'<div style="position:absolute;inset:0">{s}</div>' if s else PATCH.format(x=at[0] / 10, y=at[1] / 10, r=at[2], f=size // 22)
                        for s in docs)
        inner = inner.replace('width="900" height="900"', 'width="100%" height="100%"')
        cells.append(f'<figure style="margin:0"><div style="position:relative;width:{size}px;height:{size}px;background:{color};overflow:hidden">{inner}</div>'
                     f'<figcaption style="font:12px monospace;color:#ddd;padding:2px 0 6px">{label}</figcaption></figure>')
    cols = 5 if size >= 240 else 8
    return (f'<body style="margin:0;background:#1b1d18;padding:10px;display:grid;grid-template-columns:repeat({cols},{size}px);gap:8px;width:max-content">'
            + ''.join(cells) + '</body>')


def check(slot):
    """check.py's pixel rules, on every file one slot would render."""
    import io
    import math

    import numpy as np
    from PIL import Image
    at, order = [300, 946, 4], 35
    k = .9
    yy, xx = np.mgrid[0:900, 0:900] / k
    c_, s_ = math.cos(math.radians(at[2])), math.sin(math.radians(at[2]))
    u = (xx - at[0]) * c_ + (yy - at[1]) * s_
    v = -(xx - at[0]) * s_ + (yy - at[1]) * c_
    patch = (np.abs(u) <= 135) & (np.abs(v) <= 32)
    if slot == 'splat':
        jobs = [(f'{o}@{lv}', angler.make(slot, o, lv).svg(900)) for o in F.SPLATS for lv in range(1, 5)]
    elif slot in ('back', 'head'):
        jobs = [(f'{k}@{lv}', angler.make(slot, None, lv, k).svg(900)) for k in range(5) for lv in range(5)]
    else:
        jobs = [(f'{o}@{lv}', angler.make(slot, o, lv).svg(900)) for o in angler.slots()[slot][0] for lv in angler.slots()[slot][1]]
    bad = []
    with sync_playwright() as p:
        br = p.chromium.launch(channel=os.environ.get('BROWSER_CHANNEL', 'chrome'))
        pg = br.new_page(viewport={'width': 900, 'height': 900})
        for name, svg in jobs:
            pg.set_content('<style>html,body{margin:0;background:transparent}svg{display:block}</style>' + svg)
            a = np.asarray(Image.open(io.BytesIO(pg.screenshot(omit_background=True))).convert('RGBA'))[:, :, 3]
            for edge, band in (('top', a[:4]), ('left', a[:, :4]), ('right', a[:, -4:])):
                if band.max():
                    bad.append(f'{name}: alpha on the {edge} edge')
            if slot != 'outfit' and a[-4:].max():
                bad.append(f'{name}: alpha on the bottom edge')
            if slot == 'outfit' and a[patch].min() < 255:
                bad.append(f'{name}: the patch is not wholly on it ({(a[patch] < 255).sum()} px)')
            if angler.SLOT_NO[slot] > order and a[patch].max():
                bad.append(f'{name}: covers the patch ({(a[patch] > 0).sum()} px)')
        br.close()
    for b in bad:
        print('FAIL', b)
    print(len(jobs), 'files;', 'FAIL' if bad else 'pass')
    return 1 if bad else 0


def main(argv):
    if argv and argv[0] == '--check':
        sys.exit(check(argv[1]))
    size = 300
    if '--size' in argv:
        i = argv.index('--size')
        size = int(argv[i + 1])
        del argv[i:i + 2]
    out, what = argv[0], argv[1:]
    global SLOTS
    SLOTS = angler.slots()
    b = base(SLOTS)
    items = []
    if what and what[0] == 'skins':
        for level in range(5):
            for skin in range(5):
                items.append((f'skin {skin} @{level}', bg(level, skin + level), member(level, skin, b)))
    elif what and what[0] == 'all':
        import random
        r = random.Random(4)
        for level in range(5):
            for i in range(5 if size >= 240 else 8):
                pick = dict(b)
                for slot, (opts, _) in SLOTS.items():
                    ch = list(opts) + ([None] * 2 if slot in ('gear', 'marks', 'headwear', 'murk') else [])
                    pick[slot] = r.choice(ch)
                pick['splat'] = r.choice(list(F.SPLATS))
                skin = (i + level) % 5
                items.append(('%d %s' % (level, ' '.join(str(v) for k, v in pick.items() if v and k in ('eyes', 'mouth', 'lure', 'headwear', 'marks'))),
                              bg(level, i + level), member(level, skin, pick)))
    else:
        slot = what[0]
        opts = [what[1]] if len(what) > 1 else list(SLOTS[slot][0]) if slot in SLOTS else ['x']
        levels = range(5) if len(what) > 1 or slot in ('back', 'head') else sorted(set(SLOTS[slot][1]) | {0, 4}) if slot in SLOTS else range(5)
        i = 0
        for opt in opts:
            for level in levels:
                pick = dict(b)
                if slot in SLOTS:
                    pick[slot] = opt
                skin = i % 5
                items.append((f'{opt} @{level} skin {skin}', bg(level, i), member(level, skin, pick)))
                i += 1
    with sync_playwright() as p:
        br = p.chromium.launch(channel=os.environ.get('BROWSER_CHANNEL', 'chrome'))
        pg = br.new_page(viewport={'width': 1700, 'height': 900})
        pg.set_content(page(items, size))
        pg.screenshot(path=out, full_page=True)
        br.close()
    print(out, len(items), 'members')


if __name__ == '__main__':
    main(sys.argv[1:])

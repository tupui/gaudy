"""The Last Hut, cut into the page's slots (art/ibex/art.toml), drawn by the
original rig (hut_rig.py, tools/hut.py and tools/ink.py) with the eyes and
horn decorations of flair.py and the chews of chew.py.

    10-back      the far horn, by skin
    20-outfit    the jacket or jumper
    30-splat     the acid that missed, from Splashed on
    40-neck      the neck's fur, by skin
    50-collar    the outfit's collar, round the neck
    15-gear      an ice axe, skis or a rope over the shoulder, behind the outfit
    55-chew      what it holds in its mouth, under the head so the lips grip it
    60-head      ears, beard, face, forelock, near horn, and the acid on them
    62-eyes      eyes, lids, brows and bags, over any fur
    63-scars     scratches, cuts and blood from the mountain or a fight
    66-snow      snow on the horn and shoulders, a flurry
    65-horn      a decoration on the near horn
    70-headwear  hats, goggles, a headlamp
"""
import random
from functools import partial

import hut_rig as R  # first: it puts tools/ on the path
import chew as CH
import flair
import grit
import hut
import ibex
import ink
import pen
from ink import INK, curve, d, ell, lighten, shape, stroke

# collars refit so they end above the patch on the right of the chest, and
# the puffer's zip belongs to the jacket, not the collar


def puffer(c, r, col):
    hut.puffer(c, r, col)
    stroke(c, [(556, 920), (548, 980), (552, 1040)], 13, taper=(0, 0))


def puffer_collar(c, r, col):
    lo = lighten(col, -.24)
    shape(c, [(392, 800), (420, 720), (470, 742), (600, 800), (720, 770), (790, 680), (850, 720), (846, 806), (740, 880), (560, 906), (420, 872)], col,
          [([(400, 828), (560, 864), (740, 842), (850, 756), (848, 812), (740, 886), (560, 912), (410, 880)], lo)], 14)
    stroke(c, [(400, 826), (560, 862), (740, 840), (848, 762)], 10, taper=(0, 0))


def hoodie_collar(c, r, col='#4d5a78'):
    shape(c, [(390, 830), (420, 740), (480, 740), (600, 800), (720, 770), (800, 670), (880, 720), (870, 820), (760, 880), (580, 900), (440, 886)], col,
          [([(400, 850), (580, 866), (760, 846), (870, 770), (870, 830), (760, 888), (580, 908), (430, 896)], lighten(col, -.3))], 14)
    for x, l in ((500, 70), (580, 60)):
        stroke(c, [(x, 890), (x + 6, 930), (x - 2, 890 + l)], 15, taper=(0, 0))
        stroke(c, [(x, 892), (x + 6, 930), (x - 2, 888 + l)], 7, taper=(0, 0), col='#f4efe2')


def rope_collar(c, r):
    shape(c, [(400, 800), (430, 742), (540, 800), (560, 900, 1), (480, 960, 1), (400, 890)], '#8f4a3a', [], 13)
    shape(c, [(700, 800), (800, 720), (850, 790), (810, 860, 1), (700, 900, 1), (630, 860)], '#8f4a3a', [], 13)


# the outfits, as hut.py drew them, without the lime puffer the acid would vanish on
OUTFITS = {
    'jumper': (hut.jumper, hut.jumperN),
    'jumper-teal': (partial(hut.jumper, col='#2f4a45', a='#f0e6d0', b='#e2a13b'), hut.jumperN),
    'puffer-orange': (partial(puffer, col='#e2662b'), partial(puffer_collar, col='#e2662b')),
    'puffer-plum': (partial(puffer, col='#7a5c8e'), partial(puffer_collar, col='#7a5c8e')),
    'rope': (hut.rope, rope_collar),
    'hoodie': (hut.hoodie, hoodie_collar),
    'hoodie-olive': (partial(hut.hoodie, col='#6f7f4a'), partial(hoodie_collar, col='#6f7f4a')),
}


def rig(seed=7):
    return R.Rig(seed)


# ---------- 70-headwear, with the acid on it

def felt_feather(c):
    shape(c, [(430, 270), (400, 200), (350, 140), (330, 70, 1), (384, 104), (440, 180), (462, 262)], '#f4efe2',
          [([(440, 262), (410, 190), (350, 110), (330, 70), (400, 120), (470, 250)], '#e2a13b')], 10)


def felt(c):
    shape(c, [(392, 276), (420, 170), (500, 130), (600, 150), (650, 240), (640, 300), (520, 310)], '#5d6b3c',
          [([(570, 140), (650, 220), (650, 300), (570, 300), (600, 220)], '#434e2a')], 14)
    shape(c, [(392, 262), (500, 268), (640, 246), (650, 290), (520, 312), (390, 302)], '#2b2a33', [], 11)
    shape(c, [(316, 330), (380, 290), (520, 300), (650, 276), (712, 300), (650, 336), (520, 352), (400, 356)], '#6f7f4a',
          [([(316, 336), (400, 336), (520, 336), (700, 300), (650, 344), (520, 360), (400, 364)], '#434e2a')], 13)


def goggles(c):
    hut.goggles(c, c.r)


def goggles_top(c):
    stroke(c, [(352, 396), (372, 388), (398, 388)], 9, col='#fff')
    stroke(c, [(540, 380), (566, 382), (584, 398)], 9, col='#fff')


def headlamp(c):
    # the beam fades out before it leaves the frame
    g = c.id('g')
    c.defs.append(f'<linearGradient id="{g}" x1="410" y1="0" x2="60" y2="0" gradientUnits="userSpaceOnUse">'
                  '<stop offset="0" stop-color="#fff6c0" stop-opacity=".5"/><stop offset="1" stop-color="#fff6c0" stop-opacity="0"/></linearGradient>')
    c.o.append(f'<path d="M410 292L60 190V430L412 354Z" fill="url(#{g})"/>')
    stroke(c, [(430, 322), (500, 308), (590, 306), (674, 338)], 38, taper=(0, 0))
    stroke(c, [(430, 322), (500, 308), (590, 306), (674, 338)], 24, taper=(0, 0), col='#25406e')
    shape(c, [(404, 286, 1), (486, 278, 1), (492, 352, 1), (410, 360, 1)], '#d9d4c8', [], 12)


def headlamp_top(c):
    shape(c, ell(440, 320, 27, 29), '#fff6c0', [], 10)
    stroke(c, [(428, 308), (440, 302)], 7, col='#ffffff')


HATS = dict(felt=(felt, felt_feather), goggles=(goggles, goggles_top), headlamp=(headlamp, headlamp_top))
# where the acid lies on each, and its drips by level: (thick, crown drips, brim drips)
HAT_ACID = dict(
    felt=dict(top=[(404, 250), (424, 176), (500, 138), (596, 156), (642, 232), (640, 270)],
              brim=[(330, 330), (400, 346), (520, 344), (640, 330), (704, 306)],
              lv={2: (22, [(560, 60, 46, 19, -4)], []),
                  3: (30, [(470, 80, 50, 20, -4), (600, 120, 54, 21, -6)], [(430, 90, 48, 20, -6)]),
                  4: (40, [(480, 120, 54, 22, -6), (604, 170, 58, 24, -8)], [(410, 130, 50, 20, -6), (650, 80, 44, 19, -4)])}),
    goggles=dict(top=[(318, 392), (342, 356), (430, 348), (520, 336), (610, 348), (630, 392)], brim=None,
                 lv={2: (18, [(470, 70, 46, 19, -4)], []),
                     3: (24, [(470, 110, 50, 20, -6), (600, 60, 42, 18, -4)], []),
                     4: (26, [(476, 170, 54, 22, -10), (606, 110, 46, 19, -6)], [])}),
    headlamp=dict(top=[(430, 312), (500, 298), (590, 296), (674, 328)], brim=None,
                  lv={2: (16, [(560, 50, 40, 17, -2)], []),
                      3: (20, [(540, 90, 44, 18, -4), (640, 50, 40, 17, -2)], []),
                      4: (26, [(536, 140, 48, 19, -6), (644, 90, 44, 18, -4)], [])}),
)


def hat(name, level):
    c = rig(11)
    body, top = HATS[name]
    body(c)
    a = HAT_ACID[name]
    if level == 1:
        x, y = a['top'][len(a['top']) // 2]
        R.coat(c, a['top'][1:-1], 18, [(.5, 44, 17)], seed=len(name))
    elif level >= 2:
        thick, drips, brim = a['lv'][level]
        R.coat(c, a['top'], thick, drips, random.Random(level))
        if brim:
            R.coat(c, a['brim'], 14 + 3 * level, brim, random.Random(level + 5))
    top(c)
    return c


# ---------- 30-splat: the acid that missed, as hut.py threw it
#
# Star bursts with a run, on the shoulders, in the final frame (no scale):
# clear of the patch (x 605..875, y 916..996), the beard (x 340..485) and
# the edges. (x, y, size, run, from level); each throw grows a little a level.
SPLATS = {
    'spray': [(190, 896, 30, 64, 1), (884, 852, 22, 0, 2), (282, 944, 18, 0, 3), (112, 934, 18, 40, 3), (560, 900, 14, 0, 4), (930, 900, 12, 0, 4)],
    'flick': [(250, 880, 28, 54, 1), (132, 926, 22, 0, 2), (902, 872, 18, 34, 3), (316, 944, 16, 0, 3), (176, 960, 12, 0, 4), (530, 896, 14, 0, 4)],
    'spatter': [(150, 890, 28, 0, 1), (296, 924, 22, 44, 2), (862, 846, 20, 0, 3), (226, 952, 14, 0, 3), (100, 950, 12, 0, 4), (900, 900, 14, 30, 4)],
}


def splat(name, level):
    c = R.Rig(3, fit=1)
    for x, y, q, run, lv in SPLATS[name]:
        if lv <= level:
            c.r = random.Random(x * 7 + y)
            ink.splat(c, x, y, q * (1 + .08 * (level - lv)), '#c6ff1a', run or None)
    return c


# ---------- the crew

def layers():
    for k, sk0 in enumerate(R.SKINS):
        sk = dict(sk0, i=k)
        skin = str(k)
        for lv in (0, 3, 4):
            c = rig(31 + k)
            R.far_horn(c, sk, lv)
            yield '10-back', skin + ('@%d' % lv if lv else ''), c
        for lv in (0, 4):
            c = rig(31 + k)
            R.neck(c, sk, lv)
            yield '40-neck', skin + ('@%d' % lv if lv else ''), c
        for lv in range(5):
            c = rig(31 + k)
            R.head(c, sk, lv)
            yield '60-head', skin + ('@%d' % lv if lv else ''), c
    for name, (wear, collar) in OUTFITS.items():
        c = rig()
        wear(c, c.r)
        yield '20-outfit', name, c
        c = rig()
        collar(c, c.r)
        yield '50-collar', name, c
    for name in SPLATS:
        for lv in range(1, 5):
            yield '30-splat', '%s@%d' % (name, lv), splat(name, lv)
    for name in CH.CHEWS:
        for lv in (0, 2, 3, 4):
            c = rig(5)
            CH.chew(c, name, lv)
            yield '55-chew', name + ('@%d' % lv if lv else ''), c
    for name in flair.EYES:
        for lv in (0, 3, 4):
            c = rig(5)
            flair.eyes(c, name, lv)
            yield '62-eyes', name + ('@%d' % lv if lv else ''), c
    for name in flair.HORNS:
        for lv in (0, 2, 3, 4):
            c = rig(5)
            flair.horn(c, name, lv)
            yield '65-horn', name + ('@%d' % lv if lv else ''), c
    for name in grit.GEAR:
        c = rig(9)
        grit.GEAR[name](c, 0)
        yield '15-gear', name, c
    # scars and snow have a version per level, masked so the acid runs over them
    for slot, opts in (('63-scars', grit.SCARS), ('66-snow', grit.SNOW_OPTS)):
        for name, fn in opts.items():
            for lv in range(5):
                c = rig(9)
                grit.under_acid(c, lv, lambda c: fn(c, lv))
                yield slot, f'{name}@{lv}' if lv else name, c
    for name in HATS:
        for lv in range(5):
            yield '70-headwear', name + ('@%d' % lv if lv else ''), hat(name, lv)

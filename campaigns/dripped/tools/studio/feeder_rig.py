"""The Bottom Feeders, as first drawn (tools/feeders.py, tools/ink.py), cut
into the page's slots and kept whole inside the frame.

The drawing, the brush and the big toothy jaw are feeders.py's. What
changes: the figure is scaled about the bottom centre (FIT) so nothing
reaches the top, left or right edge; the eyes, the mouth and the lure are
slots of their own over a head that keeps a fixed jaw and fixed sockets; the
acid is poured the way hut_rig pours the ibex's, a level at a time, and at
Molten the fish has turned green: the ibex's deep toxic green (hut_rig.MOLTEN),
a little of its own skin still in it, under lime drips.

Everything here is in the unscaled 1000 frame of feeders.py; Rig.svg scales.
"""
import math
import random

import hut_rig as R  # first: it puts tools/ on the path
import ink
import pen
from ink import INK, curve, d, dots, ell, lighten, shape, stroke

FIT = .9


def rig(seed=7, fit=None):
    return R.Rig(seed, FIT if fit is None else fit)


def final(x, y):
    """Where an unscaled point lands in the final frame."""
    return 500 + (x - 500) * FIT, 1000 - (1000 - y) * FIT


def unscale(x, y):
    """The unscaled point that lands at (x, y) in the final frame."""
    return 500 + (x - 500) / FIT, 1000 - (1000 - y) / FIT


# ---------------------------------------------------------------- skins

# Each skin is a member of its own: a colour, a crest of spines and a
# pattern on the head, all three kept when Molten turns it green.
SKINS = [
    dict(name='plum', skin='#7b4b8e', crest='membrane', pattern='wrinkles', molten='#4a9e38'),
    dict(name='teal', skin='#2f7f86', crest='needles', pattern='speckle', molten='#2a9566'),
    dict(name='rust', skin='#c0582f', crest='saw', pattern='pocks', molten='#6f9220'),
    dict(name='ghost', skin='#d9c6bb', crest='fan', pattern='veins', molten='#6faa86'),
    dict(name='midnight', skin='#2b3f73', crest='photophores', pattern='photophores', molten='#2f7a4a'),
]
CYAN = '#5ee6ff'


def look(sk, level=0):
    """A member's colours; at Molten the acid has turned it green, its
    pattern drawn in the acid's own shades."""
    k = sk['skin']
    v = dict(skin=k, lo=lighten(k, -.3), lo2=lighten(k, -.52), hi=lighten(k, .25), molten=level >= 4,
             mark=dict(wrinkles=lighten(k, -.2), speckle='#d9e6c8', pocks='#e7b08a', veins='#b4607a', photophores=CYAN)[sk['pattern']])
    if level >= 4:
        # in the ibex Molten's value band, well darker than the acid so the
        # pour stands out on it, and each skin a green of its own (plum to
        # grass, teal to sea green, rust to olive moss, ghost to sage,
        # midnight to deep kelp), so five Molten fish stay five
        a = sk['molten']
        v.update(skin=a, lo=lighten(a, -.25), lo2=lighten(a, -.48), hi=lighten(a, .3),
                 mark=dict(wrinkles=lighten(a, -.32), speckle='#e4ffa6', pocks='#d4f58a', veins=lighten(a, -.3), photophores=CYAN)[sk['pattern']])
    return v


# ---------------------------------------------------------------- geometry

HEAD = [(180, 470), (205, 340), (310, 235), (450, 190), (590, 200), (700, 255), (772, 330), (822, 402), (846, 452), (820, 470),
        (800, 480), (880, 500), (898, 560), (870, 650), (790, 740), (660, 800), (500, 812), (350, 780), (240, 710), (185, 600)]
HEAD_SHADE = [(160, 470), (185, 600), (240, 720), (360, 800), (500, 830), (680, 820), (800, 750), (890, 650), (800, 690), (650, 735),
              (480, 735), (330, 680), (250, 590), (225, 470), (230, 360), (190, 380)]
SPINES = [(300, 330), (250, 250), (210, 130, 1), (268, 190, 1), (300, 86, 1), (345, 170, 1), (400, 60, 1), (430, 150, 1), (500, 74, 1),
          (520, 200), (440, 290)]
SPINE_RAYS = ([(300, 300), (250, 220), (214, 140)], [(345, 280), (315, 190), (301, 98)], [(410, 240), (400, 150), (400, 72)],
              [(470, 220), (490, 150), (499, 86)])
NECK = [(250, 620), (660, 700), (680, 840), (250, 840)]

# the jaw: the mouth's opening, its lips and the gum line
MOUTH = [(838, 462, 1), (760, 470), (650, 500), (540, 560), (440, 640, 1), (540, 668), (660, 672), (780, 630), (872, 540, 1)]
GUM = [(560, 640), (660, 590), (780, 570), (860, 545), (800, 640), (660, 690)]
LIP_LO = [(436, 640), (470, 656), (560, 674), (680, 676), (790, 634), (878, 545)]
LIP_UP = [(846, 458), (760, 468), (650, 498), (540, 558), (436, 642), (418, 676)]
# the upper teeth hang from LIP_UP, the lower stand on LIP_LO: (x, y, length, width, lean)
UPPER = [(796, 466, 66, 23, -.05), (728, 478, 100, 25, .06), (660, 498, 74, 22, .1), (594, 528, 88, 22, .16), (532, 564, 56, 18, .2)]
LOWER = [(838, 582, 132, 25, .08), (764, 640, 104, 24, -.04), (690, 668, 86, 22, -.08), (618, 676, 104, 22, -.02), (548, 668, 58, 18, .1)]

# the sockets and the eyes in them (x, y, rx, ry)
SOCKET_N = [(520, 262), (580, 222), (655, 232), (700, 290), (690, 370), (630, 410), (556, 396), (512, 340)]
SOCKET_F = [(700, 262), (735, 222), (785, 232), (806, 280), (790, 330), (745, 330)]
EYE_N = (608, 322, 66, 62)
EYE_F = (768, 284, 33, 32)

# the lure's stalk, from the forehead to the bulb's cap, and the bulb's centre
STALK = [(560, 206), (590, 120), (680, 56), (800, 52), (880, 110), (896, 170)]
BULB = (896, 206)

# where the acid lies: the crown's back edge to the stalk's foot
CROWN_TOP = [(182, 452), (200, 350), (262, 276), (330, 226), (450, 186), (540, 190), (600, 204)]
CROWN_FULL = CROWN_TOP + [(700, 252), (770, 326)]
# the jaw's underside, for Molten's goo; the patch sits under its left end,
# so nothing drips there (PATCH_X, unscaled)
JAW = [(226, 690), (350, 772), (500, 802), (660, 790), (790, 730), (890, 610)]
PATCH_X = (100, 430)


def gloss(c, pts, w):
    stroke(c, pts, w, col=ink.GLOSS)


def coat(c, top, thick, drips, seed=0, drops=(), w=11, col=None):
    """hut_rig.coat, with a colour."""
    if col is None:
        R.coat(c, top, thick, drips, seed=seed, drops=drops, w=w)
        return
    top = [tuple(p[:2]) for p in top]
    n = len(top)
    bottom = [(x + (2 if j == n - 1 else 0), y + thick * (.45 + .55 * math.sin(math.pi * j / max(1, n - 1))) + 4)
              for j, (x, y) in enumerate(top)]
    old = c.r
    c.r = random.Random(seed)
    ink.goo(c, top, bottom, drips, col=col, w=w, drops=drops)
    c.r = old


# ---------------------------------------------------------------- 10-back

CRESTS = {
    # tips (x, y) left to right, and the valleys between them
    'membrane': ([(200, 112), (290, 64), (396, 40), (502, 62)], [(262, 186), (344, 164), (436, 146)]),
    'needles': ([(196, 96), (262, 54), (338, 30), (418, 34), (500, 62)], [(244, 214), (306, 192), (380, 176), (460, 176)]),
    'saw': ([(222, 170), (300, 126), (386, 104), (474, 112)], [(266, 210), (346, 184), (432, 170)]),
    'fan': ([(230, 150), (300, 84), (400, 56), (500, 84)], []),
    'photophores': ([(210, 130), (300, 86), (400, 60), (500, 74)], [(268, 190), (345, 170), (430, 150)]),
}


def crest_pts(kind):
    tips, vals = CRESTS[kind]
    P = [(300, 330), (250, 250)]
    if kind == 'fan':
        P += [(t[0], t[1]) for t in tips]
    else:
        for j, t in enumerate(tips):
            if kind == 'saw':
                # a notch on each tooth's front edge
                P += [t + (1,), (t[0] + 14, t[1] + 26, 1), (t[0] + 8, t[1] + 40, 1)]
            elif kind == 'membrane':
                P += [t + (1,), (t[0] + 10, t[1] + 34)]
                if j < len(vals):
                    v = vals[j]
                    # a tear in the membrane
                    P += [(v[0] - 16, v[1] - 22), (v[0] - 4, v[1] - 40, 1), (v[0] + 2, v[1] - 8, 1)]
            else:
                P.append(t + (1,))
            if j < len(vals) and kind != 'membrane':
                P.append(vals[j])
    P += [(520, 200), (440, 290)]
    return P


def back(c, sk, level=0):
    """The dorsal crest and the neck under the collar, by skin."""
    v = look(sk, level)
    kind = sk['crest']
    tips = CRESTS[kind][0]
    P = crest_pts(kind)
    deep = [(300, 330), (250, 240), (330, 230), (420, 220), (520, 200), (440, 300)]
    if kind == 'fan':
        L = curve(P, True)
        c.o.append(f'<path d="{d(L)}" fill="{v["lo"] if v["molten"] else "#e6d6cc"}" opacity=".62"/>')
        for t in tips + [(260, 210), (350, 66), (452, 62)]:
            stroke(c, [(380, 300), ((380 + t[0]) / 2, (300 + t[1]) / 2 + 6), (t[0] + (380 - t[0]) * .04, t[1] + (300 - t[1]) * .04)], 7,
                   col=v['lo2'] if v['molten'] else '#b39d93')
        shape(c, P, 'none', [], 11)
    else:
        shape(c, P, v['lo'], [(deep, v['lo2'])], 12)
        for t in tips:
            stroke(c, [(t[0] + (380 - t[0]) * .7, t[1] + (300 - t[1]) * .7), ((t[0] * 2 + 380) / 3, (t[1] * 2 + 300) / 3),
                       (t[0] + (380 - t[0]) * .12, t[1] + (300 - t[1]) * .12)], 7)
        if kind == 'needles':
            for t in tips:
                ux, uy = (380 - t[0]), (300 - t[1])
                n = math.hypot(ux, uy)
                ux, uy = ux / n, uy / n
                shape(c, [t + (1,), (t[0] + ux * 46 - uy * 9, t[1] + uy * 46 + ux * 9, 1), (t[0] + ux * 46 + uy * 9, t[1] + uy * 46 - ux * 9, 1)],
                      '#d9e6c8' if not v['molten'] else ink.GLOSS, [], 7)
        if kind == 'photophores':
            for t in tips:
                x, y = t[0] + 4, t[1] + 6
                halo(c, int(x), int(y), CYAN, (30, 20))
                shape(c, ell(x, y, 13, 13), CYAN, [], 7)
                c.o.append(f'<circle cx="{x - 4}" cy="{y - 4}" r="4" fill="#fff"/>')
    shape(c, NECK, v['lo2'], [], 0)
    i = sk.get('i', 0)
    if level >= 2:
        # the pour ran over the crest: its edge coated, runs down between the spines
        P = crest_pts(kind)[1:-2]
        if kind == 'fan':
            P = [(250, 250)] + [t for t in tips] + [(520, 200)]
        if level == 2:
            P = P[len(P) // 3:]
        top = [p[:2] for p in P]
        k = {2: .6, 3: 1, 4: 1.3}[level]
        n = len(tips)
        drips = [((j + .5) / n, (40 + 40 * ((i + j) % 3)) * k, 13 + 2 * (level - 2)) for j in range(n)]
        coat(c, top, 10 + 5 * (level - 2), drips, seed=40 + i)
    if level >= 4:
        gloss(c, [(262, 300), (240, 250)], 10)


# ---------------------------------------------------------------- 60-head

def pattern(c, kind, v):
    """Each skin's own marks on the head, inside its outline."""
    m = v['mark']
    rr = random.Random(kind)
    if kind == 'wrinkles':
        # fine folds over the crown and round the gills, an old fish
        for x, y, l in ((300, 300, 60), (350, 262, 70), (420, 236, 60), (250, 400, 50), (230, 470, 46), (330, 380, 40)):
            stroke(c, [(x - l / 2, y + 6), (x, y - 4), (x + l / 2, y + 4)], 7, col=m)
        dots(c, lambda q: (q.uniform(220, 520), q.uniform(240, 520)), 26, m, 3, 6)
    elif kind == 'speckle':
        # a dogfish's pale speckle on the crown and the back of the head
        for _ in range(46):
            x, y = rr.uniform(210, 560), rr.uniform(230, 560)
            if (x - 608) ** 2 + (y - 322) ** 2 < 110 ** 2:
                continue
            q = rr.uniform(4, 9)
            c.o.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{q:.1f}" fill="{m}"/>')
    elif kind == 'pocks':
        # the pale rings old barnacles left
        for x, y, q in ((270, 410, 20), (330, 320, 15), (420, 268, 12), (236, 520, 14), (300, 600, 18), (392, 690, 12), (470, 300, 10)):
            c.o.append(f'<ellipse cx="{x}" cy="{y}" rx="{q}" ry="{q * .82:.0f}" fill="none" stroke="{m}" stroke-width="7"/>')
    elif kind == 'veins':
        # thin veins under pale skin, round the gills and the eye
        for P in ([(214, 420), (250, 440), (270, 500), (300, 520)], [(250, 440), (280, 400), (320, 390)], [(222, 560), (260, 600), (300, 610)],
                  [(470, 300), (500, 340), (520, 400)], [(500, 340), (470, 380)], [(420, 260), (450, 300)], [(700, 420), (740, 450), (780, 440)]):
            stroke(c, P, 6, col=m)
    elif kind == 'photophores':
        # a row of lights along the jaw line and the cheek
        for x, y in ((300, 690), (360, 730), (430, 758), (500, 770), (240, 560), (250, 620)):
            c.o.append(f'<circle cx="{x}" cy="{y}" r="22" fill="{CYAN}" opacity=".25"/>')
            shape(c, ell(x, y, 10, 10), CYAN, [], 6)


def head(c, sk, level=0):
    """The head: skin, shade, spots, gills, the sockets with their lids, and
    the acid on the crown. The mouth, the eyes and the lure are slots of
    their own, drawn over it."""
    v = look(sk, level)
    sk_, lo, lo2, hi = v['skin'], v['lo'], v['lo2'], v['hi']
    r = c.r

    def tex():
        dots(c, lambda q: (q.uniform(200, 700), q.uniform(220, 470)), 60, lo, 3, 8)
        dots(c, lambda q: (q.uniform(300, 600), q.uniform(215, 300)), 14, hi, 3, 7)
        pattern(c, sk['pattern'], v)
        if v['molten']:
            # the skin under the green still shows through, faintly
            c.o.append(f'<path d="{d(curve([(300, 480), (340, 420), (400, 450), (410, 560), (360, 640), (280, 620)], True))}" fill="{v["hi"]}" opacity=".5"/>')
    def rim():
        tex()
        # a rim of light along the crown and the back of the head, so a dark
        # skin keeps its shape on a dark background
        stroke(c, [(246, 708), (204, 620), (192, 500), (200, 392), (250, 290), (330, 230), (430, 200)], 16, col=hi, taper=(.2, .4))
    shape(c, HEAD, sk_, [(HEAD_SHADE, lo)], 15, extra=rim)
    # the jaw's own shade under the lower lip, and the chin's crease
    stroke(c, [(640, 760), (700, 752), (750, 726)], 8)
    for k in range(3):
        stroke(c, [(262 + k * 36, 540 + k * 10), (244 + k * 36, 600 + k * 12), (268 + k * 36, 668 + k * 12)], 10)
    # the sockets, and the lids in them (skin): the eyes' slot cuts the
    # opening between the lids
    shape(c, SOCKET_F, lo, [], 8)
    shape(c, ell(*EYE_F), sk_, [], 6)
    shape(c, SOCKET_N, lo, [], 8)
    shape(c, ell(*EYE_N), sk_, [], 0)
    # the mouth's dark, so the head alone never shows a hole
    shape(c, MOUTH, '#1c1216', [], 0)
    # the lure's stalk, in skin: the lure's slot hangs from its end
    stroke(c, STALK, 26, taper=(0, 0))
    stroke(c, [(x + 2, y + 2) for x, y in STALK[:-1]] + [(894, 170)], 12, taper=(0, 0), col=lo if not v['molten'] else sk_)
    _acid(c, sk, level)


def bubble(c, x, y, q, col=None):
    """An acid bubble rising through the water, inked, with its gloss."""
    shape(c, ell(x, y, q, q), col or ink.ACID, [], max(5, q * .5))
    c.o.append(f'<circle cx="{x - q * .3:.0f}" cy="{y - q * .3:.0f}" r="{max(2.5, q * .28):.1f}" fill="{ink.GLOSS}"/>')


def _acid(c, sk, level):
    """The pour, cumulative: a puddle on the crown at Splashed, the crown
    coated and running past the eye at Dripping, sheets over most of the head
    at Soaked, and at Molten the whole fish green with goo off the jaw. Under
    water it sheds bubbles that rise."""
    i = sk.get('i', 0)
    var = R.VARY[i % 3]
    if level == 1:
        # a puddle on the crown between the spines, four runs that stop above
        # the eye, one drop falling off the back of the head
        coat(c, [(262, 276), (300, 240), (360, 210), (430, 194), (500, 190), (566, 200)], 30,
             [(.12, 70 * var[0], 18), (.36, 92 * var[1], 21), (.6, 58 * var[2], 17), (.86, 44, 15)], seed=i,
             drops=[(176, 350, 11)])
        gloss(c, [(300, 252), (360, 222), (430, 204)], 11)
        bubble(c, 170, 240, 9)
    if level == 2:
        coat(c, CROWN_TOP[1:], 30, [(.1, 150 * var[0], 22), (.3, 70, 17), (.5, 120 * var[1], 22), (.72, 54, 16), (.95, 90 * var[2], 18)],
             seed=20 + i)
        gloss(c, [(280, 282), (340, 240), (420, 214)], 12)
        for x, y, q in ((170, 250, 11), (140, 190, 7), (630, 150, 8)):
            bubble(c, x, y, q)
    if level >= 3:
        # Molten carries the ibex's curtain: the green body under it keeps
        # the lime runs apart
        if level == 3:
            drips = [(.04, 230 * var[0], 28), (.18, 110, 22), (.33, 250 * var[1], 31), (.5, 90, 20), (.6, 50, 18), (.88, 110 * var[2], 22),
                     (.97, 140, 22)]
        else:
            # the ibex's Molten: heavier still, every run longer
            drips = [(.04, 290 * var[0], 32), (.18, 150, 24), (.33, 300 * var[1], 34), (.5, 110, 22), (.6, 64, 18),
                     (.88, 140 * var[2], 24), (.97, 175, 24)]
        coat(c, CROWN_FULL, 70 if level == 3 else 84, drips, seed=30 + i, drops=[(150, 680, 14), (120, 760, 10)])
        gloss(c, [(266, 300), (340, 240), (440, 212)], 14)
        gloss(c, [(470, 208), (500, 208)], 11)
        # the gills filled
        for kk in range(3):
            stroke(c, [(262 + kk * 36, 548 + kk * 10), (246 + kk * 36, 600 + kk * 12), (266 + kk * 36, 660 + kk * 12)], 8, col=ink.ACID)
        for x, y, q in ((160, 250, 13), (126, 180, 9), (190, 140, 6), (640, 150, 10), (660, 100, 6)):
            bubble(c, x, y, q)
    if level >= 4:
        for p, w in (([(712, 290), (760, 352)], 10), ([(214, 440), (212, 540)], 12), ([(820, 540), (840, 600)], 10)):
            gloss(c, p, w)
        # goo off the jaw, none over the patch
        drips = [(.05, 150, 24), (.2, 90, 21), (.34, 170, 29), (.52, 110, 23), (.67, 200, 28), (.82, 120, 22), (.95, 215, 25)]
        L = curve(JAW)
        n = len(L)
        keep = []
        for t, l, q in drips:
            x, y = L[min(n - 1, int(t * (n - 1)))]
            l *= var[int(t * 7) % 3]
            # clear of the patch, and of the bottom edge
            l = min(l, (880 if PATCH_X[0] - 30 <= x <= PATCH_X[1] + 30 else 975) - (y + 18) - q * .5)
            if l > 20:
                keep.append((t, l, q))
        ink.goo(c, JAW, [(x - 8, y + 18) for x, y in JAW], keep)


# ---------------------------------------------------------------- 61-mouth

def teeth(c, upper=UPPER, lower=LOWER, col='#f3ead0', shade='#cfc19a'):
    for x, y, l, w, a in upper:
        tx, ty = x + math.sin(a) * -l, y + l
        shape(c, [(x - w, y + 4, 1), (x - w * .5 + (tx - x) * .5, y + l * .55), (tx, ty, 1), (x + w * .6 + (tx - x) * .5, y + l * .5), (x + w, y - 4, 1)],
              col, [([(x + 2, y), (tx, ty), (x + w + 6, y)], shade)], 7)
    for x, y, l, w, a in lower:
        tx, ty = x + math.sin(a) * l, y - l
        shape(c, [(x - w, y + 2, 1), (x - w * .55 + (tx - x) * .5, y - l * .5), (tx, ty, 1), (x + w * .55 + (tx - x) * .5, y - l * .5), (x + w, y - 2, 1)],
              col, [([(x + 2, y), (tx + 1, ty), (x + w + 6, y)], shade)], 7)


def maw(c, gum='#8e2f3c', inside='#1c1216', extra=None):
    """The open mouth: its dark, the gum and tongue; then teeth go on it."""
    def mo():
        c.o.append(f'<path d="{d(curve(GUM, True))}" fill="{gum}"/>')
        if extra:
            extra()
    shape(c, MOUTH, inside, [], 13, extra=mo)


def lips(c):
    stroke(c, LIP_LO, 17, taper=(1, 0))
    stroke(c, LIP_UP, 17, taper=(0, 1))
    stroke(c, [(404, 628), (398, 662), (412, 694)], 9)


def mouth_gnash(c, level):
    maw(c)
    teeth(c)
    lips(c)


# ---------------------------------------------------------------- 62-eyes

def opening(c, E, up, low=None, look_=(0, 0), p=1.0, eyec='#f4ecd0', lit=False, pupil='round', k=1.08, lidw=13):
    """One eye, on the lid the head drew: the eyeball shows between the lids
    up and low (heights left, middle, right in ry from the centre, negative
    up), the lids keep the skin under a shade of ink, and the lid's line
    goes on top. look_ is the pupil's place in (rx, ry); lit, the acid
    shines out of it."""
    import numpy as np
    x, y, rx, ry = E
    U = curve([(x - rx * 1.7, y + ry * up[0]), (x, y + ry * up[1]), (x + rx * 1.7, y + ry * up[2])])
    if low:
        Lo = curve([(x - rx * 1.7, y + ry * low[0]), (x, y + ry * low[1]), (x + rx * 1.7, y + ry * low[2])])[::-1]
    else:
        Lo = np.array([(x + rx * 2, y + ry * 3), (x - rx * 2, y + ry * 3)])
    eye_d = d(curve(ell(x, y, rx, ry), True))
    open_d = d(np.vstack([U, Lo]))
    ce, co = c.id('e'), c.id('o')
    c.defs.append(f'<clipPath id="{ce}"><path d="{eye_d}"/></clipPath><clipPath id="{co}"><path d="{open_d}"/></clipPath>')
    px, py = x + rx * look_[0], y + ry * look_[1]
    c.o.append(f'<g clip-path="url(#{ce})">')
    above = np.vstack([U, [(x + rx * 2, y - ry * 3), (x - rx * 2, y - ry * 3)]])
    c.o.append(f'<path d="{d(above)}" fill="{INK}" opacity=".22"/>')
    if low:
        below = np.vstack([Lo, [(x - rx * 2, y + ry * 3), (x + rx * 2, y + ry * 3)]])
        c.o.append(f'<path d="{d(below)}" fill="{INK}" opacity=".14"/>')
    c.o.append(f'<g clip-path="url(#{co})">')
    if lit:
        c.o.append(f'<rect x="{x - rx * 2:.0f}" y="{y - ry * 2:.0f}" width="{rx * 4:.0f}" height="{ry * 4:.0f}" fill="{ink.NIGHT}"/>')
        pen.glow_eye(c, px, py, max(ry * .36 * p, 10))
    else:
        c.o.append(f'<rect x="{x - rx * 2:.0f}" y="{y - ry * 2:.0f}" width="{rx * 4:.0f}" height="{ry * 4:.0f}" fill="{eyec}"/>')
        sh = np.vstack([U - (0, 40), (U + (0, ry * .22))[::-1]])
        c.o.append(f'<path d="{d(sh)}" fill="{lighten(eyec, -.2)}"/>')
        q = ry * .4 * p
        if pupil == 'round':
            c.o.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{q:.1f}" fill="{INK}"/>')
            g = max(5.5, q * .26)
            c.o.append(f'<circle cx="{px - q * .32:.1f}" cy="{py - q * .34:.1f}" r="{g:.1f}" fill="#fff"/>')
        else:
            pupil(c, px, py, q)
    c.o.append('</g></g>')
    stroke(c, curve(ell(x, y, rx, ry), True), 12 if rx > 40 else 10, closed=True, raw=True)
    stroke(c, [(x - rx * k, y + ry * (up[0] + .04)), (x, y + ry * up[1]), (x + rx * k, y + ry * (up[2] - .02))], lidw, taper=(0, 0))
    if low:
        stroke(c, [(x - rx * .98, y + ry * low[0]), (x, y + ry * low[1]), (x + rx * .98, y + ry * low[2])], 8 if rx > 40 else 7)


def eyes_plain(c, level):
    opening(c, EYE_F, (-.5, -.6, -.5), look_=(.2, .05), lit=level >= 4)
    opening(c, EYE_N, (-.5, -.6, -.5), look_=(.25, .1), lit=level >= 3)


# ---------------------------------------------------------------- 66-lure

def halo(c, x, y, col, r=(82, 60)):
    for q, o in zip(r, (.22, .35)):
        c.o.append(f'<circle cx="{x}" cy="{y}" r="{q}" fill="{col}" opacity="{o}"/>')


def lure_bulb(c, level, glow='#fff36b'):
    if level >= 2:
        glow = '#d3fd5b'
    halo(c, *BULB, glow)
    shape(c, [(876, 166), (918, 166), (944, 204), (926, 244), (896, 254), (866, 244), (850, 204)], glow,
          [([(930, 190), (950, 210), (920, 262), (880, 262), (915, 236)], lighten(glow, -.22))], 12)
    stroke(c, [(868, 196), (874, 222)], 8, col='#fff')


# ---------------------------------------------------------------- 20-outfit

B = [(40, 1040, 1), (70, 900), (140, 800), (250, 740), (400, 730), (640, 760), (780, 800), (870, 880), (915, 1040, 1)]


def oilskin(c, col='#f2b91d'):
    lo = lighten(col, -.25)
    shape(c, B, col, [([(40, 1040), (70, 900), (140, 880), (170, 1040)], lo), ([(760, 780), (920, 880), (930, 1040), (760, 1040), (800, 920)], lo)], 15)
    shape(c, [(160, 790), (190, 690), (250, 640), (330, 720), (470, 800), (640, 806), (740, 760), (800, 830), (700, 900), (540, 930), (340, 900)], col,
          [([(160, 800), (340, 860), (540, 890), (700, 860), (800, 820), (800, 850), (540, 950), (300, 900)], lo)], 14)
    shape(c, [(470, 954, 1), (640, 958, 1), (640, 984, 1), (470, 982, 1)], '#3a3d45', [], 8)
    stroke(c, [(150, 900), (190, 960), (196, 1030)], 10)
    stroke(c, [(800, 900), (784, 960), (790, 1030)], 10)


# ---------------------------------------------------------------- 30-splat
#
# Star bursts with a run, on the shoulders, in the final frame (no scale):
# clear of the patch (x 150..450, y 900..995) and the edges.
# (x, y, size, run, from level); each throw grows a little a level.
SPLATS = {
    'spray': [(600, 875, 36, 60, 1), (860, 870, 30, 0, 2), (190, 850, 24, 40, 3), (720, 935, 22, 0, 3), (500, 880, 18, 0, 4), (900, 940, 16, 0, 4)],
    'flick': [(760, 870, 34, 54, 1), (540, 930, 30, 0, 2), (210, 860, 24, 0, 3), (880, 860, 22, 40, 3), (640, 945, 16, 0, 4), (130, 880, 14, 0, 4)],
    'sinker': [],
    'spatter': [(820, 880, 34, 0, 1), (580, 880, 30, 50, 2), (180, 870, 24, 0, 3), (480, 905, 22, 0, 3), (700, 910, 18, 26, 4), (900, 880, 16, 0, 4)],
}


# the underwater throw: blobs sinking on the shoulders, strands trailing up
# behind them, acid bubbles rising off them. (x, y, size, strand, from level)
SINKER = [(620, 905, 30, 80, 1), (850, 880, 24, 64, 2), (200, 870, 18, 50, 3), (520, 950, 18, 44, 3), (740, 950, 16, 40, 4), (920, 920, 14, 34, 4)]


def sinker(c, level):
    for x, y, q, strand, lv in SINKER:
        if lv > level:
            continue
        q *= 1 + .08 * (level - lv)
        stroke(c, [(x - 4, y - strand), (x + 6, y - strand * .55), (x - 2, y - q * .6)], max(6, q * .4), taper=(1, 0))
        stroke(c, [(x - 4, y - strand + 4), (x + 6, y - strand * .55), (x - 2, y - q * .6)], max(3, q * .22), taper=(1, 0), col='#c6ff1a')
        shape(c, [(x, y - q * 1.2), (x + q, y - q * .1), (x + q * .7, y + q * .8), (x - q * .7, y + q * .8), (x - q, y - q * .1)], '#c6ff1a',
              [([(x + q * .2, y + q * .2), (x + q, y), (x + q * .6, y + q * .9), (x, y + q)], lighten('#c6ff1a', -.28))], max(6, q * .45))
        c.o.append(f'<circle cx="{x - q * .35:.0f}" cy="{y - q * .3:.0f}" r="{max(2.5, q * .22):.1f}" fill="{ink.GLOSS}"/>')
        for k, (dx, dy, b) in enumerate(((-q * 1.3, -strand - 20, .38), (q * 1.1, -strand - 44, .28), (-q * .2, -strand - 70, .22))):
            if k < 1 + level // 2:
                bubble(c, x + dx, y + dy, max(4, q * b))


def splat(name, level):
    c = R.Rig(3, fit=1)
    if name == 'sinker':
        sinker(c, level)
        return c
    for x, y, q, run, lv in SPLATS[name]:
        if lv <= level:
            c.r = random.Random(x * 7 + y)
            q *= 1 + .08 * (level - lv)
            # the drops fly 2.5 sizes out: keep them off the bottom edge
            n = len(c.o)
            ink.splat(c, x, min(y, 988 - 2.6 * q - (run or 0)), q, '#c6ff1a', run or None)
            # inked, as the goo is, so a splat holds on a lime background
            c.o[n:] = [o.replace('/>', f' stroke="{INK}" stroke-width="9" stroke-linejoin="round" paint-order="stroke"/>', 1)
                       for o in c.o[n:]]
    return c


def peacoat(c, col='#2f3a56', under='#d9a441', under_lo='#b07f22'):
    """feeders.py's peacoat, over a ribbed knit (no longer lime: the acid must read on it)."""
    lo = lighten(col, -.35)
    shape(c, [(320, 740), (660, 780), (640, 1040, 1), (400, 1040, 1)], under, [([(560, 780), (670, 780), (650, 1040), (560, 1040)], under_lo)], 12)
    for y in range(850, 1040, 44):
        stroke(c, [(430, y), (520, y + 10), (600, y + 6)], 6)
    shape(c, [(40, 1040, 1), (70, 900), (140, 800), (250, 740), (330, 742), (400, 860), (490, 1040, 1)], col, [([(40, 1040), (80, 900), (160, 880), (190, 1040)], lo)], 15)
    shape(c, [(915, 1040, 1), (870, 880), (780, 800), (680, 768), (640, 860), (580, 1040, 1)], col, [([(915, 1050), (880, 880), (790, 830), (800, 1050)], lo)], 15)
    shape(c, [(170, 800), (200, 690), (270, 690), (380, 800), (470, 960, 1), (330, 930), (300, 970, 1), (210, 860)], lighten(col, .14), [], 13)
    shape(c, [(650, 772), (740, 762), (800, 820), (770, 880), (800, 900, 1), (690, 960), (596, 1000, 1), (640, 880)], lighten(col, .14), [], 13)
    for x, y in ((690, 1010),):
        shape(c, ell(x, y, 20, 20), '#f2b91d', [], 9)


# ---------------------------------------------------------------- 70-headwear

def diver(c):
    """feeders.py's brass dive helmet's crown, worn like a cap, its porthole up."""
    shape(c, [(250, 300), (280, 160), (400, 80), (540, 90), (640, 180), (650, 232), (460, 236), (330, 280)], '#c98a4a',
          [([(560, 90), (650, 180), (650, 240), (540, 236), (580, 170)], '#94602c')], 14)
    shape(c, [(222, 330), (250, 268), (440, 216), (640, 200), (690, 236), (650, 262), (460, 284), (290, 344)], '#dca35e',
          [([(222, 336), (300, 310), (460, 256), (690, 232), (680, 260), (460, 296), (280, 350)], '#94602c')], 13)
    for x, y in ((282, 304), (352, 276), (430, 256), (512, 242), (594, 232), (652, 230)):
        shape(c, ell(x, y, 11, 11), '#f0c98e', [], 6)
    shape(c, ell(440, 156, 46, 44), '#c98a4a', [], 12)
    shape(c, ell(440, 156, 28, 27), '#8fd3e8', [([(440, 180), (470, 150), (475, 190)], '#5aaecb')], 8)
    stroke(c, [(424, 140), (434, 134)], 7, col='#fff')

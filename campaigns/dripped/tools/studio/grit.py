"""The mountain on the ibex: three slots of their own, in hut_rig's frame.

    15-gear   behind the outfit: an ice axe, skis or a coiled rope over the
              right shoulder, the outfit and neck covering what is behind
    63-scars  over the eyes: what a fight or a fall left on the face, blood
    66-snow   over the near horn and the shoulders: snow caked on, a flurry

Anything over fur is drawn to sit on any of the five furs, and on the green
of Molten.
"""
import math
import random

import numpy as np

import hut_rig as R  # first: it puts tools/ on the path
from ink import INK, curve, d, ell, lighten, shape, stroke

BLOOD, BLOOD_LO, BLOOD_HI = '#b3121b', '#6e0a10', '#ff6b6b'
WOUND = 'rgba(60,8,10,.55)'
SCAR = '#e9a7a0'
SNOW, SNOW_LO = '#f7fbff', '#b9c9d6'
STEEL, STEEL_LO, STEEL_HI = '#aeb6bf', '#6f7883', '#eef3f7'
WOOD, WOOD_LO = '#b07a3e', '#7a4f22'


# ---------- under the acid

def under_acid(c, level, draw):
    """`draw(c)` masked by the head's acid at `level`, so the pour stays on top:
    blood and snow stop where the goo runs over them. The crown and chin pour
    alike on every skin; the mask is their union, a little dilated."""
    if level == 0:
        draw(c)
        return
    t = R.Rig(0)
    for i in range(5):
        R.acid(t, i, level)
    m, f = f'acid{level}', f'acidk{level}'
    box = 'x="-1000" y="-1000" width="3000" height="3000"'
    c.defs.append(f'<filter id="{f}" filterUnits="userSpaceOnUse" {box}><feMorphology operator="dilate" radius="3"/>'
                  '<feColorMatrix type="matrix" values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0"/></filter>'
                  f'<mask id="{m}" maskUnits="userSpaceOnUse" {box}><rect {box} fill="#fff"/>'
                  f'<g filter="url(#{f})">{"".join(t.o)}</g></mask>')
    c.o.append(f'<g mask="url(#{m})">')
    draw(c)
    c.o.append('</g>')


# ---------- blood

def trickle(c, pts, w=12, drop=True):
    """Blood running from a wound along pts, a bead at its end."""
    stroke(c, pts, w + 6, taper=(1, 0))
    stroke(c, pts, w, col=BLOOD, taper=(1, 0))
    if len(pts) > 3:
        stroke(c, [(x - w * .18, y) for x, y in pts[1:-1]], max(3, w * .28), col=BLOOD_HI, taper=(1, 1))
    if drop:
        x, y = pts[-1]
        r = w * .72
        shape(c, [(x, y - r * .4), (x + r, y + r * .5), (x + r * .55, y + r * 1.25), (x - r * .55, y + r * 1.25), (x - r, y + r * .5)],
              BLOOD, [([(x + r * .1, y + r * .5), (x + r * .9, y + r * .6), (x + r * .5, y + r * 1.2), (x, y + r * 1.2)], BLOOD_LO)], 6)


def gash(c, pts, w=16):
    """An open cut: dark inside, red lips."""
    stroke(c, pts, w + 8)
    stroke(c, pts, w, col=BLOOD)
    stroke(c, pts, w * .4, col=BLOOD_LO)


# ---------- 63-scars

def claw(c, level):
    """Three rakes down the cheek, fresh."""
    for k in range(3):
        x0, y0 = 566 + k * 30, 470 + k * 8
        P = [(x0, y0), (x0 + 22, y0 + 60), (x0 + 30, y0 + 130 - k * 14)]
        gash(c, P, 12 - k)
    trickle(c, [(626, 600), (630, 640), (628, 676)], 9)


def brow_cut(c, level):
    """Split open over the near brow; it runs down past the eye."""
    gash(c, [(470, 372), (520, 360), (572, 372)], 15)
    trickle(c, [(574, 378), (598, 410), (604, 470), (600, 540)], 12)
    trickle(c, [(520, 372), (522, 386)], 9, drop=False)


def split_lip(c, level):
    """A split at the mouth's corner, blood down the chin into the beard."""
    gash(c, [(452, 682), (468, 668), (476, 650)], 12)
    trickle(c, [(462, 690), (470, 726), (466, 770), (470, 800)], 11)


def nosebleed(c, level):
    """From the near nostril, over the lip, off the chin."""
    trickle(c, [(332, 630), (338, 664), (330, 706), (336, 744), (332, 778)], 13)
    trickle(c, [(270, 640), (266, 672), (270, 700)], 9)


def stitched(c, level):
    """An old scar through the near brow and down the cheek, stitched."""
    for P in ([(548, 330), (540, 360), (536, 388)], [(536, 478), (540, 520), (552, 566)]):
        stroke(c, P, 16, col=WOUND)
        stroke(c, P, 9, col=SCAR)
        L = curve(P)
        for j in range(4, len(L) - 2, 9):
            x, y = L[j]
            stroke(c, [(x - 13, y - 3), (x + 13, y + 3)], 6)


def plaster(c, level):
    """A plaster across the nose bridge, a spot of blood through it."""
    P = [(330, 556, 1), (414, 520, 1), (428, 552, 1), (344, 590, 1)]
    shape(c, P, '#e9c19a', [([(330, 570), (420, 534), (428, 552), (344, 590)], '#cf9d72')], 10)
    shape(c, ell(380, 556, 16, 12, -22), '#f3dcc4', [], 0)
    c.o.append(f'<path d="{d(curve(ell(382, 556, 9, 7, -22), True))}" fill="{BLOOD}" opacity=".85"/>')
    for x, y in ((348, 566), (358, 562), (404, 540), (414, 536)):
        shape(c, ell(x, y, 2.6, 2.6), '#b98a62', [], 0)


SCARS = {'claw': claw, 'brow-cut': brow_cut, 'split-lip': split_lip, 'nosebleed': nosebleed, 'stitched': stitched,
         'plaster': plaster}
SCAR_WEIGHTS = {'stitched': 16, 'plaster': 14, 'brow-cut': 12, 'claw': 10, 'split-lip': 10, 'nosebleed': 9}


# ---------- 15-gear

def ice_axe(c, level):
    """An ice axe over the right shoulder: shaft down behind the back, head up."""
    shaft = [(900, 520), (870, 700), (830, 950)]
    stroke(c, shaft, 34, taper=(0, 0))
    stroke(c, shaft, 20, col=WOOD, taper=(0, 0))
    stroke(c, [(894, 560), (872, 690)], 6, col=lighten(WOOD, .3), taper=(1, 1))
    # the head: a long pick reaching out, an adze back
    shape(c, [(878, 510, 1), (950, 470), (996, 446, 1), (956, 496), (916, 542, 1), (868, 550, 1), (816, 566), (776, 562, 1),
              (796, 532), (846, 514)], STEEL, [([(868, 550), (916, 542), (956, 496), (986, 462), (936, 530), (880, 560)], STEEL_LO)], 13)
    stroke(c, [(800, 540), (868, 524)], 7, col=STEEL_HI)
    stroke(c, [(900, 500), (950, 474)], 6, col=STEEL_HI)
    shape(c, ell(898, 524, 9, 9), '#3a3d45', [], 6)
    # the leash, round the shaft
    stroke(c, [(888, 600), (858, 640), (870, 690)], 14)
    stroke(c, [(888, 600), (858, 640), (870, 690)], 7, col='#d8452f')


def skis(c, level):
    """A pair of skis over the right shoulder, tips curling up."""
    for k, col in ((0, '#d8452f'), (1, '#e9e3d6')):
        dx = k * 30
        P = [(872 + dx, 470), (884 + dx, 500), (880 + dx, 620), (852 + dx, 950)]
        stroke(c, P, 40, taper=(0, 0))
        stroke(c, P, 26, col=col, taper=(0, 0))
        stroke(c, [(880 + dx, 520), (874 + dx, 640)], 6, col='#ffffff' if k == 0 else '#c6ff1a', taper=(1, 1))
    # the strap holding them
    shape(c, [(840, 640, 1), (944, 652, 1), (940, 680, 1), (836, 668, 1)], '#2b2a33', [], 9)
    shape(c, [(884, 642, 1), (902, 644, 1), (900, 676, 1), (882, 674, 1)], STEEL, [], 6)


def rope_coil(c, level):
    """A coiled climbing rope slung on the right shoulder."""
    cx, cy = 876, 640
    for k, (rx, ry) in enumerate(((100, 132), (86, 118), (72, 104))):
        P = ell(cx - k * 6, cy + k * 4, rx, ry, -18, 24)
        stroke(c, P, 30, closed=True)
        stroke(c, P, 18, col=['#f2b91d', '#e2662b', '#f2b91d'][k], closed=True)
    for a in np.linspace(.2, 6, 9):
        x, y = cx + math.cos(a) * 100, cy + math.sin(a) * 132
        stroke(c, [(x - 6, y - 6), (x + 6, y + 6)], 5)
    shape(c, [(846, 500, 1), (910, 494, 1), (916, 546, 1), (842, 552, 1)], '#2b2a33', [], 9)


GEAR = {'ice-axe': ice_axe, 'skis': skis, 'rope-coil': rope_coil}
GEAR_WEIGHTS = {'ice-axe': 14, 'rope-coil': 10, 'skis': 8}


# ---------- 66-snow

def _lumps(c, edge, depth, seed):
    """Snow lying on an edge (left to right): a lumpy top, a flat seat, an icicle or two."""
    r = random.Random(seed)
    L = curve(edge)
    n = len(L)
    top = []
    for j in range(0, n, 3):
        x, y = L[j]
        u = j / max(1, n - 1)
        h = depth * (math.sin(math.pi * u) ** .45) * (1 + .3 * math.sin(j * .55 + seed) * math.sin(j * .21 + 1))
        top.append((x, y - h))
    base = [tuple(p) for p in L[::3]]
    P = top + base[::-1]
    shape(c, P, SNOW, [([(x, y + depth * .35) for x, y in top] + base[::-1], SNOW_LO)], 11)
    for j in (n // 3, 2 * n // 3):
        x, y = L[j]
        ln = r.uniform(18, 34)
        shape(c, [(x - 8, y - 2), (x + 8, y - 2), (x + 1, y + ln, 1)], '#e3f1fb', [], 6)


def _horn_snow(c, seed):
    C, out, inn, W = R.near_horn()[:4]
    n = len(C)
    edge = [tuple(out[j] + (0, 4)) for j in range(int(n * .42), int(n * .8), 8)]
    _lumps(c, edge, 38, seed)


def _shoulder_snow(c, seed):
    _lumps(c, [(112, 950), (176, 880), (248, 834), (312, 810)], 46, seed)
    _lumps(c, [(752, 770), (820, 792), (876, 830), (918, 872)], 40, seed + 1)


FLAKES = [(120, 120, 16, 1), (214, 236, 9, 0), (88, 338, 12, 0), (300, 140, 10, 0), (176, 470, 18, 1), (104, 556, 8, 0),
          (752, 290, 9, 0), (930, 250, 16, 1), (904, 430, 10, 0), (380, 70, 8, 0), (252, 382, 7, 0), (960, 600, 12, 0),
          (60, 210, 7, 0), (330, 260, 6, 0)]


def _flurry(c):
    for x, y, r, star in FLAKES:
        if star:
            for k in range(3):
                a = k * math.pi / 3 + .3
                P = [(x - math.cos(a) * r * 1.5, y - math.sin(a) * r * 1.5), (x + math.cos(a) * r * 1.5, y + math.sin(a) * r * 1.5)]
                stroke(c, P, 12, taper=(0, 0))
            for k in range(3):
                a = k * math.pi / 3 + .3
                P = [(x - math.cos(a) * r * 1.5, y - math.sin(a) * r * 1.5), (x + math.cos(a) * r * 1.5, y + math.sin(a) * r * 1.5)]
                stroke(c, P, 5, col='#ffffff', taper=(0, 0))
        else:
            shape(c, ell(x, y, r, r), '#ffffff', [([(x + r * .1, y + r * .2), (x + r, y), (x, y + r)], '#dbe8f2')], max(5, r * .55))


def snowcap(c, level):
    _horn_snow(c, 3)
    _shoulder_snow(c, 5)


def flurry(c, level):
    _flurry(c)
    _horn_snow(c, 7)


def blizzard(c, level):
    _flurry(c)
    _horn_snow(c, 9)
    _shoulder_snow(c, 11)


SNOW_OPTS = {'snowcap': snowcap, 'flurry': flurry, 'blizzard': blizzard}
SNOW_WEIGHTS = {'snowcap': 12, 'flurry': 10, 'blizzard': 5}

"""The Last Hut: an alpine ibex, three-quarter bust facing left.

One rig, cut into the slots the page stacks (art/ibex/art.toml):
10-back the far horn, 20-outfit, 30-splat, 40-neck, 50-collar, 60-head
(ears, beard, face, near horn), 70-headwear. Everything stays inside
x 45..955 and y >= 45; only the outfit runs off the bottom edge.

Each skin is a member of its own: fur, horns, beard, expression and what it
chews. At Molten (level 4) the same member is charred by the acid, its own
fur still under the ember, with glowing cracks.
"""
import math
import random

import numpy as np

from pen import (ACID, ACID_HI, ACID_LO, FLOOR, INK, LINE, OUT, Doc, blend, char, coat, cord, drop, ell, ell_d, fill,
                 fissures, glow_eye, inked_cord, mix, path, rim_glow, sample, shape, sparks, splash, stroke)

FLOORW = FLOOR
EMBER, CHAR, CRACK = '#e4572a', '#2a1008', '#ffd04a'
# each skin burns its own way: ember, ash, coal, amber, crimson, and the
# colour of the fire in its cracks
HEAT = ['#e4572a', '#5d4b46', '#3a2622', '#c8661a', '#b4201a']
CORE = ['#ffc23a', '#fff2c8', '#ff7a22', '#ffe14a', '#ff9a3a']

# skin: fur, horn, beard, eye colour, expression, what it chews, what it wears
SKINS = [
    dict(fur='#a5774c', horn='#b49867', beard='#5e4430', eye='#f0b93a', face='smug', chew='edelweiss', tag=False),
    dict(fur='#e6dccb', horn='#a8977a', beard='#bfb19a', eye='#e8a53a', face='grin', chew='straw', tag=False),
    dict(fur='#6e6a70', horn='#9c8a66', beard='#3f3b42', eye='#f2c94c', face='fierce', chew=None, tag=True),
    dict(fur='#d8ae62', horn='#8f7a55', beard='#9a6e3a', eye='#e9a23a', face='sly', chew='gentian', tag=False),
    dict(fur='#4d2d22', horn='#c4ad84', beard='#1f120d', eye='#f4c542', face='wink', chew='straw', tag=True),
]


def look(skin, level=0):
    s = dict(SKINS[int(skin)])
    f = s['fur']
    s.update(lo=mix(f, -.24), lo2=mix(f, -.46), hi=mix(f, .3), muzzle=mix(f, .38), molten=level >= 4)
    if level >= 4:
        # charred: the member's own fur under the ember, darker than it was
        m = char(f, HEAT[int(skin)], f)
        core = CORE[int(skin)]
        s.update(fur=m, lo=blend(m, CHAR, .42), lo2=blend(m, CHAR, .7), hi=blend(m, core, .45), core=core,
                 muzzle=blend(s['muzzle'], '#5a2a18', .62), horn=blend(s['horn'], '#2b211c', .72),
                 beard=blend(s['beard'], '#1d0f0a', .55))
    return s


# ---------- shared geometry

HEAD = [(402, 318), (470, 292), (556, 298), (628, 336), (668, 408), (670, 500), (634, 588), (574, 664),
        (522, 724), (462, 766), (384, 782), (300, 772), (244, 742), (222, 698), (226, 640), (256, 566),
        (294, 492), (328, 414), (360, 352)]
MUZZLE = [(222, 694), (226, 640), (252, 598), (302, 578), (382, 582), (452, 614), (484, 664), (476, 718), (436, 758),
          (366, 776), (294, 768), (244, 738)]
NOSE = [(222, 650), (232, 610), (266, 594), (302, 604), (306, 634), (282, 656), (244, 664)]
NECK = [(452, 640), (628, 520), (690, 600), (730, 720), (764, 826), (712, 872), (560, 886), (420, 866), (400, 760)]
B = [(56, 1012, 1), (66, 940), (104, 872), (196, 812), (330, 778), (520, 766), (700, 776), (830, 818), (912, 884),
     (944, 960), (946, 1012, 1)]
EYE_N = (520, 448, 46, 41)   # near eye: x, y, rx, ry
EYE_F = (362, 452, 29, 31)
NEAR_HORN = [(572, 336), (578, 240), (614, 164), (686, 116), (776, 104), (850, 126), (902, 170)]
FAR_HORN = [(466, 318), (462, 244), (490, 178), (550, 136), (620, 128), (672, 150), (704, 186)]


def cracks(doc, rnd, box, n, w=LINE):
    """Fissures in charred fur, glowing from inside: long, gently bent, a
    branch or two, an ember halo under a hot core."""
    x0, y0, x1, y1 = box
    for _ in range(n):
        x, y = rnd.uniform(x0, x1), rnd.uniform(y0, y1)
        a = rnd.uniform(1.2, 1.9)
        P = [(x, y)]
        for _ in range(3):
            a += rnd.uniform(-.5, .5)
            x += math.cos(a) * 26
            y += math.sin(a) * 26
            P.append((x, y))
        br = [P[1], (P[1][0] + 22 * math.cos(a + 1), P[1][1] + 22 * math.sin(a + 1))]
        for p in (P, br):
            stroke(doc, p, w * 2.4, '#ff7a22', (1, 1))
            stroke(doc, p, w * .95, CRACK, (1, 1))


def specks(doc, rnd, box, n):
    x0, y0, x1, y1 = box
    for _ in range(n):
        fill(doc, ell_d(rnd.uniform(x0, x1), rnd.uniform(y0, y1), 5, 5), CRACK)


def horn(doc, C, w0, col, ridges, acid=False):
    """A scimitar horn along C, base to tip, knuckled on its front edge."""
    L = sample(C, False, 2)
    m = len(L)
    T = np.gradient(L, axis=0)
    T /= np.hypot(T[:, 0], T[:, 1])[:, None]
    N = np.c_[-T[:, 1], T[:, 0]]
    t = np.linspace(0, 1, m)
    W = w0 * (1 - t) ** .72 + 14
    bump = np.abs(np.sin(t ** .85 * math.pi * ridges)) ** .7 * .16 * W * (t < .86)
    front = L - N * (W / 2 + bump)[:, None]
    back = L + N * (W / 2)[:, None]
    P = [tuple(p) for p in np.vstack([front[::4], back[::-4]])]
    lo, lo2, hi = mix(col, -.28), mix(col, -.5), mix(col, .32)
    groove = [tuple(p) for p in (L + N * (W * .18)[:, None])[::6]]

    def marks():
        # the back half in shade, a groove down its length
        stroke(doc, groove, LINE * 1.6, lo, (2, 1))
        for k in range(1, ridges):
            i = min(m - 1, int(m * (k / ridges) ** (1 / .85)))
            if t[i] > .82:
                continue
            a = front[i] + N[i] * 2
            b = L[i] + N[i] * W[i] * .34
            stroke(doc, [tuple(a), tuple((a + b) / 2 + T[i] * 6), tuple(b)], LINE, INK, (2, 1))
            stroke(doc, [tuple(a + T[i] * 9 + N[i] * 6), tuple((a + b) / 2 + T[i] * 14)], LINE * .9, hi, (1, 1))
    d = 'M' + 'L'.join('%.1f %.1f' % p for p in P) + 'Z'
    shape(doc, None, col, lo, hi, (18, 10), marks, d=d)
    return front, back, L, W


# ---------- 10-back: the far horn

def back(skin, level):
    s = look(skin, level)
    doc = Doc()
    if s['molten']:
        f0, b0, _, _ = horn(Doc(), FAR_HORN, 80, s['horn'], 6)
        rim_glow(doc, 'M' + 'L'.join('%.1f %.1f' % tuple(p) for p in np.vstack([f0[::4], b0[::-4]])) + 'Z', s['core'])
    front, back_, L, W = horn(doc, FAR_HORN, 80, mix(s['horn'], -.12), 6)
    if level >= 3:
        # the acid ran down the far horn too
        n = len(L)
        seg = front[int(n * .4):int(n * .78):4]
        top = [tuple(p - (0, 4)) for p in seg]
        xs = [p[0] for p in top]
        k = 1.5 if level >= 4 else 1
        coat(doc, top, 30, [(xs[0] + (xs[-1] - xs[0]) * .55, 110 * k, 44, 18, -6)], random.Random(4))
    return doc


# ---------- 40-neck

def neck(skin, level):
    s = look(skin, level)
    doc = Doc()

    def marks():
        for x0, y0, l in ((560, 620, 70), (610, 690, 80), (520, 720, 70), (660, 780, 70), (590, 800, 60), (470, 790, 60)):
            stroke(doc, [(x0, y0), (x0 + 12, y0 + l * .5), (x0 + 30, y0 + l)], LINE, s['lo2'], (1, 1))
        if s['molten']:
            fissures(doc, random.Random(21 + int(skin)), (500, 640, 690, 760), 3, s['core'])
    if s['molten']:
        rim_glow(doc, path(NECK), s['core'])
    shape(doc, NECK, s['lo'], s['lo2'], s['fur'], (40, 14), marks)
    return doc


# ---------- 60-head

def _eye(doc, s, x, y, rx, ry, near, lit, face):
    """An open eye: white all round an amber iris, a goat's level pupil."""
    if face == 'wink' and near and not lit:
        # shut tight, laughing
        stroke(doc, [(x - rx * 1.05, y + ry * .1), (x, y - ry * .55), (x + rx * 1.05, y + ry * .05)], OUT, INK, (1, 1))
        stroke(doc, [(x - rx * .7, y + ry * .55), (x - rx * .1, y + ry * .75)], LINE, s['lo2'], (1, 1))
        return
    # where it looks: smug at you, sly off to the front
    look_x = {'smug': .02, 'sly': -.32, 'fierce': -.1}.get(face, -.14 if near else -.2)
    look_y = {'smug': .1}.get(face, .06)

    def inner():
        if lit:
            glow_eye(doc, x - rx * .05, y + ry * .05, min(rx, ry) * .82)
            return
        ir = min(rx, ry) * .62
        ix, iy = x + rx * look_x, y + ry * look_y
        fill(doc, ell_d(ix, iy, ir, ir), s['eye'])
        fill(doc, ell_d(ix + ir * .12, iy + ir * .2, ir * .86, ir * .78), mix(s['eye'], -.2))
        fill(doc, ell_d(ix - ir * .05, iy - ir * .05, ir * .8, ir * .74), s['eye'])
        pw, ph = ir * .78, ir * .3
        doc.add(f'<rect x="{ix - pw:.1f}" y="{iy - ph:.1f}" width="{pw * 2:.1f}" height="{ph * 2:.1f}" rx="{ph:.1f}" fill="{INK}"/>')
        fill(doc, ell_d(ix - ir * .4, iy - ir * .42, max(ir * .26, 5.5), max(ir * .26, 5.5)), '#ffffff')
    d = ell_d(x, y, rx, ry)
    shape(doc, None, '#fffaf0' if not lit else INK, '#e6dccb' if not lit else None, None, (10, 0), marks=inner, w=OUT * .9, d=d)


BROWS = {  # near brow, far brow
    'smug': ([(-54, -66), (0, -92), (58, -80)], [(-32, -52), (2, -58), (30, -52)]),
    'grin': ([(-54, -58), (0, -76), (56, -66)], [(-32, -54), (2, -66), (30, -58)]),
    'fierce': ([(-56, -52), (-4, -70), (56, -84)], [(-34, -74), (4, -62), (32, -50)]),
    'sly': ([(-56, -60), (0, -70), (56, -58)], [(-32, -62), (2, -72), (30, -60)]),
    'wink': ([(-54, -50), (0, -66), (58, -58)], [(-32, -56), (2, -68), (30, -60)]),
}


def _brows(doc, s, face):
    n, f = BROWS[face]
    x, y = EYE_N[:2]
    fx, fy = EYE_F[:2]
    stroke(doc, [(x + a, y + b) for a, b in n], 30, s['lo2'], (1, 2))
    stroke(doc, [(fx + a, fy + b) for a, b in f], 24, s['lo2'], (1, 2))


def _mouth(doc, s, face):
    lo2 = s['lo2']
    if face == 'grin':
        d = path([(262, 700, 1), (330, 716), (410, 712), (462, 680, 1), (446, 740), (380, 764), (300, 752)])
        def teeth():
            fill(doc, path([(262, 700), (340, 718), (420, 712), (462, 682), (456, 706), (380, 726), (300, 722)]), '#f7efdc')
            fill(doc, path([(300, 748), (360, 760), (420, 748), (400, 772), (330, 772)]), '#c4545a')
        shape(doc, None, '#3b1d1c', marks=teeth, w=LINE * 1.2, d=d)
    elif face == 'fierce':
        # a bared, lopsided grin
        d = path([(300, 704, 1), (380, 712), (450, 690, 1), (430, 730), (370, 742)])
        shape(doc, None, '#3b1d1c', marks=lambda: fill(doc, path([(300, 704), (380, 714), (450, 692), (440, 712), (380, 726), (320, 718)]), '#f7efdc'),
              w=LINE * 1.2, d=d)
        stroke(doc, [(234, 704), (300, 706)], LINE * 1.2, INK, (1, 0))
    elif face == 'sly':
        # shut, one corner pulled back and up
        stroke(doc, [(234, 706), (300, 714), (380, 714), (436, 698), (468, 668)], LINE * 1.3, INK, (1, 1))
        stroke(doc, [(452, 660), (472, 670), (480, 690)], LINE, INK, (1, 1))
    else:
        # a contented chew, corners up
        stroke(doc, [(234, 702), (290, 712), (370, 714), (440, 700), (466, 680)], LINE * 1.3, INK, (1, 1))
        stroke(doc, [(456, 672), (474, 686), (476, 704)], LINE, INK, (1, 1))
    stroke(doc, [(318, 752), (360, 758), (398, 750)], LINE, lo2, (1, 1))


def _chew(doc, what, molten):
    if not what:
        return
    stem = [(238, 702), (200, 690), (160, 664), (138, 640)]
    if molten:
        # burnt down to a smouldering stub
        stem = stem[:2] + [(176, 676)]
        stroke(doc, stem, 18, INK, (0, 0))
        stroke(doc, stem, 9, '#3a2a20', (0, 0))
        fill(doc, ell_d(178, 676, 9, 9), CRACK)
        return
    stroke(doc, stem, 18, INK, (0, 0))
    stroke(doc, stem, 9, '#e3c46b' if what == 'straw' else '#7f9a4f', (0, 0))
    if what == 'straw':
        stroke(doc, [(174, 674), (142, 666), (116, 648)], 14, INK, (0, 1))
        stroke(doc, [(174, 674), (142, 666), (116, 648)], 7, '#f0d98a', (0, 1))
        return
    x, y = 132, 628
    if what == 'gentian':
        # a blue alpine trumpet, open to the sky
        shape(doc, [(110, 650), (98, 592, 1), (120, 606), (132, 580, 1), (146, 606), (168, 594, 1), (156, 650), (134, 664)],
              '#2f5fd0', '#1d3d92', '#6f97f0', (10, 6), w=LINE)
        fill(doc, ell_d(133, 612, 9, 5), '#f2e36a')
        return
    for k in range(9):
        a = k * 2 * math.pi / 9 + .3
        q = 62 if k % 2 == 0 else 50
        P = [(x + math.cos(a - .5) * 12, y + math.sin(a - .5) * 12), (x + math.cos(a - .2) * q * .62, y + math.sin(a - .2) * q * .62),
             (x + math.cos(a) * q, y + math.sin(a) * q, 1), (x + math.cos(a + .2) * q * .62, y + math.sin(a + .2) * q * .62),
             (x + math.cos(a + .5) * 12, y + math.sin(a + .5) * 12)]
        shape(doc, P, '#f8f4ea', '#d9d2c0', None, (10, 0), w=LINE)
    fill(doc, ell_d(x, y, 20, 20), INK)
    for dx, dy in ((0, 0), (-9, 5), (9, 6), (2, -9), (-6, -6)):
        fill(doc, ell_d(x + dx, y + dy, 8, 8), '#f2cf28')


# The acid on the head by level, cumulative. Drips are (x, length, foot,
# stream, sway): two or three per pour, lengths about 3:1, bent toward the
# front as they cross the brow, and kept off the eyes (far 333..391, near
# 474..566) and the mouth.
CROWN_TOP = [(326, 446), (340, 380), (372, 330), (420, 300), (486, 284), (556, 290), (626, 324), (666, 392), (680, 452)]
# three pours per level, the skin picks one: where the gob landed, which
# eye it reaches
CROWN = {
    2: [(24, [(432, 64, 52, 21, -8), (604, 150, 60, 24, -18)]),
        (26, [(410, 130, 56, 22, -14), (640, 70, 50, 20, -8)]),
        (22, [(330, 90, 50, 20, -8), (596, 110, 56, 22, -16)])],
    3: [(36, [(424, 190, 60, 24, -24), (606, 230, 62, 25, -30), (654, 80, 50, 20, -8)]),
        (38, [(330, 160, 56, 22, -18), (430, 90, 52, 21, -10), (600, 260, 64, 26, -34)]),
        (34, [(420, 250, 62, 25, -30), (640, 140, 54, 22, -16)])],
    4: [(46, [(332, 110, 54, 22, -10), (426, 250, 64, 26, -30), (608, 300, 66, 27, -40), (656, 120, 52, 21, -10)]),
        (48, [(336, 220, 60, 24, -26), (430, 120, 54, 22, -14), (600, 330, 68, 28, -44)]),
        (44, [(420, 300, 66, 27, -38), (596, 180, 60, 24, -24), (652, 260, 60, 24, -30)])],
}


def _horn_acid(doc, front, L, W, level, d, variant=0):
    """The near horn catches the first of it, along the top of its arc."""
    n = len(L)
    if level == 1:
        x, y = front[int(n * .55)]
        splash(doc, x + 2, y + 18, 34, random.Random(11), run=0, beads=3)
        return
    a, b = {2: (.44, .72), 3: (.36, .8), 4: (.26, .86)}[level]
    shift = (0, -.06, .05)[variant]
    a, b = a + shift, min(.9, b + shift)
    seg = front[int(n * a):int(n * b):4]
    top = [tuple(p - (0, 5)) for p in seg]
    thick = float(np.mean(W[int(n * a):int(n * b)])) * {2: .5, 3: .8, 4: 1.0}[level]
    xs = [p[0] for p in top]
    lens = {2: (90,), 3: (170, 60), 4: (230, 80, 140)}[level]
    drips = [(xs[0] + (xs[-1] - xs[0]) * f, l, 50, 20, -6) for f, l in zip(((.5, .2, .84), (.3, .7, .9), (.62, .25, .8))[variant], lens)]
    coat(doc, top, thick, drips, random.Random(level + 20), on=d)


def head(skin, level):
    s = look(skin, level)
    molten, face = s['molten'], s['face']
    doc = Doc()
    fur, lo, lo2, hi = s['fur'], s['lo'], s['lo2'], s['hi']
    rnd = random.Random(int(skin) * 13 + 5)
    # far ear, behind the head
    shape(doc, [(368, 372), (300, 340), (226, 330, 1), (250, 376), (318, 410), (376, 414)], lo, lo2, None, (16, 0))
    # beard, growing from under the chin (the head's line covers its root)
    def beard_marks():
        for p in ([(352, 800), (350, 860), (362, 910)], [(392, 802), (396, 870), (390, 924)], [(430, 796), (432, 850), (420, 900)]):
            stroke(doc, p, LINE, mix(s['beard'], .25), (1, 1))
        if molten:
            fissures(doc, rnd, (350, 800, 440, 850), 1, s['core'])
    shape(doc, [(316, 740), (318, 830), (336, 892), (352, 942, 1), (380, 906), (398, 950, 1), (420, 900), (446, 922, 1), (462, 850), (478, 740)],
          s['beard'], mix(s['beard'], -.3), None, (18, 0), beard_marks)
    # the head
    hd = path(HEAD)
    def fur_marks():
        for _ in range(14):
            x, y = rnd.uniform(566, 650), rnd.uniform(340, 560)
            stroke(doc, [(x, y), (x - 6, y + 18), (x - 9, y + 38)], LINE, lo, (1, 1))
        for x0, y0 in ((470, 600), (520, 640), (560, 600), (430, 640)):
            stroke(doc, [(x0, y0), (x0 - 8, y0 + 20), (x0 - 12, y0 + 40)], LINE, lo, (1, 1))
        # the bony ridge of the face, lit
        fill(doc, path([(330, 470), (360, 400), (410, 380), (430, 470), (410, 560), (360, 600), (300, 590)]), hi)
        if molten:
            # charred toward the neck, cracks glowing through
            fill(doc, path([(560, 300), (700, 360), (700, 620), (560, 760), (470, 790), (520, 640), (600, 500)]), lo)
            fissures(doc, rnd, (560, 360, 640, 560), 3, s['core'])
            fissures(doc, rnd, (300, 480, 360, 540), 1, s['core'])
    if molten:
        rim_glow(doc, hd, s['core'])
    shape(doc, HEAD, fur, lo, hi, (30, 14), fur_marks)
    # muzzle: longer, tapering to a dark nose with nostrils turned to the side
    shape(doc, MUZZLE, s['muzzle'], mix(s['muzzle'], -.2), None, (22, 0), w=0)
    stroke(doc, [(302, 582), (382, 586), (452, 616), (484, 664)], LINE, lo2, (1, 1))
    nose = mix(s['muzzle'], -.62)
    shape(doc, NOSE, nose, mix(nose, -.35), mix(nose, .25), (10, 8), w=LINE * 1.2)
    stroke(doc, [(250, 620), (260, 632), (254, 646)], 13, INK, (2, 1))
    stroke(doc, [(286, 614), (292, 626)], 10, INK, (2, 1))
    stroke(doc, [(286, 660), (290, 682), (284, 698)], LINE, INK, (1, 1))
    _mouth(doc, s, face)
    # eyes and brows
    lit = level >= 3
    _eye(doc, s, *EYE_F, False, molten, face)
    _eye(doc, s, *EYE_N, True, lit, face)
    _brows(doc, s, face)
    stroke(doc, [(400, 480), (388, 536), (396, 572)], LINE, lo2, (1, 1))
    stroke(doc, [(472, 512), (520, 524), (566, 508)], LINE, lo2, (1, 1))
    # forelock: three irregular tufts between the horns
    for (x, y), (dx, dy), w in (((418, 300), (-18, 84), 34), ((462, 292), (-4, 104), 40), ((506, 294), (12, 70), 30)):
        stroke(doc, [(x, y), (x + dx * .4 + 6, y + dy * .5), (x + dx, y + dy)], w + OUT, INK, (2, 1))
        stroke(doc, [(x, y), (x + dx * .4 + 6, y + dy * .5), (x + dx, y + dy)], w, lo2, (2, 1))
    # near ear, and its tag
    shape(doc, [(628, 384), (718, 336), (852, 334, 1), (828, 398), (746, 448), (650, 456)], fur, lo, None, (16, 0),
          lambda: fill(doc, path([(660, 414), (740, 372), (826, 350), (786, 404), (712, 434)]), lo2 if molten else '#d99a8a'))
    if s['tag']:
        shape(doc, [(780, 408, 1), (816, 404, 1), (824, 470, 1), (800, 486, 1), (776, 472, 1)], '#f2c21d', '#c4970f', '#ffe27a', (8, 6), w=LINE)
        fill(doc, ell_d(798, 420, 7, 7), INK)
        stroke(doc, [(788, 446), (812, 444)], FLOOR, mix('#f2c21d', -.45), (0, 0))
    # near horn, in front
    if molten:
        doc.add('<g id="rim"></g>')
        mark = len(doc.body)
    front, back_, L, W = horn(doc, NEAR_HORN, 108, s['horn'], 7)
    horn_d = 'M' + 'L'.join('%.1f %.1f' % tuple(p) for p in np.vstack([front[::4], back_[::-4]])) + 'Z'
    if molten:
        # the horn's rim, lit by the fire, under the horn; its tip still glowing
        doc.body.insert(mark, f'<path d="{horn_d}" fill="none" stroke="{s["core"]}" stroke-width="{OUT + 12}" stroke-linejoin="round"/>')
        tip = [tuple(p) for p in np.vstack([front[-28::4], back_[::-1][:28:4]])]
        fill(doc, 'M' + 'L'.join('%.1f %.1f' % p for p in tip) + 'Z', s['core'])
        fissures(doc, random.Random(31 + int(skin)), (620, 150, 700, 200), 1, s['core'])
        sparks(doc, random.Random(7 + int(skin)), (640, 60, 940, 200), 5, s['core'])
    _chew(doc, s['chew'], molten)
    # the acid
    if level >= 1:
        _horn_acid(doc, front, L, W, level, horn_d, int(skin) % 3)
    if level >= 2:
        thick, drips = CROWN[level][int(skin) % 3]
        coat(doc, CROWN_TOP, thick, drips, random.Random(level * 7 + int(skin)), on=hd)
    if level >= 3:
        # off the chin, onto the beard
        coat(doc, [(300, 772), (344, 786), (400, 790), (452, 774)], 16 if level == 3 else 24,
             [(350, 70 if level == 3 else 110, 46, 19, -4)] + ([(426, 150, 50, 21, -6)] if level >= 4 else []),
             random.Random(9))
    if level >= 4:
        drop(doc, 712, 690, 13)
    return doc


# ---------- 20-outfit and 50-collar

def _body(doc, col, lo, hi, marks):
    shape(doc, B, col, lo, hi, (46, 18), marks)


def knit(doc):
    col, red, navy = '#efe5cf', '#b5402b', '#284670'
    def marks():
        for y, c in ((892, navy), (966, red)):
            fill(doc, f'M40 {y - 26}H960V{y + 26}H40Z', c)
            for x in range(50, 960, 48):
                fill(doc, path([(x, y - 15, 1), (x + 15, y, 1), (x, y + 15, 1), (x - 15, y, 1)]), col)
        for y in (862, 922, 996):
            for x in range(74, 960, 48):
                fill(doc, ell_d(x, y, 6, 6), navy if y != 922 else red)
        fill(doc, path([(820, 800), (960, 900), (960, 1050), (840, 1050), (880, 920)]), INK, ' opacity=".18"')
    _body(doc, col, mix(col, -.16), '#fffaf0', marks)


def knit_collar(doc):
    red = '#b5402b'
    P = [(410, 812), (440, 770), (560, 800), (690, 794), (780, 744), (812, 790), (804, 858), (690, 892), (540, 894), (430, 870)]
    def marks():
        for x in range(450, 800, 34):
            stroke(doc, [(x, 806), (x + 4, 846), (x + 2, 884)], LINE, mix(red, -.3), (1, 1))
    shape(doc, P, red, mix(red, -.3), mix(red, .25), (24, 10), marks)


def loden(doc):
    col = '#55703f'
    def marks():
        # the front edge and its horn toggles
        stroke(doc, [(500, 780), (520, 900), (530, 1010)], LINE * 1.3, mix(col, -.4), (0, 0))
        for y in (870, 950):
            inked_cord(doc, [(472, y), (548, y + 4)], 14, '#efe4c8')
        # piping
        stroke(doc, [(120, 900), (250, 840), (420, 800)], LINE, '#c43b2c', (1, 1))
        stroke(doc, [(880, 900), (780, 830), (640, 800)], LINE, '#c43b2c', (1, 1))
    _body(doc, col, mix(col, -.3), mix(col, .25), marks)


def loden_collar(doc):
    col = '#3f552d'
    for P in ([(398, 820), (432, 760), (520, 790), (560, 880, 1), (480, 920, 1), (404, 880)],
              [(740, 760), (800, 720), (840, 790), (800, 868, 1), (700, 888, 1), (654, 850)]):
        shape(doc, P, col, mix(col, -.3), mix(col, .25), (18, 8))
    # a red neckerchief knotted at the throat
    shape(doc, [(540, 812), (620, 806), (690, 820), (650, 868), (600, 904, 1), (560, 870)], '#c43b2c', '#8e2519', '#e86a52', (14, 6))


def rope(doc):
    col, dk = '#a83a2e', '#5a1a14'
    def marks():
        # a flannel check: dark bands both ways, crossing darker
        for x in range(30, 980, 76):
            fill(doc, f'M{x} 740h30v320h-30Z', dk, ' opacity=".5"')
        for y in range(792, 1040, 76):
            fill(doc, f'M30 {y}h960v30h-960Z', dk, ' opacity=".5"')
        for x in range(30, 980, 76):
            stroke(doc, [(x + 54, 760), (x + 54, 1040)], FLOORW, '#e9c66a', (0, 0))
    _body(doc, col, mix(col, -.25), mix(col, .2), marks)
    # a climbing rope worn across the chest, its twist plain, and a carabiner
    P = [(186, 812), (300, 870), (420, 940), (520, 1012)]
    cord(doc, P, 46, INK)
    cord(doc, P, 30, '#f0a527')
    L = sample(P, False, 3)
    T = np.gradient(L, axis=0)
    T /= np.hypot(T[:, 0], T[:, 1])[:, None]
    N = np.c_[-T[:, 1], T[:, 0]]
    for i in range(4, len(L) - 2, 9):
        a, b = L[i] + N[i] * 14 - T[i] * 8, L[i] - N[i] * 14 + T[i] * 8
        stroke(doc, [tuple(a), tuple(b)], 9, '#2f8f8a', (0, 0))
    for i in range(8, len(L) - 2, 18):
        a, b = L[i] + N[i] * 15, L[i] - N[i] * 15
        stroke(doc, [tuple(a), tuple(b)], FLOORW, mix('#f0a527', -.45), (0, 0))
    cord(doc, ell(300, 900, 26, 40, -20, 18), 26, INK, True)
    cord(doc, ell(300, 900, 26, 40, -20, 18), 12, '#c9ccd3', True)


def rope_collar(doc):
    tee, col = '#efe8da', '#8e2e24'
    shape(doc, [(408, 836), (446, 790), (560, 822), (700, 812), (790, 760), (818, 812), (790, 870), (680, 896), (540, 898), (440, 880)],
          tee, mix(tee, -.16), None, (14, 0))
    for P in ([(392, 822), (432, 748), (504, 800), (530, 900, 1), (452, 872)],
              [(806, 726), (846, 790), (806, 884, 1), (726, 852), (700, 806)]):
        shape(doc, P, col, mix(col, -.3), mix(col, .2), (14, 8))


def fleece(doc):
    col, yoke = '#2f7c77', '#e7742b'
    def marks():
        fill(doc, path([(40, 930), (200, 840), (420, 820), (620, 822), (820, 840), (960, 920), (960, 700), (40, 700)]), yoke)
        stroke(doc, [(40, 932), (200, 842), (420, 822), (620, 824), (820, 842), (960, 922)], LINE * 1.2, INK, (0, 0))
        # zip down the middle
        stroke(doc, [(560, 830), (566, 920), (570, 1010)], 16, '#d8d4c8', (0, 0))
        stroke(doc, [(560, 830), (566, 920), (570, 1010)], 7, INK, (0, 0))
    _body(doc, col, mix(col, -.3), mix(col, .25), marks)


def fleece_collar(doc):
    col = '#2f7c77'
    P = [(408, 820), (432, 740), (560, 786), (700, 784), (788, 720), (818, 780), (804, 860), (690, 890), (560, 896), (440, 876)]
    def marks():
        stroke(doc, [(566, 790), (566, 896)], 14, '#d8d4c8', (0, 0))
        inked_cord(doc, [(566, 800), (566, 836)], 10, '#d8d4c8')
    shape(doc, P, col, mix(col, -.3), mix(col, .25), (22, 10), marks)


def anorak(doc):
    col, a, b = '#5a4a8e', '#7fd6c2', '#f06e8a'
    def marks():
        fill(doc, path([(40, 940), (240, 850), (560, 830), (840, 852), (960, 930), (960, 880), (840, 808), (560, 790), (240, 810), (40, 900)]), a)
        fill(doc, path([(40, 980), (240, 892), (560, 872), (840, 894), (960, 972), (960, 940), (840, 860), (560, 838), (240, 858), (40, 948)]), b)
        stroke(doc, [(40, 942), (240, 852), (560, 832), (840, 854), (960, 932)], LINE, INK, (0, 0))
        stroke(doc, [(40, 982), (240, 894), (560, 874), (840, 896), (960, 974)], LINE, INK, (0, 0))
    _body(doc, col, mix(col, -.3), mix(col, .25), marks)


def anorak_collar(doc):
    col = '#463874'
    P = [(400, 840), (420, 760), (520, 796), (700, 800), (792, 744), (830, 800), (800, 878), (680, 900), (520, 900), (420, 884)]
    shape(doc, P, col, mix(col, -.3), mix(col, .25), (22, 10))
    for x in (470, 540):
        inked_cord(doc, [(x, 884), (x - 4, 920), (x + 2, 944)], 8, '#f2ece0')
        shape(doc, ell(x + 2, 952, 10, 12), '#f2ece0', w=LINE)


OUTFITS = dict(knit=(knit, knit_collar), loden=(loden, loden_collar), rope=(rope, rope_collar),
               fleece=(fleece, fleece_collar), anorak=(anorak, anorak_collar))


def outfit(name):
    doc = Doc()
    OUTFITS[name][0](doc)
    return doc


def collar(name):
    doc = Doc()
    OUTFITS[name][1](doc)
    return doc


# ---------- 30-splat: the acid that missed, on the shoulders
#
# Three throws, drawn by luck; each adds hits level by level. Bold hits that
# read at 120 px, clear of the patch (x 610..890, y 900..990).

SPLATS = {
    'spray': [(190, 884, 34, 1), (876, 846, 22, 2), (292, 962, 24, 3), (116, 950, 18, 3), (240, 820, 18, 4), (836, 880, 16, 4)],
    'flick': [(866, 846, 30, 1), (150, 930, 26, 2), (262, 862, 22, 3), (336, 936, 18, 3), (106, 862, 18, 4), (214, 950, 16, 4)],
    'spatter': [(284, 900, 30, 1), (130, 884, 22, 2), (872, 846, 20, 3), (216, 966, 18, 3), (336, 836, 18, 4), (104, 960, 16, 4)],
}


def splat(name, level):
    doc = Doc()
    for x, y, q, lv in SPLATS[name]:
        if lv <= level:
            splash(doc, x, y, q * (1 + .1 * (level - lv)), random.Random(x * 7 + y), beads=2)
    return doc


# ---------- 70-headwear, by level
#
# Each hat is its body, the goo, then what must stay on top of the goo (a
# feather, a lens's shine), so the trait reads at every level.

def felt(doc):
    band = '#2b2a33'
    shape(doc, [(394, 286), (420, 186), (494, 144), (590, 156), (640, 236), (642, 290), (520, 306)], '#5f6e3d', '#434f2a', '#7d8f53', (22, 10))
    shape(doc, [(392, 270), (500, 280), (640, 258), (648, 300), (520, 318), (388, 304)], band, w=LINE * 1.2)
    shape(doc, [(318, 336), (384, 292), (520, 304), (650, 282), (716, 306), (654, 344), (520, 358), (400, 362)], '#6e7f48', '#4a5730', '#8ea060', (14, 8))


def felt_top(doc):
    # the feather, tucked in the band, and a little edelweiss pin
    shape(doc, [(430, 276), (404, 210), (372, 150), (364, 92, 1), (404, 128), (444, 196), (460, 268)], '#f4efe2', '#cfc6b0', None, (10, 0), w=LINE * 1.2)
    stroke(doc, [(452, 270), (410, 186), (372, 104)], LINE, '#2f6f5b', (0, 1))
    for k in range(6):
        a = k * math.pi / 3
        shape(doc, ell(588 + math.cos(a) * 14, 278 + math.sin(a) * 14, 11, 7, math.degrees(a)), '#f8f4ea', w=FLOORW)
    fill(doc, ell_d(588, 278, 8, 8), '#f2cf28')


def goggles(doc):
    """Ski goggles pushed up on the brow, between the horns."""
    inked_cord(doc, [(352, 360), (440, 334), (560, 328), (664, 350)], 22, '#e2462b')
    frame = [(388, 352), (410, 314), (480, 302), (556, 298), (624, 312), (642, 352), (620, 394), (556, 400), (510, 384), (462, 400), (406, 392)]
    shape(doc, frame, '#2b2a33', w=OUT)
    def lens():
        fill(doc, path([(400, 300), (640, 300), (640, 346), (400, 360)]), '#ffd27a')
        fill(doc, path([(400, 372), (520, 360), (640, 362), (640, 410), (400, 410)]), '#c8506b')
    shape(doc, [(404, 352), (422, 322), (484, 314), (556, 312), (612, 322), (626, 352), (606, 382), (554, 386), (510, 370), (462, 386), (418, 382)],
          '#ff8f3d', marks=lens, w=LINE)


def goggles_top(doc):
    stroke(doc, [(428, 360), (448, 346), (474, 342)], LINE, '#ffffff', (1, 1))
    stroke(doc, [(560, 356), (584, 346)], LINE, '#ffffff', (1, 1))


def headlamp(doc):
    inked_cord(doc, [(430, 336), (520, 318), (610, 320), (680, 350)], 24, '#2a5aa0')
    shape(doc, [(386, 300, 1), (464, 294, 1), (470, 366, 1), (392, 372, 1)], '#d9d4c8', '#a9a397', None, (12, 0))


def headlamp_top(doc):
    # the lamp, lit: an opaque warm glow in two rings and short rays
    for a in (-2.7, -2.25, -1.8, 2.55, 3.05):
        stroke(doc, [(420 + math.cos(a) * 52, 334 + math.sin(a) * 52), (420 + math.cos(a) * 88, 334 + math.sin(a) * 88)], 12, '#ffd84a', (1, 1))
    fill(doc, ell_d(420, 334, 50, 50), '#ffe680')
    fill(doc, ell_d(420, 334, 39, 39), '#fff3b8')
    shape(doc, [(386, 300, 1), (464, 294, 1), (470, 366, 1), (392, 372, 1)], '#d9d4c8', '#a9a397', None, (12, 0))
    shape(doc, ell(420, 334, 25, 27), '#fffbe2', w=LINE)
    fill(doc, ell_d(412, 326, 9, 9), '#ffffff')


HATS = dict(felt=(felt, felt_top), goggles=(goggles, goggles_top), headlamp=(headlamp, headlamp_top))
# the acid on each hat by level: a coat along its top (thickness, drips)
HAT_ACID = dict(
    felt=dict(top=[(398, 272), (420, 196), (494, 150), (590, 162), (636, 240), (640, 280)],
              brim=[(330, 338), (400, 352), (520, 350), (640, 334), (700, 314)],
              lv={2: (22, [(560, 60, 46, 19, -4)], []),
                  3: (30, [(470, 80, 50, 20, -4), (590, 120, 54, 21, -6)], [(430, 90, 48, 20, -6)]),
                  4: (40, [(470, 120, 54, 22, -6), (600, 170, 58, 24, -8)], [(410, 120, 50, 20, -6), (650, 70, 44, 19, -4)])}),
    goggles=dict(top=[(390, 352), (414, 314), (484, 300), (556, 296), (626, 310), (644, 350)], brim=None,
                 lv={2: (20, [(510, 70, 46, 19, -4)], []),
                     3: (28, [(510, 120, 50, 20, -6), (620, 60, 42, 18, -4)], []),
                     4: (24, [(510, 190, 54, 22, -10), (636, 120, 46, 19, -6)], [])}),
    headlamp=dict(top=[(384, 302), (424, 292), (468, 296)], brim=None,
                  lv={2: (14, [(426, 50, 40, 17, -2)], []),
                      3: (18, [(426, 90, 44, 18, -4)], []),
                      4: (22, [(426, 140, 48, 19, -6)], [])}),
)


def hat(name, level):
    doc = Doc()
    body, top = HATS[name]
    body(doc)
    a = HAT_ACID[name]
    if level == 1:
        x, y = a['top'][len(a['top']) // 2]
        splash(doc, x, y + 12, 26, random.Random(len(name)), beads=2)
    elif level >= 2:
        thick, drips, brim = a['lv'][level]
        coat(doc, a['top'], thick, drips, random.Random(level))
        if brim:
            coat(doc, a['brim'], 14 + 3 * level, brim, random.Random(level + 5))
    top(doc)
    return doc


# ---------- the crew

def layers():
    """Every file of art/ibex, as (slot folder, file stem, Doc)."""
    for skin in ['0', '1', '2', '3', '4']:
        yield '10-back', skin, back(skin, 0)
        yield '10-back', skin + '@3', back(skin, 3)
        yield '10-back', skin + '@4', back(skin, 4)
        yield '40-neck', skin, neck(skin, 0)
        yield '40-neck', skin + '@4', neck(skin, 4)
        for level in range(5):
            yield '60-head', skin + ('@%d' % level if level else ''), head(skin, level)
    for name in OUTFITS:
        yield '20-outfit', name, outfit(name)
        yield '50-collar', name, collar(name)
    for name in SPLATS:
        for level in range(1, 5):
            yield '30-splat', '%s@%d' % (name, level), splat(name, level)
    for name in HATS:
        for level in range(5):
            yield '70-headwear', name + ('@%d' % level if level else ''), hat(name, level)

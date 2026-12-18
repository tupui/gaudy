"""The anglerfish's face: the jaw (61-mouth) and the eyes with what the face
does round them (62-eyes), drawn over the head (feeder_rig.head).

A trait layer cannot know the skin (only 10-back and 60-head follow it), so
nothing here is drawn in a skin colour: a shut lid is the head's own, brows,
creases, hatches and bags are ink, lips that cover the jaw are flesh of their
own colour, and every shape carries its own ink outline. Shadows are hard
shapes and hatches; only light (a glow, a lens) is soft.

Mouths: each reads on its own at 120 px. `fangs` is the anglerfish's glass
needles, two long lower canines standing out over the upper lip; `snaggle`
dingy stained teeth and one cracked ivory tusk over the lip; `clamped` shut
lips with fangs crossing out over them; `gulp` the jaw dropped wide; `catch`
a mackerel; `knocked-out` a black gap and the jaw hanging crooked, a tooth
falling; `tackle-snag` a crankbait hung on a fang by its treble;
`throat-glow` one small cyan orb deep in a black gullet, the fangs dark
against it. At Dripping two or three thin strands of acid hang off the
teeth; from Soaked acid drips off the upper teeth (and the catch); at Molten
two or three short ropes hang off the lower lip.

Eyes: the near eye is drawn about 1.3 times the head's socket, over it, the far
eye 1.15 times. No upper lid ever cuts across an open eye (the half-lidded
look is BAYC's): each eye's character is its pupil and its own brow or lower
lid (flat bars for `stare`, a raised lower lid for `side-eye`, a hard slant
for `slit`, an old sagging brow and bags for `milky`, one up one flat for
`odd-eyes`, none for `photophore`); `wince` shuts the near eye in a
crescent, and `barreleye` is a clear dome with two tube eyes and a small eye
below. One lit rule for all: a dark pupil at every level; from Soaked the
white is tinted toward acid; at Molten the iris glows acid, the white stays
lit, and each option's own colours stay as rims.
"""
import math
import random

import numpy as np

import feeder_rig as F  # first: it puts tools/ on the path
import ink
import pen
from ink import INK, curve, d, ell, lighten, shape, stroke

THROAT = '#1c1216'
GUM = '#8e2f3c'
BONE, BONE_LO, BONE_HI = '#f3ead0', '#bfae80', '#fffdf2'
LIP, LIP_LO, LIP_HI = '#7a3f4e', '#55283a', '#9c5a69'
SILVER, SILVER_LO = '#c9d3dc', '#8fa0ae'
STEEL = '#c9cfd4'
CYAN = '#4fe3ff'
PHOTO = '#5ee6ff'
AMBER = '#f2a51d'
LENS = '#ffb347'
SCLERA = '#f4ecd0'


def _resample(P, n):
    L = curve(P)
    s = np.r_[0, np.cumsum(np.hypot(*np.diff(L, axis=0).T))]
    t = np.linspace(0, s[-1], n)
    return np.c_[np.interp(t, s, L[:, 0]), np.interp(t, s, L[:, 1])]


def _tip_up(x, y, l, w, a):
    return x + math.sin(a) * -l, y + l


def _seeded(c, seed, fn):
    old = c.r
    c.r = random.Random(seed)
    fn()
    c.r = old


# ---------------------------------------------------------------- 61-mouth: teeth

def teeth(c, upper=F.UPPER, lower=F.LOWER, gum=True, col=BONE, shade=BONE_LO, hi=BONE_HI):
    """Fangs with a hard shade side, a shine down the lit side and, at the
    root, the gum they grow from. upper hang from the upper lip, lower stand
    on the lower one: (x, y, length, width, lean)."""
    for side, teeth_ in ((1, upper), (-1, lower)):
        for x, y, l, w, a in teeth_:
            tx, ty = x - side * math.sin(a) * l, y + side * l
            if gum:
                shape(c, ell(x, y + side * 6, w * 1.08, 12), GUM, [], 6)
            mx = (tx - x) * .5
            P = [(x - w, y + side * 3, 1), (x - w * .5 + mx, y + side * l * .55), (tx, ty, 1), (x + w * .58 + mx, y + side * l * .5), (x + w, y - side * 3, 1)]
            shape(c, P, col, [([(x + 3, y), (tx + 1, ty), (x + w + 6, y)], shade)], 7)
            if l > 50:
                stroke(c, [(x - w * .45, y + side * l * .1), (x - w * .3 + mx * .6, y + side * l * .4), (x - w * .1 + mx, y + side * l * .64)], 6,
                       col=hi)


# ---------------------------------------------------------------- 61-mouth: acid

def _strands(c, tips, lens=(52, 36, 44)):
    """Thin strands of acid, each with a drop, hanging from tips."""
    for j, (tx, ty) in enumerate(tips):
        L = lens[j % len(lens)]
        pts = [(tx, ty - 6), (tx + 3, ty + L * .5), (tx + 1, ty + L)]
        stroke(c, pts, 16, taper=(0, 0))
        stroke(c, pts, 8, taper=(0, 0), col=ink.ACID)
        ink.drop(c, tx + 1, ty + L + 14, 12)


def _drool(c, upper, pick):
    """Dripping: two or three thin strands of acid off the tips of the upper
    teeth, shorter than Molten's ropes."""
    _strands(c, [_tip_up(*upper[i]) for i in pick[:3] if i < len(upper)])


def _tooth_drips(c, upper, level, pick=(1, 3, 4)):
    """From Soaked: goo wrapped round a few upper teeth, a drip off each."""
    if level < 3:
        return
    k = 1.3 if level >= 4 else 1
    for j, i in enumerate(pick):
        if i >= len(upper):
            continue
        x, y, l, w, a = upper[i]
        tx, ty = _tip_up(x, y, l, w, a)
        h = y + l * .5
        cx = x + (tx - x) * .5
        top = [(cx - w * .62, h - 4), (cx, h - 8), (cx + w * .62, h - 2)]
        bottom = [(cx - w * .6, h + 10), (cx, h + 14), (cx + w * .6, h + 12)]
        _seeded(c, 90 + i, lambda: ink.goo(c, top, bottom, [(.5, (min(l, 100) * .5 + 24 + 10 * (j % 2)) * k, 13)], w=7))


LIP_ROPES = [(500, 664), (560, 676), (680, 678), (790, 636), (868, 558)]


def _ropes(c, level, top=LIP_ROPES):
    """Molten: three short ropes off the lower lip, clear of the patch."""
    if level < 4:
        return
    bottom = [(x + 2, y + 14) for x, y in top]
    _seeded(c, 77, lambda: ink.goo(c, top, bottom, [(.32, 74, 20), (.62, 96, 23), (.86, 58, 18)], w=10))


def _acid(c, upper, level, pick=(1, 3, 4), lip=LIP_ROPES):
    if level == 2:
        _drool(c, upper, pick)
    _tooth_drips(c, upper, level, pick)
    _ropes(c, level, lip)


# ---------------------------------------------------------------- 61-mouth: options

# fangs: long glass needles raking outward, the lower jaw's longer, its front
# two long canines standing out over the upper lip (the anglerfish's underbite)
GLASS_T, GLASS_LO, GLASS_HI = '#e9f4f3', '#9fbcc0', '#ffffff'
NEEDLE_UP = [(806, 464, 90, 15, -.32), (740, 474, 122, 16, -.12), (672, 494, 110, 15, .06), (604, 522, 102, 15, .22), (540, 558, 68, 13, .42)]
NEEDLE_LO = [(848, 566, 150, 25, .3), (772, 630, 212, 26, .1), (710, 664, 134, 16, .05), (636, 672, 118, 15, -.12), (564, 666, 82, 13, -.32)]


def fangs(c, level):
    """The anglerfish's own: long glassy needles raking outward, and two long
    lower canines standing up out over the upper lip."""
    F.maw(c)
    glass = dict(col=GLASS_T, shade=GLASS_LO, hi=GLASS_HI)
    teeth(c, NEEDLE_UP, NEEDLE_LO[2:], **glass)
    F.lips(c)
    # the underbite: the front lower needles stand in front of the upper lip
    teeth(c, [], NEEDLE_LO[:2], **glass)
    _acid(c, NEEDLE_UP, level, (1, 2, 3))


def _gum_gap(c, x, y, w):
    """A tooth's empty socket: the gum swollen red where it was."""
    shape(c, [(x - w, y - 6), (x - w * .6, y + 24), (x + w * .1, y + 34), (x + w * .8, y + 22), (x + w * 1.1, y - 8)], GUM,
          [([(x - w * .2, y + 16), (x + w * .5, y + 24), (x + w * 1.0, y + 4), (x + w, y + 40)], lighten(GUM, -.3))], 8)


# snaggle's teeth: dingy old ivory with a grey shade, stained brown and grey
# at the root; never yellow, never gold
DINGY, DINGY_LO, DINGY_HI = '#e9e1cc', '#a49c8a', '#f7f3e8'
STAIN, STAIN_GREY = '#6b4a2e', '#7b766c'


def snaggle(c, level):
    """A scrapper's mouth: dingy stained teeth, two gone with red gum in the
    gaps, one bent flat, a stump snapped off, and one long cracked ivory tusk
    from the lower jaw curling up over the upper lip."""
    yel = dict(col=DINGY, shade=DINGY_LO, hi=DINGY_HI)
    up = [F.UPPER[0], (660, 498, 84, 22, 1.0), F.UPPER[4]]
    lo = [(696, 668, 80, 22, -.1), (548, 668, 58, 18, .1)]
    F.maw(c)
    _gum_gap(c, 728, 478, 28)
    _gum_gap(c, 594, 528, 26)
    teeth(c, up, lo, **yel)
    for i, (x, y, l, w, a) in enumerate(up):
        stroke(c, [(x - w * .7, y + 10), (x + w * .5, y + 14)], 7, col=STAIN if i % 2 else STAIN_GREY)
    # the snapped one: a stump with a jagged top
    x, y = 618, 676
    shape(c, ell(x, y - 6, 26, 12), GUM, [], 6)
    shape(c, [(x - 23, y + 2, 1), (x - 20, y - 40), (x - 8, y - 52, 1), (x + 2, y - 44, 1), (x + 10, y - 56, 1), (x + 21, y - 38), (x + 23, y - 2, 1)],
          DINGY, [([(x + 4, y), (x + 8, y - 50), (x + 28, y)], DINGY_LO)], 7)
    F.lips(c)
    _acid(c, up, level, (0, 1, 2))
    # the tusk: rooted in the lower jaw near the front, up over the upper lip, curling back
    shape(c, ell(792, 640, 26, 12), GUM, [], 6)
    tusk = [(768, 646, 1), (776, 570), (786, 490), (786, 430), (770, 388, 1), (800, 414), (816, 482), (818, 566), (814, 648, 1)]
    shape(c, tusk, BONE, [([(800, 650), (804, 560), (802, 470), (790, 410), (830, 420), (840, 560), (836, 660)], '#b9b2a2'),
                          ([(760, 650), (830, 650), (830, 618), (760, 608)], STAIN)], 10)
    stroke(c, [(784, 600), (790, 530), (792, 462)], 7, col=BONE_HI)
    # a crack across it
    stroke(c, [(780, 548), (794, 540), (806, 552)], 6)


def _mouth_lines():
    """The upper lip, the lower lip and their middle, each from the back corner
    to the front, as dense polylines of equal length."""
    n = 200
    U = _resample([(440, 640), (540, 560), (650, 500), (760, 470), (838, 462)], n)
    L = _resample([(440, 640), (540, 668), (660, 672), (780, 630), (872, 540)], n)
    return U, L, (U + L) / 2


def _spike(c, base, tip, w):
    """A fang from base to tip, w wide at the base."""
    bx, by = base
    tx, ty = tip
    nx, ny = ty - by, bx - tx
    k = w / max(1e-6, math.hypot(nx, ny))
    a, b = (bx + nx * k, by + ny * k), (bx - nx * k, by - ny * k)
    shape(c, [a + (1,), (tx, ty, 1), b + (1,)], BONE, [([((bx + tx) / 2, (by + ty) / 2), (tx, ty), b], BONE_LO)], 8)


def clamped(c, level):
    """Shut tight: heavy lips closed over the jaw, the teeth meeting between
    them in one flat zigzag, three fangs crossing out over the lips; no
    throat shows."""
    U, L, M = _mouth_lines()
    n = len(U) - 1
    Ue, Le = U + (M - U) * .62, L + (M - L) * .62

    def at(A, t):
        return A[min(n, max(0, int(round(t * n))))]

    N = 10

    def inner():
        c.o.append(f'<path d="{d(curve(F.MOUTH, True))}" fill="{THROAT}"/>')
        # the bite: lower teeth up, the upper ones closed over them
        for kind, A, B in (('lo', L, U), ('up', U, L)):
            for i in range(N + (1 if kind == 'lo' else 0)):
                off = -.5 if kind == 'lo' else 0
                a, b = (i + off) / N, (i + 1 + off) / N
                m = (a + b) / 2
                base_a = at(A + (M - A) * .4, max(0, a))
                base_b = at(A + (M - A) * .4, min(1, b))
                tip = at(M, m) + (at(B, m) - at(M, m)) * .3
                mid = (base_a + base_b) / 2
                shape(c, [tuple(base_a) + (1,), tuple(tip) + (1,), tuple(base_b) + (1,)], BONE,
                      [([tuple(mid), tuple(tip), tuple(base_b + (base_b - base_a) * .2)], BONE_LO)], 7)
        # the lips over the jaw, flesh of their own, lit from above
        for E, A, hi in ((Ue, U, True), (Le, L, False)):
            band = np.vstack([A, E[::-1]])
            c.o.append(f'<path d="{d(band)}" fill="{LIP}"/>')
            sh = np.vstack([E, (E + (A - E) * .4)[::-1]])
            c.o.append(f'<path d="{d(sh)}" fill="{LIP_LO if hi else LIP_HI}"/>')
            stroke(c, E[8:-8], 10, raw=True)
    c.clip(d(curve(F.MOUTH, True)), inner)
    shape(c, F.MOUTH, 'none', [], 13)
    stroke(c, F.LIP_LO, 20, taper=(1, 0))
    stroke(c, F.LIP_UP, 20, taper=(0, 1))
    stroke(c, [(404, 628), (398, 662), (412, 694)], 10)
    # a hard hatch of shadow under the lower lip
    for x0, y0 in ((540, 700), (580, 708), (622, 712), (664, 712), (706, 702)):
        stroke(c, [(x0, y0), (x0 - 4, y0 + 10), (x0 - 10, y0 + 20)], 7)
    # the strain at the back corner
    stroke(c, [(420, 604), (392, 590), (372, 596)], 9)
    stroke(c, [(426, 700), (404, 722), (386, 724)], 8)
    # fangs crossing out over the lips: two up from the lower jaw, one down
    for t, w in ((.56, 22), (.82, 24)):
        b, u = at(Le, t), at(U, t)
        _spike(c, tuple(b), tuple(u + (u - b) * .34), w)
    t = .36
    b, lo = at(Ue, t), at(L, t)
    tip = lo + (lo - b) * .3
    _spike(c, tuple(b), tuple(tip), 20)
    if level >= 2:
        # drool off the fang that hangs out, and out of the corner
        _strands(c, [tuple(tip), (452, 652)], (44, 30) if level == 2 else (60, 40))
    _ropes(c, level)


# gulp's dropped jaw: the same upper lip, the lower one hung low
GAPE = [(838, 462, 1), (760, 470), (650, 500), (540, 560), (440, 640, 1), (506, 706), (610, 752), (720, 756), (826, 696), (872, 540, 1)]
GAPE_LIP = [(436, 640), (504, 708), (610, 756), (720, 760), (826, 698), (878, 545)]
GAPE_UP = [(796, 466, 46, 20, -.5), (728, 476, 62, 22, -.2), (660, 496, 52, 20, .25), (594, 526, 56, 20, .55), (532, 562, 40, 16, .8)]
GAPE_LO = [(840, 652, 48, 20, -.7), (770, 724, 60, 22, -.35), (690, 752, 56, 20, 0), (612, 748, 60, 20, .3), (540, 720, 42, 16, .6)]
GAPE_ROPES = [(540, 726), (620, 758), (720, 762), (826, 704)]


def _minnow(c, x, y, s=1.0, rot=0, col=SILVER, lo=SILVER_LO, w=7):
    """A little fish swimming left, centred on (x, y)."""
    def P(pts):
        a = math.radians(rot)
        return [(x + (u * math.cos(a) - v * math.sin(a)) * s, y + (u * math.sin(a) + v * math.cos(a)) * s) + tuple(p) for u, v, *p in pts]
    shape(c, P([(28, 0, 1), (46, -16, 1), (40, 0), (46, 16, 1)]), lo, [], w)
    shape(c, P([(-34, 0), (-16, -14), (12, -12), (30, 0), (12, 12), (-16, 12)]), col, [(P([(-30, 4), (30, 2), (10, 16), (-20, 16)]), lo)], w)
    c.o.append(f'<circle cx="{P([(-20, -3)])[0][0]:.1f}" cy="{P([(-20, -3)])[0][1]:.1f}" r="{max(4.5, 5 * s):.1f}" fill="{INK}"/>')


def gulp(c, level):
    """The widest gape: the jaw dropped, the teeth short and splayed to the
    lips, a black gullet, and in it one small fish still swimming."""
    def inner():
        # the tongue on the floor, the gullet black and going back
        c.o.append(f'<path d="{d(curve([(540, 712), (640, 694), (760, 680), (836, 640), (812, 716), (680, 752), (580, 744)], True))}" fill="{GUM}"/>')
        c.o.append(f'<path d="{d(curve([(560, 724), (660, 708), (770, 694), (830, 660), (808, 722), (680, 750)], True))}" fill="{lighten(GUM, -.3)}"/>')
        c.o.append(f'<path d="{d(curve([(546, 620), (600, 552), (720, 520), (820, 532), (812, 630), (700, 680), (580, 676)], True))}" fill="{ink.NIGHT}"/>')
        _minnow(c, 690, 604, 1.6, -10, w=8)
    shape(c, GAPE, THROAT, [], 13, extra=inner)
    teeth(c, GAPE_UP, GAPE_LO)
    stroke(c, GAPE_LIP, 18, taper=(1, 0))
    stroke(c, F.LIP_UP, 17, taper=(0, 1))
    stroke(c, [(404, 628), (398, 662), (412, 694)], 9)
    # the dropped jaw's chin fold
    stroke(c, [(600, 790), (690, 796), (770, 768)], 8)
    _acid(c, GAPE_UP, level, (0, 2, 3), GAPE_ROPES)


def throat_glow(c, level):
    """Something lit deep inside it: the jaw half open, full-size fangs dark
    against the gullet, and far down it one small cyan orb that lights
    nothing but itself."""
    def glow():
        x, y = 690, 548
        # the gullet, black, going down
        c.o.append(f'<ellipse cx="{x}" cy="{y}" rx="78" ry="52" transform="rotate(-18 {x} {y})" fill="{ink.NIGHT}"/>')
        for r, col, o in ((36, CYAN, .3), (24, CYAN, .75), (14, '#bff6ff', .85)):
            c.o.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="{col}" opacity="{o}"/>')
    F.maw(c, extra=glow)
    teeth(c)
    F.lips(c)
    _acid(c, F.UPPER, level)


# the catch: a mackerel, blue barred back, silver belly
BACK, BACK_LO = '#3f7fb8', '#27588a'
BELLY = '#e8eef2'


def _fish(c, level):
    """The catch: a mackerel crosswise in the jaw, head in, tail out."""
    a = math.radians(50)
    ox, oy = 672, 552
    k = .96

    def P(pts):
        return [(ox + (u * math.cos(a) - v * math.sin(a)) * k, oy + (u * math.sin(a) + v * math.cos(a)) * k) + tuple(p) for u, v, *p in pts]
    body = P([(-30, 0), (10, -40), (90, -46), (180, -30), (236, -12), (250, 0, 1), (236, 12), (180, 30), (90, 46), (10, 40)])
    tail = P([(240, 0, 1), (298, -64, 1), (286, -6), (306, 50, 1)])
    shape(c, tail, BACK_LO, [(P([(250, 4), (306, 50), (276, 10)]), lighten(BACK_LO, -.25))], 9)

    def bars():
        for u in (40, 80, 120, 160, 200):
            stroke(c, P([(u, -50), (u + 14, -30), (u + 2, -14)]), 8, col=BACK_LO)
    shape(c, body, BACK, [(P([(-40, 4), (240, 2), (240, 60), (-40, 60)]), BELLY), (P([(-40, 30), (240, 22), (240, 60), (-40, 60)]), SILVER_LO)], 10,
          extra=bars)
    shape(c, P([(120, -42), (150, -74, 1), (176, -36)]), BACK_LO, [], 7)
    shape(c, P([(118, 42), (146, 66, 1), (166, 34)]), SILVER_LO, [], 7)
    stroke(c, P([(26, -30), (40, 0), (26, 30)]), 8)
    ex, ey = P([(4, -12)])[0][:2]
    shape(c, ell(ex, ey, 11, 11), '#f4efe2', [], 6)
    c.o.append(f'<circle cx="{ex:.1f}" cy="{ey:.1f}" r="5.5" fill="{INK}"/>')
    for u, v in ((330, -60), (338, 10)):
        stroke(c, P([(u - 6, v), (u + 10, v + 26), (u + 4, v + 54)]), 8)
    if level >= 3:
        # the soak on it too
        top, bottom = P([(150, -44), (176, -38), (204, -28)]), P([(150, -28), (176, -22), (204, -14)])
        _seeded(c, 55, lambda: ink.goo(c, [p[:2] for p in top], [p[:2] for p in bottom], [(.5, 30 if level == 3 else 44, 11)], w=7))


def catch(c, level):
    """Lunch, showing off: a blue-backed mackerel clamped crosswise, the fangs
    through it, its tail flapping out past the lower lip."""
    F.maw(c)
    _fish(c, level)
    teeth(c, F.UPPER, [])
    teeth(c, [], [F.LOWER[0], F.LOWER[3], F.LOWER[4]])
    F.lips(c)
    _acid(c, F.UPPER, level, (0, 3, 4))
    if level >= 2:
        # what hangs out of the jaw stays in front of the goo
        i = c.id('x')
        c.defs.append(f'<clipPath id="{i}"><path clip-rule="evenodd" d="M0 0H1000V1000H0Z{d(curve(F.MOUTH, True))}"/></clipPath>')
        c.o.append(f'<g clip-path="url(#{i})">')
        _fish(c, level)
        c.o.append('</g>')


# knocked-out's jaw, knocked askew: the lower lip hangs lower toward the front
KO_MOUTH = [(838, 462, 1), (760, 470), (650, 500), (540, 560), (440, 640, 1), (544, 680), (664, 704), (790, 676), (884, 594, 1)]
KO_LIP = [(436, 640), (472, 660), (560, 686), (680, 706), (800, 680), (890, 596)]
KO_GUM = [(560, 652), (660, 612), (780, 606), (870, 590), (806, 682), (664, 720)]
KO_LOWER = [(770, 676, 92, 24, -.16), (694, 700, 86, 22, -.2), (620, 702, 96, 22, -.14), (550, 684, 56, 18, 0)]
KO_ROPES = [(504, 676), (564, 690), (684, 710), (800, 684), (886, 602)]


def knocked_out(c, level):
    """Just took one to the face: the jaw hanging crooked, the two front fangs
    and the front canine gone, a black gap where they were, the stumps red,
    one tooth tumbling away below the jaw on a wisp of blood."""
    up = F.UPPER[2:]

    def inner():
        c.o.append(f'<path d="{d(curve(KO_GUM, True))}" fill="{GUM}"/>')
        # the gap: black right through to the back of the throat
        c.o.append(f'<path d="{d(curve([(690, 486), (836, 458), (870, 540), (842, 616), (760, 640), (700, 600)], True))}" fill="{ink.NIGHT}"/>')
    shape(c, KO_MOUTH, THROAT, [], 13, extra=inner)
    # the stumps: torn sockets at the lip
    for x, y in ((796, 470), (728, 482)):
        shape(c, ell(x, y + 8, 20, 11), GUM, [], 6)
        c.o.append(f'<ellipse cx="{x}" cy="{y + 10}" rx="9" ry="5" fill="{ink.NIGHT}"/>')
    teeth(c, up, KO_LOWER)
    stroke(c, KO_LIP, 17, taper=(1, 0))
    stroke(c, F.LIP_UP, 17, taper=(0, 1))
    stroke(c, [(404, 628), (398, 662), (412, 694)], 9)
    _acid(c, up, level, (0, 1, 2), KO_ROPES)
    # the wisp, from the gap out of the front of the jaw down to the tooth
    stroke(c, [(800, 500), (850, 520), (896, 572), (904, 650), (884, 712)], 8, col=GUM, taper=(1, 1))
    # the tooth, big, turning over as it falls, its root up
    tx, ty, rot = 862, 790, 160

    def R(pts):
        a = math.radians(rot)
        return [(tx + (u * math.cos(a) - v * math.sin(a)) * 1.5, ty + (u * math.sin(a) + v * math.cos(a)) * 1.5) + tuple(p) for u, v, *p in pts]
    shape(c, R([(-24, -36, 1), (-14, 10), (0, 62, 1), (14, 10), (24, -36, 1), (8, -48), (0, -36, 1), (-8, -48)]), BONE,
          [(R([(2, -40), (0, 62), (30, -40)]), BONE_LO)], 9)
    rx_, ry_ = R([(-10, -40)])[0][:2]
    c.o.append(f'<circle cx="{rx_:.1f}" cy="{ry_:.1f}" r="8" fill="{GUM}"/>')
    stroke(c, R([(-14, -20), (-8, 20)]), 6, col=BONE_HI)
    # the spin
    stroke(c, [(800, 760), (792, 796), (806, 830)], 8)
    stroke(c, [(922, 766), (932, 800), (920, 836)], 8)


def _hook(c, pts, barb, w=14):
    stroke(c, pts, w, taper=(0, 0))
    stroke(c, pts, w * .47, col=STEEL, taper=(0, 0))
    shape(c, barb, STEEL, [], 6)


def _treble(c, ox, oy, rot, s=1.0):
    """A treble hook, its ring at (ox, oy), shank and hooks along rot
    (degrees from pointing down): two hooks curling back to each side, the
    third toward you."""
    a = math.radians(rot)

    def P(pts):
        return [(ox + (u * math.cos(a) - v * math.sin(a)) * s, oy + (u * math.sin(a) + v * math.cos(a)) * s) + tuple(p) for u, v, *p in pts]
    stroke(c, P([(0, 0), (0, 46)]), 13, taper=(0, 0))
    stroke(c, P([(0, 2), (0, 44)]), 6, col=STEEL, taper=(0, 0))
    for m in (1, -1):
        _hook(c, P([(0, 44), (m * 10, 58), (m * 24, 52), (m * 28, 30)]), P([(m * 28, 22, 1), (m * 36, 38, 1), (m * 24, 36, 1)]), 13)
    shape(c, ell(*P([(0, 52)])[0][:2], 7, 7), STEEL, [], 6)
    shape(c, ell(ox, oy, 9, 9), 'none', [], 7)


def tackle_snag(c, level):
    """Bit the wrong lunch: a red and white crankbait dangling out of the
    jaw, the treble hook at its nose caught over one lower fang, its tail
    treble swinging below the lip. The teeth stay bone."""
    F.maw(c)
    teeth(c)
    F.lips(c)
    _acid(c, F.UPPER, level)
    # the nose treble, one hook draped over a lower fang's tip (F.LOWER[1], about 760, 536)
    _treble(c, 772, 588, 180)
    # the lure hangs from it, out over the lower lip
    a = math.radians(-10)
    ox, oy, k = 772, 594, 1.12

    def P(pts):
        return [(ox + (u * math.cos(a) - v * math.sin(a)) * k, oy + (u * math.sin(a) + v * math.cos(a)) * k) + tuple(p) for u, v, *p in pts]
    # the clear diving lip, then the body: red head, white belly, a dark back
    shape(c, P([(-20, 18), (20, 18), (26, 2, 1), (-26, 2, 1)]), '#d8f1f5', [], 7)
    body = P([(0, 14, 1), (24, 30), (30, 70), (22, 120), (0, 150, 1), (-22, 120), (-30, 70), (-24, 30)])
    shape(c, body, '#f4efe2', [(P([(-40, 0), (40, 0), (40, 58), (-40, 64)]), '#e2462b'), (P([(8, 0), (40, 0), (40, 160), (6, 160)]), '#2b3f73')], 10)
    ex, ey = P([(-6, 42)])[0][:2]
    shape(c, ell(ex, ey, 11, 11), '#f6d23a', [], 6)
    c.o.append(f'<circle cx="{ex:.1f}" cy="{ey:.1f}" r="5.5" fill="{INK}"/>')
    tx, ty = P([(0, 152)])[0][:2]
    _treble(c, tx, ty, -10, .9)
    if level >= 3:
        # the soak on it too: a cap of acid on its back, a drip off it
        top, bottom = P([(4, 60), (22, 70), (28, 92)]), P([(-6, 74), (10, 86), (16, 104)])
        _seeded(c, 56, lambda: ink.goo(c, [p[:2] for p in top], [p[:2] for p in bottom], [(.6, 26 if level == 3 else 40, 10)], w=7))


MOUTHS = {
    'fangs': fangs,
    'snaggle': snaggle,
    'clamped': clamped,
    'gulp': gulp,
    'catch': catch,
    'knocked-out': knocked_out,
    'tackle-snag': tackle_snag,
    'throat-glow': throat_glow,
}




# ---------------------------------------------------------------- 62-eyes: the eye
#
# One lit rule for every eye: a dark pupil is its focal point at every level.
# From Soaked the white is tinted toward acid; at Molten the iris glows acid,
# the white stays lit and a halo shines round the eye. Each option keeps its
# shape: the slit, the pupils in the corner, the milky film, the odd sizes
# (their own colours stay as rims), the tube lens.

def _white(white, level):
    if level >= 4:
        return pen.blend(white, pen.GLOW, .7)
    if level >= 3:
        return pen.blend(white, pen.ACID, .3)
    return white


def _halo(c, x, y, rx, ry, col=None):
    col = col or pen.ACID
    for m, o in ((1.34, .12), (1.17, .2)):
        c.o.append(f'<ellipse cx="{x:.0f}" cy="{y:.0f}" rx="{rx * m:.0f}" ry="{ry * m:.0f}" fill="{col}" opacity="{o}"/>')


def _lid_line(x, y, rx, ry, lid, span=1.4, n=80):
    """A lower lid's edge across the eye: lid = (back, middle, front), heights
    in ry below the centre, a smooth curve through them."""
    u = np.linspace(-span, span, n)
    b, m, f = lid
    v = m + (f - b) / 2 * u + ((f + b) / 2 - m) * u * u
    return np.c_[x + rx * u, y + ry * v]


def eye(c, E, s=1.0, look=(0, 0), inside=None, level=0, white=SCLERA, w=None, shine=True, lid=None):
    """One eyeball over the head's socket, s times its size: round, a thin ink
    edge, never an upper lid across it. lid: a lower lid pushed up into it
    (_lid_line), the head's skin under a wash of ink. inside(c, x, y, px, py,
    rx, ry, level) draws the iris and the pupil at look (in rx, ry)."""
    x, y, rx, ry = E
    rx, ry = rx * s, ry * s
    px, py = x + rx * look[0], y + ry * look[1]
    if level >= 4:
        _halo(c, x, y, rx, ry)
    wc = _white(white, level)
    rim = curve(ell(x, y, rx, ry, 0, 16), True)
    ce = c.id('e')
    c.defs.append(f'<clipPath id="{ce}"><path d="{d(rim)}"/></clipPath>')
    c.o.append(f'<g clip-path="url(#{ce})">')
    if lid:
        Lo = _lid_line(x, y, rx, ry, lid)
        co = c.id('o')
        top = np.vstack([[(x - rx * 2, y - ry * 2)], [(x + rx * 2, y - ry * 2)], Lo[::-1]])
        c.defs.append(f'<clipPath id="{co}"><path d="{d(top)}"/></clipPath>')
        c.o.append(f'<g clip-path="url(#{co})">')
    # the ball, a hard shade under its top
    c.o.append(f'<rect x="{x - rx:.0f}" y="{y - ry:.0f}" width="{rx * 2:.0f}" height="{ry * 2:.0f}" fill="{lighten(wc, -.16)}"/>')
    c.o.append(f'<ellipse cx="{x + rx * .04:.1f}" cy="{y + ry * .17:.1f}" rx="{rx * 1.02:.1f}" ry="{ry:.1f}" fill="{wc}"/>')
    (inside or (lambda *a: None))(c, x, y, px, py, rx, ry, level)
    if shine:
        c.o.append(f'<ellipse cx="{x - rx * .5:.1f}" cy="{y - ry * .5:.1f}" rx="{max(7, rx * .16):.1f}" ry="{max(4.5, ry * .09):.1f}" '
                   f'transform="rotate(-40 {x - rx * .5:.1f} {y - ry * .5:.1f})" fill="#ffffff" opacity=".9"/>')
    if lid:
        c.o.append('</g>')
        below = np.vstack([Lo, [(x + rx * 2, y + ry * 2), (x - rx * 2, y + ry * 2)]])
        c.o.append(f'<path d="{d(below)}" fill="{INK}" opacity=".22"/>')
    c.o.append('</g>')
    stroke(c, rim, w or (8 if rx > 50 else 6), closed=True, raw=True)
    if lid:
        Lo = _lid_line(x, y, rx, ry, lid, 1.0, 200)
        keep = ((Lo[:, 0] - x) / rx) ** 2 + ((Lo[:, 1] - y) / ry) ** 2 < .96
        stroke(c, Lo[keep], 13 if rx > 50 else 9, taper=(1, 1), raw=True)
    return px, py


def _iris(c, px, py, r, level, col, rim, rw=None):
    """An iris of radius r in its own colour; at Molten acid, lit from inside,
    its own colour kept as the rim."""
    rw = rw or max(6, r * .2)
    if level >= 4:
        c.o.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{r * 1.3:.1f}" fill="{pen.GLOW}" opacity=".6"/>')
        c.o.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{r:.1f}" fill="{pen.ACID}"/>')
        c.o.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{r * .5:.1f}" fill="{pen.GLOW}"/>')
    else:
        c.o.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{r:.1f}" fill="{col}"/>')
    c.o.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{r:.1f}" fill="none" stroke="{rim}" stroke-width="{rw:.1f}"/>')


def _pupil(c, px, py, r, glint=True):
    c.o.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{r:.1f}" fill="{INK}"/>')
    if glint:
        c.o.append(f'<circle cx="{px - r * .34:.1f}" cy="{py - r * .36:.1f}" r="{max(4.5, r * .26):.1f}" fill="#fff"/>')


def _round(p, glint=True):
    """A bare round pupil on the white; at Molten an acid iris lights round it."""
    def f(c, x, y, px, py, rx, ry, level):
        r = max(6, ry * p)
        if level >= 4:
            _iris(c, px, py, r * 1.8, level, None, pen.ACID_DEEP)
        _pupil(c, px, py, r, glint)
    return f


def _lens(x, y, h, w):
    """A vertical slit: two arcs meeting in points top and bottom."""
    return f'M{x:.1f} {y - h / 2:.1f}Q{x + w:.1f} {y:.1f} {x:.1f} {y + h / 2:.1f}Q{x - w:.1f} {y:.1f} {x:.1f} {y - h / 2:.1f}Z'


def _brow(c, pts, w):
    stroke(c, pts, w, taper=(1, 1))


# ---------------------------------------------------------------- 62-eyes: acid

def _eye_goo(c, level):
    """The pour runs down beside the near eye from Soaked and between the
    eyes at Molten; never over an eye."""
    if level < 3:
        return
    k = 1.25 if level >= 4 else 1
    _seeded(c, 61, lambda: ink.goo(c, [(492, 262), (506, 254), (520, 262)], [(492, 274), (506, 270), (520, 276)], [(.5, 110 * k, 17)], w=8))
    if level >= 4:
        _seeded(c, 62, lambda: ink.goo(c, [(694, 246), (708, 240), (722, 248)], [(694, 258), (708, 256), (722, 262)], [(.5, 100, 15)], w=8))


# ---------------------------------------------------------------- 62-eyes: options

# drawn a little lower and forward in the socket than the head's lid, so the
# socket's top shows as a ridge above them, room for a brow
N, Fe = (604, 334, 66, 62), (770, 290, 33, 32)
SN, SF = 1.24, 1.15


def stare(c, level):
    """Glaring, unblinking: huge round eyes, a big black pupil off centre
    looking forward and up, under flat heavy brows like two bars."""
    pupil = _round(.17, glint=False)
    eye(c, Fe, SF, (.4, -.34), pupil, level)
    eye(c, N, SN, (.4, -.34), pupil, level)
    # flat heavy brows, two bars over the glare
    stroke(c, [(532, 240), (600, 234), (668, 236)], 24, taper=(0, 0))
    stroke(c, [(738, 236), (772, 232), (806, 236)], 15, taper=(0, 0))
    # the lid pulled back into a crease under the eye
    stroke(c, [(540, 422), (604, 440), (668, 418)], 8)
    _eye_goo(c, level)


def side_eye(c, level):
    """Already judging you: both pupils pinned hard in the back corner, the
    lower lids pushed up under them, one brow cocked. No upper lid."""
    pup = _round(.36)
    eye(c, Fe, SF, (-.58, -.08), pup, level, lid=(.34, .42, .6))
    eye(c, N, SN, (-.6, -.1), pup, level, lid=(.32, .4, .58))
    _brow(c, [(526, 262), (556, 232), (614, 220), (664, 234)], 18)
    _brow(c, [(738, 242), (764, 230), (800, 236)], 11)
    _eye_goo(c, level)


def _slit(c, x, y, px, py, rx, ry, level):
    _iris(c, px, py, ry * .84, level, AMBER, '#b86d0a', max(6, ry * .1))
    c.o.append(f'<path d="{_lens(px, py, ry * 1.62, ry * .32)}" fill="{INK}"/>')


def slit(c, level):
    """Predator: amber irises split by a slit, a heavy ink brow driven down
    toward the snout, a snarl's crease at the front corner."""
    eye(c, Fe, SF, (.04, .04), _slit, level)
    eye(c, N, SN, (.04, .04), _slit, level)
    stroke(c, [(512, 214), (604, 238), (706, 290)], 30, taper=(1, 0))
    stroke(c, [(732, 226), (772, 242), (812, 268)], 16, taper=(1, 0))
    stroke(c, [(694, 314), (714, 330)], 8)
    stroke(c, [(690, 346), (710, 362)], 7)
    _eye_goo(c, level)


# the film over a blind eye: uneven clouds (dx, dy, rx, ry in ry, rotation)
FILM = [(-.3, -.12, .52, .34, 20), (.22, .14, .46, .3, -30), (0, .36, .62, .22, 4), (-.12, -.4, .4, .2, 12), (.36, -.26, .3, .26, 40),
        (-.46, .3, .3, .2, -10)]


def _milky(c, x, y, px, py, rx, ry, level):
    """A blind eye: the iris dim under a cloudy film, uneven, with no glint;
    the pupil still dark through it, one wisp of the film across it."""
    if level >= 4:
        c.o.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{ry * .8:.1f}" fill="{pen.GLOW}" opacity=".6"/>')
    c.o.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{ry * .6:.1f}" fill="{pen.ACID if level >= 4 else "#93a9b6"}" opacity=".7"/>')
    film = '#f7f8f2' if level < 4 else pen.ACID_HI
    for dx, dy, fx, fy, a in FILM:
        cx, cy = px + ry * dx, py + ry * dy
        c.o.append(f'<ellipse cx="{cx:.1f}" cy="{cy:.1f}" rx="{ry * fx:.1f}" ry="{ry * fy:.1f}" transform="rotate({a} {cx:.1f} {cy:.1f})" '
                   f'fill="{film}" opacity=".5"/>')
    c.o.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{ry * .28:.1f}" fill="{INK}" opacity=".9"/>')
    c.o.append(f'<ellipse cx="{px - ry * .04:.1f}" cy="{py + ry * .06:.1f}" rx="{ry * .42:.1f}" ry="{ry * .1:.1f}" transform="rotate(-14 {px:.1f} {py:.1f})" '
               f'fill="{film}" opacity=".55"/>')


def milky(c, level):
    """Old and blind: eyes under a cloudy film, the pupils dim through it, a
    heavy wrinkled brow sagging at both ends, and bags hung under the eyes."""
    eye(c, Fe, SF, (0, .04), _milky, level, white='#dfe6e6', w=6, shine=False)
    eye(c, N, SN, (0, .04), _milky, level, white='#dfe6e6', w=6, shine=False)
    # the old brow: heavy, sagging at both ends, furrows between the eyes
    _brow(c, [(518, 282), (550, 248), (606, 236), (660, 246), (692, 278)], 24)
    _brow(c, [(734, 266), (750, 244), (778, 236), (804, 254)], 14)
    stroke(c, [(704, 258), (708, 276), (704, 294)], 7)
    stroke(c, [(718, 268), (722, 284), (718, 300)], 6)
    # the bags: two heavy folds under each eye
    stroke(c, [(538, 404), (572, 428), (610, 434), (650, 426), (676, 402)], 11)
    stroke(c, [(554, 444), (606, 458), (656, 442)], 8)
    stroke(c, [(744, 330), (770, 340), (796, 328)], 8)
    _eye_goo(c, level)


def _odd_near(c, x, y, px, py, rx, ry, level):
    _iris(c, px, py, ry * .64, level, '#4aa3d8', '#1f5f8a', 8)
    _pupil(c, px, py, ry * .44)
    c.o.append(f'<circle cx="{px + ry * .2:.1f}" cy="{py + ry * .2:.1f}" r="5" fill="#fff"/>')


def _odd_far(c, x, y, px, py, rx, ry, level):
    _iris(c, px, py, ry * .5, level, AMBER, '#b86d0a', 6)
    _pupil(c, px, py, max(5, ry * .15), glint=False)


def odd_eyes(c, level):
    """Not all there: the near eye blown wide, a huge blue-ringed pupil sunk
    low and back; the far one amber, a pinprick rolled up and forward; one
    brow flung high, the other flat."""
    eye(c, Fe, SF, (.34, -.36), _odd_far, level)
    eye(c, N, SN * 1.03, (-.2, .2), _odd_near, level)
    _brow(c, [(520, 262), (550, 226), (606, 212), (658, 224)], 16)
    _brow(c, [(738, 242), (770, 244), (806, 242)], 11)
    _eye_goo(c, level)


def _bead(c, x, y, px, py, rx, ry, level):
    r = max(6, ry * .26)
    if level >= 4:
        _iris(c, px, py, r * 1.6, level, None, pen.ACID_DEEP)
    _pupil(c, px, py, r)


def wince(c, level):
    """A wince, one eye screwed shut: the near eye squeezed into a happy
    crescent, crow's feet fanned from its corner; the far eye wide open under
    a raised brow, white all round a bead of a pupil. No upper lid across an
    open eye."""
    eye(c, Fe, 1.3, (-.08, -.1), _bead, level)
    _brow(c, [(736, 232), (766, 214), (802, 222)], 11)
    # the near eye shut: the head's own lid, one crescent crease across it
    if level >= 3:
        # the acid behind it shows along the crease
        stroke(c, [(554, 356), (580, 330), (608, 320), (636, 330), (662, 354)], 14 if level >= 4 else 10, col=pen.GLOW if level >= 4 else pen.ACID)
    stroke(c, [(546, 348), (576, 314), (608, 302), (640, 314), (668, 346)], 20)
    # crow's feet
    for a, b in (((530, 318), (500, 300)), ((526, 346), (492, 348)), ((532, 374), (502, 392))):
        stroke(c, [a, ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 - 2), b], 9)
    _eye_goo(c, level)


def _ring(c, x, y, px, py, rx, ry, level):
    _iris(c, px, py, ry * .5, level, '#9fe9f6', PHOTO, max(7, ry * .12))
    _pupil(c, px, py, ry * .28)


def _photophores(c, E, s, n, r, rr, a0=0):
    x, y, rx, ry = E
    rx, ry = rx * s, ry * s
    pts = [(x + (rx + rr) * math.cos(a0 + 2 * math.pi * k / n), y + (ry + rr) * math.sin(a0 + 2 * math.pi * k / n)) for k in range(n)]
    for px, py in pts:
        c.o.append(f'<circle cx="{px:.1f}" cy="{py:.1f}" r="{r * 2.3:.1f}" fill="{PHOTO}" opacity=".22"/>')
    for px, py in pts:
        shape(c, ell(px, py, r, r), PHOTO, [], max(5, r * .55))
        c.o.append(f'<circle cx="{px - r * .3:.1f}" cy="{py - r * .3:.1f}" r="{max(2.5, r * .32):.1f}" fill="#eafcff"/>')


def photophore(c, level):
    """Lit from inside: the near eye ringed with eight cyan lights, the far
    one with five, a cyan iris round each pupil."""
    eye(c, Fe, SF, (.1, -.04), _ring, level)
    eye(c, N, 1.22, (.1, -.04), _ring, level)
    _photophores(c, Fe, SF, 5, 7, 11, -math.pi / 2)
    _photophores(c, N, 1.22, 8, 11, 16, -math.pi / 2 + math.pi / 8)
    _eye_goo(c, level)


GLASS = '#eef6fa'


def _tube(c, x, base, top, w, level, k=1.0):
    """A barreleye's tube eye standing straight up: an amber tube, an amber
    lens on top seen from the side, and its dark pupil cap."""
    lw = max(6, 9 * k)
    shape(c, [(x - w, top, 1), (x + w, top, 1), (x + w * 1.06, base), (x, base + 6), (x - w * 1.06, base)], '#d98614',
          [([(x + w * .25, top), (x + w * 1.3, top), (x + w * 1.3, base + 10), (x + w * .35, base + 10)], '#9a560c')], lw)
    lit = level >= 4
    for m, o in ((1.9, .16), (1.45, .28)):
        c.o.append(f'<ellipse cx="{x:.1f}" cy="{top:.1f}" rx="{w * m:.1f}" ry="{w * m * .7:.1f}" fill="{pen.ACID if lit else LENS}" opacity="{o}"/>')
    shape(c, ell(x, top, w * 1.2, w * .86), pen.ACID if lit else LENS, [(ell(x + w * .3, top + w * .46, w * .9, w * .36), pen.ACID_LO if lit else AMBER)], lw)
    # the pupil cap, big and dark, looking straight up
    shape(c, ell(x, top - w * .04, w * .66, w * .5), INK, [], 0)
    c.o.append(f'<circle cx="{x - w * .24:.1f}" cy="{top - w * .2:.1f}" r="{max(4, w * .15):.1f}" fill="#fff"/>')


# the barreleye's window: a dome of clear glass on the forehead, tilted with it
DOME_C, DOME_R, DOME_ROT = (646, 214), (150, 104), 27


def barreleye(c, level):
    """The real thing: a clear dome window on the forehead, through it two
    tube eyes standing straight up, amber lenses capped with dark pupils, and
    under it a small dim eye looking forward. The glass stays clear at every
    level; at Molten the lenses glow acid."""
    (cx, cy), (rx, ry) = DOME_C, DOME_R
    dome = curve(ell(cx, cy, rx, ry, DOME_ROT, 14), True)
    if level >= 4:
        c.o.append(f'<path d="{d(curve(ell(cx, cy, rx * 1.12, ry * 1.16, DOME_ROT, 14), True))}" fill="{pen.ACID}" opacity=".14"/>')
    # the window: clear glass over the skull
    c.o.append(f'<path d="{d(dome)}" fill="{GLASS}" opacity=".24"/>')
    cd = c.id('d')
    c.defs.append(f'<clipPath id="{cd}"><path d="{d(dome)}"/></clipPath>')
    c.o.append(f'<g clip-path="url(#{cd})">')
    # the dark of the skull inside, at the tubes' feet
    c.o.append(f'<ellipse cx="{cx + 14:.0f}" cy="{cy + 52:.0f}" rx="{rx * .82:.0f}" ry="{ry * .5:.0f}" transform="rotate({DOME_ROT} {cx} {cy})" '
               f'fill="{INK}" opacity=".35"/>')
    # two tube eyes, the far one smaller and behind
    _tube(c, 708, 292, 196, 26, level, .8)
    _tube(c, 610, 268, 152, 34, level)
    c.o.append('</g>')
    # the rim, bold, and the glass's highlights
    stroke(c, dome, 12, closed=True, raw=True)
    a = math.radians(DOME_ROT)

    def P(u, v):
        return (cx + u * math.cos(a) - v * math.sin(a), cy + u * math.sin(a) + v * math.cos(a))
    stroke(c, [P(-rx * .72, -ry * .32), P(-rx * .42, -ry * .74), P(-rx * .02, -ry * .88)], 12, col='#ffffff')
    stroke(c, [P(rx * .46, -ry * .62), P(rx * .66, -ry * .42)], 8, col='#ffffff')
    # the small dim side eye under the window, still looking forward
    eye(c, (606, 366, 28, 26), 1.0, (.3, -.05), _round(.36, glint=False), level, white='#cfc8b4', w=7, shine=False)
    eye(c, (776, 312, 13, 12), 1.0, (.3, -.05), _round(.36, glint=False), level, white='#cfc8b4', w=6, shine=False)
    # the pour runs down beside the window, never through it
    _eye_goo(c, min(level, 3))


EYES = {
    'stare': stare,
    'side-eye': side_eye,
    'slit': slit,
    'milky': milky,
    'odd-eyes': odd_eyes,
    'wince': wince,
    'photophore': photophore,
    'barreleye': barreleye,
}


SLOTS = {'mouth': MOUTHS, 'eyes': EYES}
LEVELS = {'mouth': (0, 2, 3, 4), 'eyes': (0, 3, 4)}

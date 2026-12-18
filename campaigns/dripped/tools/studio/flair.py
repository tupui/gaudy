"""The ibex's eyes and horn decorations: two slots of their own, drawn over
the head (hut_rig.member with face=None), so every option fits every skin.

The artist's file. Draws in hut_rig's 1000 frame, with ink.py's brush.

Eyes: the iris is the eye's opening, cut by the lids, so the fur shows on
the lids themselves; anything that sits on fur (lid volume, brows) is ink at
a group opacity, never a skin colour, so it works over all five furs and
never doubles where two marks cross. The brows sit under the forelock and the
near horn's base, which a mask removes from them.

Horns: worn on the near horn's middle and upper part (t 0.40 to the tip),
following its centre line, edges, tangents and normals; rings sit in the
knuckles' grooves. From Dripping each carries acid of its own.
"""
import math
import random

import numpy as np

import hut_rig as R  # first: it puts tools/ on the path
import ink
import pen
from ink import INK, curve, d, ell, lighten, shape, stroke

IRIS = '#e9b949'
IRIS_LO = '#b98526'
LID = .24      # opacity of a lid's shade over fur
LOW = .14      # a lower lid's
BROW = .6      # a brow's, a little darker than hut.py's lo2


# ---------------------------------------------------------------- eyes

def _line(x, y, rx, ry, h, k):
    return [(x - rx * k, y + ry * h[0]), (x, y + ry * h[1]), (x + rx * k, y + ry * h[2])]


def _ylid(L, x):
    """y of a lid curve L (dense, left to right) at x."""
    return float(np.interp(x, L[:, 0], L[:, 1]))


def _halo(c, x, y, r):
    for m, o in ((2.0, .14), (1.5, .22)):
        c.o.append(f'<ellipse cx="{x:.0f}" cy="{y:.0f}" rx="{r * m:.0f}" ry="{r * m * .86:.0f}" fill="{pen.ACID}" opacity="{o}"/>')


def _iris(c, E, U, Lo, px, py, pw, ph, lit, ring, low):
    """The eyeball between the lids U and Lo (Lo right to left), the lids'
    shade over the fur, and the eye's rim."""
    x, y, rx, ry = E
    eye_d = d(curve(ell(x, y, rx, ry), True))
    open_d = d(np.vstack([U, Lo]))
    ce, co = c.id('e'), c.id('o')
    c.defs.append(f'<clipPath id="{ce}"><path d="{eye_d}"/></clipPath><clipPath id="{co}"><path d="{open_d}"/></clipPath>')
    if lit:
        _halo(c, px, py, ry * .5)
    c.o.append(f'<g clip-path="url(#{ce})">')
    # the lids' volume over the fur
    above = np.vstack([U, [(x + rx * 2, y - ry * 3), (x - rx * 2, y - ry * 3)]])
    c.o.append(f'<path d="{d(above)}" fill="{INK}" opacity="{LID}"/>')
    if low:
        below = np.vstack([Lo, [(x - rx * 2, y + ry * 3), (x + rx * 2, y + ry * 3)]])
        c.o.append(f'<path d="{d(below)}" fill="{INK}" opacity="{LOW}"/>')
    c.o.append(f'<g clip-path="url(#{co})">')
    if lit:
        c.o.append(f'<rect x="{x - rx * 2:.0f}" y="{y - ry * 2:.0f}" width="{rx * 4:.0f}" height="{ry * 4:.0f}" fill="{ink.NIGHT}"/>')
        pen.glow_eye(c, px, py, max(ry * .42, 11))
    else:
        c.o.append(f'<rect x="{x - rx * 2:.0f}" y="{y - ry * 2:.0f}" width="{rx * 4:.0f}" height="{ry * 4:.0f}" fill="{IRIS}"/>')
        # the lid's shadow on the eyeball
        sh = np.vstack([U - (0, 40), (U + (0, ry * .26))[::-1]])
        c.o.append(f'<path d="{d(sh)}" fill="{IRIS_LO}"/>')
        if ring:
            c.o.append(f'<ellipse cx="{px:.1f}" cy="{py:.1f}" rx="{pw * .74:.1f}" ry="{ph * 1.05:.1f}" fill="#f6d266"/>')
        c.o.append(f'<rect x="{px - pw / 2:.1f}" y="{py - ph / 2:.1f}" width="{pw:.1f}" height="{ph:.1f}" rx="{ph * .45:.1f}" fill="{INK}"/>')
        g = max(5.5, ry * .13)
        c.o.append(f'<ellipse cx="{px - pw * .24:.1f}" cy="{py - ph * .12:.1f}" rx="{g:.1f}" ry="{g * .9:.1f}" fill="#fff"/>')
    c.o.append('</g></g>')
    stroke(c, curve(ell(x, y, rx, ry), True), 12 if rx > 40 else 10, closed=True, raw=True)


def eye(c, E, up, low=None, look=(-.2, None), p=1.0, s=1.0, lit=False, k=1.08, lidw=13, ring=True):
    """One eye. up and low are the lids' heights (left, middle, right) in ry
    from the centre, negative up; the iris shows only between them. look is
    the pupil's place in (rx, ry), its y under the upper lid when None; p
    its size."""
    x, y, rx, ry = E
    rx, ry = rx * s, ry * s
    U = curve(_line(x, y, rx, ry, up, 1.7))
    Lo = curve(_line(x, y, rx, ry, low, 1.7)) if low else np.array([(x + rx * 2, y + ry * 3), (x - rx * 2, y + ry * 3)])
    if low:
        Lo = Lo[::-1]
    pw, ph = rx * .96 * p, ry * .46 * p
    px = x + rx * look[0]
    if look[1] is None:
        py = max(_ylid(U, px) + ry * .14, y - ry * .5) + ph / 2
    else:
        py = y + ry * look[1]
    _iris(c, (x, y, rx, ry), U, Lo, px, py, pw, ph, lit, ring, low)
    stroke(c, _line(x, y, rx, ry, (up[0] + .04, up[1], up[2] - .02), k), lidw, taper=(0, 0))
    if low:
        stroke(c, _line(x, y, rx, ry, low, .98), 8 if rx > 40 else 7, taper=(1, 1))


def _at(E, q):
    """Points given in the eye's (rx, ry) units, a third value kept (a corner)."""
    x, y, rx, ry = E
    return [(x + rx * a[0], y + ry * a[1]) + tuple(a[2:]) for a in q]


def eye_at(c, E, up, low, look, p=1.0, lit=False):
    """An eye whose lids are any lines, as points in (rx, ry) with corners;
    the caller inks them. Returns the lower lid, left to right."""
    x, y, rx, ry = E
    U = curve(_at(E, up))
    Lo = curve(_at(E, low))
    _iris(c, E, U, Lo[::-1], x + rx * look[0], y + ry * look[1], rx * .96 * p, ry * .46 * p, lit, True, True)
    return Lo


def shut(c, E, pts, lit=False, w=14):
    """A closed eye: the lid over it in shade, its seam an arc; lit, the acid
    leaks out along the seam."""
    x, y, rx, ry = E
    c.o.append(f'<path d="{d(curve(ell(x, y, rx * .96, ry * .8), True))}" fill="{INK}" opacity="{LID}"/>')
    if lit:
        _halo(c, x, y + ry * .1, ry * .5)
        stroke(c, pts, w + 14, col=pen.GLOW)
        stroke(c, pts, w + 6, col=pen.ACID)
    stroke(c, pts, w)


def _mask(c):
    """Everything but the forelock and the near horn, which lie over the brows."""
    i = c.id('m')
    h = R.horn_d(R.near_horn())
    f = d(curve(R.FORELOCK, True))
    c.defs.append(f'<mask id="{i}" maskUnits="userSpaceOnUse" x="-200" y="-200" width="1400" height="1400">'
                  f'<rect x="-200" y="-200" width="1400" height="1400" fill="#fff"/>'
                  f'<path d="{f}" fill="#000" stroke="#000" stroke-width="16" stroke-linejoin="round"/>'
                  f'<path d="{h}" fill="#000" stroke="#000" stroke-width="16" stroke-linejoin="round"/></mask>')
    return i


STYLE = 'soft'


def _tuft(pts, w, seed=0):
    """A brow's outline along pts, from its inner end to its outer: full at
    the inner end, thinning to a point, its top edge ruffled by the hair."""
    L = curve(pts)
    n = len(L)
    T = np.gradient(L, axis=0)
    T /= np.hypot(T[:, 0], T[:, 1])[:, None]
    Nn = np.c_[-T[:, 1], T[:, 0]]
    t = np.linspace(0, 1, n)
    W = w * (.82 + .26 * np.sin(np.pi * np.minimum(1, t * 1.3))) * np.minimum(1, (1 - t) / .45 + .12)
    W *= np.minimum(1, t / .1 + .7)
    # the side away from the eye (up) is ruffled: a few soft hair bumps
    up = -Nn if np.mean(Nn[:, 1]) > 0 else Nn
    ruff = 1 + .16 * np.abs(np.sin(t * np.pi * 4.5 + seed)) * (t > .08) * (t < .85)
    A = L + up * (W / 2 * ruff)[:, None]
    B = L - up * (W / 2)[:, None]
    return A, B, L, W


def brows(c, near, far, wn=30, wf=24, op=BROW, more=None):
    """Both brows, one shade, under the forelock and the horn; their lower
    edge inked where the brow overhangs the eye. near and far run from the
    inner end to the outer."""
    m = _mask(c)
    Ps = [_tuft(near, wn), _tuft(far, wf, 1.3)]
    c.o.append(f'<g mask="url(#{m})"><g opacity="{op}">')
    for A, B, L, W in Ps:
        c.o.append(f'<path d="{d(np.vstack([A, B[::-1]]))}" fill="{INK}"/>')
    if more:
        more()
    c.o.append('</g>')
    if STYLE == 'edge':
        for (A, B, L, W), w in zip(Ps, (9, 7)):
            n = len(B)
            stroke(c, B[int(n * .04):int(n * .8)], w, raw=True, taper=(1, 1))
    c.o.append('</g>')


def ink_brows(c, fn):
    m = _mask(c)
    c.o.append(f'<g mask="url(#{m})">')
    fn()
    c.o.append('</g>')


def lines(c, *ps, w=7):
    for q in ps:
        stroke(c, q, w)


N, F = R.EYE_N, R.EYE_F


ICE, ICE_LO, ICE_HI, RIME = '#dff1fb', '#8fbcd8', '#ffffff', '#f7fbff'


def _frost(c, E, up, k, lit, icicles, seed, crust, wide=.3):
    """Rime riding a lid (its line as eye() inks it), its edge jagged, and
    fat icicles hanging off it into the eye; lit, the acid has frozen."""
    x, y, rx, ry = E
    L = curve(_line(x, y, rx, ry, (up[0] + .04, up[1], up[2] - .02), k))
    L = L[np.abs(L[:, 0] - x) < rx]
    n = len(L)
    r = random.Random(seed)
    ice, lo, hi = (pen.ACID, pen.ACID_LO, pen.ACID_HI) if lit else (ICE, ICE_LO, ICE_HI)
    ow = 5 if rx > 40 else 4
    for f, ln in icicles:
        px, py = L[int(f * (n - 1))]
        w = rx * wide
        tip = (px + r.uniform(-2, 2), py + ln, 1)
        shape(c, [(px - w / 2, py - 6, 1), (px + w / 2, py - 6, 1), (px + w * .3, py + ln * .5), tip, (px - w * .28, py + ln * .45)],
              ice, [([(px + w * .08, py - 6), (px + w / 2, py - 6), (px + w * .3, py + ln * .5), tip], lo)], ow)
        stroke(c, [(px - w * .2, py + 2), (px - w * .12, py + ln * .4)], ow, col=hi)
    top = []
    for j in range(0, n, 2):
        h = crust * (math.sin(math.pi * j / (n - 1)) ** .4) * (.75 + .5 * abs(math.sin(j * .9 + seed)))
        top.append((L[j][0], L[j][1] - h - 3))
    base = [(L[j][0], L[j][1] + 6 + 5 * abs(math.sin(j * 1.3 + seed))) for j in range(n - 1, -1, -2)]
    shape(c, top + base, RIME, [([(a, b + crust * .5) for a, b in top] + base, '#cfe9c0' if lit else ICE)], ow + 3)


def frostbit(c, level):
    """Forty below on the ridge and he hasn't blinked: the lids dragged down
    by rime, fat icicles hanging off them; the acid freezes too. Rare."""
    upF, upN = (-.2, -.3, -.05), (-.05, -.3, -.2)
    eye(c, F, upF, look=(-.18, .3), p=.9, lit=level >= 4, k=1.05)
    eye(c, N, upN, look=(-.2, .3), p=.9, lit=level >= 3, k=1.08)
    _frost(c, N, upN, 1.08, level >= 3, [(.16, 38), (.5, 18), (.8, 44)], 3, 20)
    _frost(c, F, upF, 1.05, level >= 4, [(.22, 28), (.72, 22)], 5, 14, .34)
    lines(c, [(470, 494), (522, 504), (572, 486)], w=7)
    brows(c, [(470, 392), (540, 372), (628, 380)], [(398, 384), (356, 372), (322, 392)], 30, 24)


def side_eye(c, level):
    """Eyeing you over his shoulder from under a hood: the lid breaks at a
    hard corner and cuts down across the glance."""
    for E, lv, w in ((F, 4, 12), (N, 3, 16)):
        Lo = eye_at(c, E, [(-1.6, -1.1), (-.35, -1.0), (.05, -.92, 1), (1.6, .45)],
                    [(-1.6, .55), (0, .5), (1.6, .3)], (.3, .0), p=.9, lit=level >= lv)
        # the hood: a heavy fold over the lid, darkest at the break
        hood = _at(E, [(-1.05, -.98), (-.35, -1.25), (.08, -1.2, 1), (1.1, -.2), (1.05, .05, 1), (.05, -.9, 1), (-.35, -.98)])
        c.o.append(f'<path d="{d(curve(hood, True))}" fill="{INK}" opacity=".55"/>')
        stroke(c, _at(E, [(-1.08, -.96), (-.35, -1.0), (.05, -.92, 1), (1.08, .12)]), w, taper=(.3, .1))
        x, rx = E[0], E[2]
        stroke(c, Lo[np.abs(Lo[:, 0] - x) < rx * .92], 7, raw=True)
    lines(c, [(470, 492), (522, 500), (572, 484)], w=7)
    brows(c, [(470, 386), (540, 370), (640, 402)], [(398, 370), (356, 360), (322, 384)], 34, 24)


def one_brow(c, level):
    """Not buying it: the near eye wide under a brow cocked high, the far
    one screwed down."""
    eye(c, F, (.3, -.38, .1), (.52, .4, .5), look=(-.1, .12), p=.8, lit=level >= 4, k=1.05)
    eye(c, N, (-.86, -.96, -.88), look=(-.16, -.05), p=.78, s=1.06, lit=level >= 3, lidw=11)
    lines(c, [(470, 494), (522, 506), (574, 490)], w=7)
    lines(c, [(318, 470), (352, 482), (388, 470)], w=7)
    brows(c, [(486, 384), (530, 344), (590, 330), (642, 348)], [(404, 410), (362, 400), (324, 410)], 30, 26)


def scowl(c, level):
    """Thunder: brows down hard to the nose, lids slanted in, lower lids up."""
    eye(c, F, (-1.0, -.2, .6), (.5, .4, .3), look=(.04, .14), p=.8, lit=level >= 4, k=1.05)
    eye(c, N, (.6, -.2, -1.0), (.3, .4, .5), look=(-.04, .14), p=.8, lit=level >= 3)
    # the furrow on the bridge of the nose
    lines(c, [(418, 436), (426, 462), (420, 490)], [(438, 448), (442, 476)], w=8)
    brows(c, [(490, 420), (556, 392), (624, 356)], [(410, 420), (362, 392), (320, 368)], 38, 30, op=.7)


def wide_awake(c, level):
    """Something moved on the ridge: eyes wide open, pupils pinned."""
    eye(c, F, (-1.2, -1.2, -1.2), look=(-.12, -.02), p=.5, s=1.1, lit=level >= 4, k=.9, lidw=10, ring=False)
    eye(c, N, (-1.2, -1.2, -1.2), look=(-.14, -.02), p=.5, s=1.14, lit=level >= 3, k=.9, lidw=10, ring=False)
    # the lids' creases, high over the eyes
    stroke(c, [(468, 388), (520, 364), (580, 380)], 8)
    stroke(c, [(322, 404), (356, 388), (392, 400)], 7)
    brows(c, [(494, 352), (548, 330), (608, 330), (648, 350)], [(398, 352), (352, 340), (318, 370)], 24, 20)


def wink(c, level):
    """Knows something you don't: the near eye squeezed shut, the far one bright."""
    lit = level >= 3
    shut(c, N, [(462, 438), (492, 420), (530, 416), (578, 432)], lit)
    # the squeeze: creases off the outer corner, the cheek pushed up
    lines(c, [(582, 430), (606, 418)], [(584, 444), (610, 448)], w=8)
    lines(c, [(470, 466), (522, 476), (574, 460)], w=9)
    eye(c, F, (-.8, -.9, -.8), look=(-.16, -.04), p=.72, lit=level >= 4, k=1.0, lidw=11)
    brows(c, [(484, 408), (540, 396), (600, 402), (642, 418)], [(398, 360), (352, 348), (320, 380)], 32, 24)


def snow_glare(c, level):
    """Squinting into the glare off the snow: slits, crow's feet, brows down."""
    eye(c, F, (-.1, -.46, -.1), (.56, -.02, .56), look=(-.1, -.2), p=.8, lit=level >= 4, k=1.02)
    eye(c, N, (-.1, -.46, -.1), (.6, .0, .56), look=(-.1, -.22), p=.8, lit=level >= 3)
    # crow's feet off the near eye's outer corner and the far one's
    lines(c, [(588, 412), (622, 396)], [(594, 430), (630, 428)], [(588, 448), (620, 462)], w=9)
    lines(c, [(318, 424), (300, 412)], [(316, 440), (296, 442)], w=8)
    # the cheeks pushed up under them
    lines(c, [(470, 462), (524, 474), (574, 460)], w=9)
    lines(c, [(324, 470), (354, 478), (384, 468)], w=7)
    brows(c, [(484, 404), (548, 392), (640, 398)], [(404, 404), (360, 396), (324, 406)], 36, 28)


def old_timer(c, level):
    """Forty winters up here: the eyes open, the lids drooping only at the
    outer corners (no lid across the eye), heavy bags, grizzled white brows."""
    eye(c, F, (-.1, -.78, -1.0), (.56, .5, .56), look=(-.2, None), p=.86, lit=level >= 4, k=1.05)
    eye(c, N, (-1.0, -.78, -.1), (.58, .52, .56), look=(-.22, None), p=.86, lit=level >= 3)
    lines(c, [(468, 498), (522, 510), (576, 494)], w=9)
    lines(c, [(482, 520), (528, 530), (568, 516)], [(320, 478), (352, 490), (386, 478)], w=7)
    lines(c, [(590, 440), (612, 448)], [(588, 454), (606, 466)], w=7)

    def grizzle():
        for pts, w, tufts in (([(470, 380), (520, 362), (572, 368), (614, 398, 1)], 36,
                               [((560, 360), (590, 340)), ((596, 380), (628, 372)), ((606, 398), (630, 414))]),
                              ([(316, 404, 1), (338, 380), (370, 372), (404, 384)], 28,
                               [((330, 384), (306, 372)), ((318, 402), (298, 404))])):
            for a, b in tufts:
                stroke(c, [a, ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 - 3), b], 16, col=INK)
            stroke(c, pts, w + 13, col=INK)
            for a, b in tufts:
                stroke(c, [a, ((a[0] + b[0]) / 2, (a[1] + b[1]) / 2 - 3), b], 8, col='#e9e3d6')
            stroke(c, pts, w, col='#e9e3d6')
            stroke(c, [(p[0] - 4, p[1] + 7) for p in pts[1:-1]], w * .34, col='#b9b1a1')
    ink_brows(c, grizzle)


EYES = {
    'side-eye': side_eye,
    'one-brow': one_brow,
    'scowl': scowl,
    'wide-awake': wide_awake,
    'wink': wink,
    'snow-glare': snow_glare,
    'old-timer': old_timer,
    'frostbit': frostbit,
}
# how often each turns up; frostbit is the rare one. No eye is cut flat
# across by its lid (PLAN.md's IP note on BAYC's half-lidded eye).
EYE_WEIGHTS = {'side-eye': 16, 'one-brow': 15, 'scowl': 14, 'snow-glare': 14, 'wide-awake': 13,
               'old-timer': 12, 'wink': 10, 'frostbit': 6}


# ---------------------------------------------------------------- horns

HC, HF, HB, HW, HT, HN = R.near_horn()
HM = len(HC)
GROOVE = [min(HM - 1, int(HM * ((k / R.NEAR['n']) ** (1 / .82)))) for k in range(1, R.NEAR['n'])]


def _front(i, pad=0, knuckle=True):
    e = HF[i] if knuckle else HC[i] - HN[i] * HW[i] / 2
    return e - HN[i] * pad


def _back(i, pad=0):
    return HB[i] + HN[i] * pad


def _across(i, f):
    """A point across the horn at i: f -0.5 is the front edge, 0.5 the back."""
    return HC[i] + HN[i] * HW[i] * f


def band(i0, i1, pad=5, bow=.12, knuckle=False):
    """The outline of a band round the horn from i0 to i1, a little proud of
    it, its two rims bowed the same way so it reads round."""
    F = [tuple(_front(i, pad, knuckle)) for i in range(i0, i1 + 1)]
    B = [tuple(_back(i, pad)) for i in range(i1, i0 - 1, -1)]
    m1 = tuple((F[-1][0] + B[0][0]) / 2 + HT[i1] * HW[i1] * bow)
    m0 = tuple((B[-1][0] + F[0][0]) / 2 + HT[i0] * HW[i0] * bow)
    m1 = tuple(((np.array(F[-1]) + np.array(B[0])) / 2 + HT[i1] * HW[i1] * bow))
    m0 = tuple(((np.array(B[-1]) + np.array(F[0])) / 2 + HT[i0] * HW[i0] * bow))
    return [F[0] + (1,)] + F[1:-1] + [F[-1] + (1,), m1, B[0] + (1,)] + B[1:-1] + [B[-1] + (1,), m0]


def strip(i0, i1, f0, f1):
    """A strip along the horn between two offsets across it, for shades."""
    a = [tuple(_across(i, f0)) for i in range(max(0, i0), min(HM, i1 + 1))]
    b = [tuple(_across(i, f1)) for i in range(min(HM - 1, i1), max(-1, i0 - 1), -1)]
    return a + b


def _rot(pts, a, o):
    ca, sa = math.cos(a), math.sin(a)
    return [((p[0] - o[0]) * ca - (p[1] - o[1]) * sa + o[0], (p[0] - o[0]) * sa + (p[1] - o[1]) * ca + o[1]) + tuple(p[2:]) for p in pts]


def _coat_on(c, i0, i1, level, drips=(.5,), lens=(46,), seed=0):
    """Acid of the decoration's own, from Dripping: a coat along its top, the
    drips hanging off it."""
    if level < 2:
        return
    top = [tuple(_front(i, 6)) for i in range(i0, i1 + 1, 2)]
    if top[0][0] > top[-1][0]:
        top = top[::-1]
    thick = {2: 12, 3: 15, 4: 18}[level]
    k = {2: 1, 3: 1.25, 4: 1.5}[level]
    x0, x1 = top[0][0], top[-1][0]
    dr = [(x0 + (x1 - x0) * f, l * k, 26, 13, -3) for f, l in zip(drips, lens)]
    R.coat(c, top, thick, dr, random.Random(seed + level))


# -- brass rings

BRASS, BRASS_LO, BRASS_HI = '#d9a63a', '#9a6a1d', '#f8de8e'


def _ring(c, i, h, rnd):
    i0, i1 = i - h, i + h

    def hammer():
        for _ in range(7):
            q = rnd.uniform(.08, .9)
            j = int(i0 + (i1 - i0) * q)
            f = rnd.uniform(-.4, .4)
            x, y = _across(j, f)
            r = rnd.uniform(4.5, 7)
            c.o.append(f'<ellipse cx="{x:.1f}" cy="{y:.1f}" rx="{r:.1f}" ry="{r * .7:.1f}" fill="{BRASS_LO if f > -.1 else "#b88a2c"}"/>')
        stroke(c, [tuple(_across(j, -.3)) for j in range(i0 + 1, i1)], 8, col=BRASS_HI, taper=(1, 1))
        # the lip it was rolled over
        stroke(c, [tuple(_across(i0 + 1, f) + HT[i0 + 1] * HW[i0 + 1] * .1) for f in (-.5, -.2, .1, .5)], 6, col=BRASS_LO, taper=(0, 0))
    shape(c, band(i0, i1, 8, .13), BRASS, [(strip(i0 - 3, i1 + 3, .08, .9), BRASS_LO)], 11, extra=hammer)


def brass_rings(c, level):
    """Three rings beaten from a pot the hut lost, one to a groove."""
    rnd = random.Random(5)
    for i in GROOVE[3:6]:
        _ring(c, i, 5 if i < 100 else 4, rnd)
    _coat_on(c, GROOVE[4] - 4, GROOVE[4] + 4, level, (.5,), (50,), 1)
    if level >= 3:
        _coat_on(c, GROOVE[3] - 4, GROOVE[3] + 4, level, (.6,), (36,), 2)


# -- cowbell

LEATHER, LEATHER_LO = '#8e3324', '#5e1f15'


def cowbell(c, level):
    """The hut's cowbell on a stitched strap: the last cow went down in October."""
    i = GROOVE[5]
    # the strap round the horn
    def stitch():
        for j in range(i - 4, i + 5, 2):
            x, y = _across(j, -.05)
            c.o.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="4" fill="#efe2c4"/>')
    shape(c, band(i - 5, i + 5, 5, .14), LEATHER, [(strip(i - 8, i + 8, .12, .9), LEATHER_LO)], 11, extra=stitch)
    a = _back(i + 1, 6)
    ax, ay = float(a[0]), float(a[1])
    swing = math.radians(-7)
    o = (ax, ay)
    top = ay + 64
    # the drop of the strap to the bell
    S = [(ax - 14, ay - 4, 1), (ax + 14, ay - 4, 1), (ax + 14, top + 4, 1), (ax - 14, top + 4, 1)]
    shape(c, _rot(S, swing, o), LEATHER, [(_rot([(ax + 2, ay - 10), (ax + 20, ay - 10), (ax + 20, top + 10), (ax + 2, top + 10)], swing, o), LEATHER_LO)], 11)
    stroke(c, _rot([(ax, ay + 6), (ax, top - 6)], swing, o), 6, col='#efe2c4', taper=(0, 0), rough=0)
    bx = ax
    bell = [(bx - 20, top, 1), (bx + 20, top, 1), (bx + 30, top + 26), (bx + 36, top + 58), (bx + 50, top + 86, 1),
            (bx, top + 94), (bx - 50, top + 86, 1), (bx - 36, top + 58), (bx - 30, top + 26)]

    def body():
        stroke(c, [(bx - 34, top + 52), (bx, top + 60), (bx + 34, top + 52)], 6, taper=(0, 0), rough=0)
        stroke(c, [(bx - 22, top + 16), (bx - 26, top + 44), (bx - 34, top + 74)], 9, col=BRASS_HI)
        # a stamped edelweiss
        for q in range(5):
            t = q * 2 * math.pi / 5 - math.pi / 2
            c.o.append(f'<ellipse cx="{bx + 6 + math.cos(t) * 9:.1f}" cy="{top + 36 + math.sin(t) * 9:.1f}" rx="6" ry="6" fill="#f3e6bf"/>')
        c.o.append(f'<circle cx="{bx + 6:.1f}" cy="{top + 36:.1f}" r="5" fill="{BRASS_LO}"/>')
    # the clapper, under the lip
    shape(c, _rot(ell(bx + 4, top + 100, 12, 11), swing, o), '#3a3230', [], 9)
    shape(c, _rot(bell, swing, o), BRASS, [(_rot([(bx + 8, top - 10), (bx + 60, top + 20), (bx + 60, top + 110), (bx + 14, top + 110), (bx + 18, top + 40)], swing, o), BRASS_LO)], 12, extra=body)
    # its lip, a rolled rim
    shape(c, _rot([(bx - 54, top + 82, 1), (bx, top + 88), (bx + 54, top + 82, 1), (bx + 52, top + 98, 1), (bx, top + 104), (bx - 52, top + 98, 1)], swing, o),
          '#c48f2c', [], 10)
    if level >= 2:
        P = _rot([(bx - 6, top + 8)], swing, o)[0]
        pen.splash(c, P[0], P[1], 18 + 4 * (level - 2), random.Random(3), run=0, beads=2)
        L = _rot([(bx - 30, top + 104)], swing, o)[0]
        pen.drop(c, L[0], L[1] + 16 + 10 * (level - 2), 9 + 2 * (level - 2))
    _coat_on(c, i - 5, i + 5, level, (.45,), (30,), 4)


# -- sling, carabiner and the hut's mug

SLING, SLING_LO, SLING_HI = '#6d45c9', '#47288f', '#a68cf0'
STEEL, STEEL_LO = '#cdd2d8', '#8a9099'


def sling(c, level):
    """A climbing sling girth-hitched round the horn, a carabiner, and the hut's
    enamel mug clipped on: nobody is going up, so the gear holds the coffee."""
    i = GROOVE[4]
    a = _back(i, 4)
    ax, ay = float(a[0]), float(a[1])
    kx, ky = ax + 6, ay + 86      # the carabiner's top
    # the two legs of the sling down to the carabiner, behind the hitch
    for dx in (-16, 14):
        stroke(c, [(ax + dx, ay - 6), (ax + dx * .6 + 2, ay + 40), (kx + dx * .3, ky + 4)], 30, taper=(0, 0))
        stroke(c, [(ax + dx, ay - 6), (ax + dx * .6 + 2, ay + 40), (kx + dx * .3, ky + 4)], 17, col=SLING, taper=(0, 0), rough=.5)
    # the hitch round the horn
    def weave():
        stroke(c, [tuple(_across(j, -.06)) for j in range(i - 3, i + 4)], 6, col=SLING_HI, taper=(1, 1))
        for j in (i - 2, i + 2):
            stroke(c, [tuple(_across(j, f)) for f in (-.3, 0, .3)], 6, col=SLING_LO, taper=(0, 0))
    shape(c, band(i - 4, i + 4, 6, .14), SLING, [(strip(i - 7, i + 7, .14, .9), SLING_LO)], 11, extra=weave)
    # the mug, its handle through the carabiner
    bx, by = kx - 6, ky + 66
    mx, top = bx - 34, by + 8
    for w, col in ((24, INK), (11, '#f1ece0')):
        stroke(c, [(mx + 20, top + 12), (bx - 2, by - 4), (mx + 50, top + 14), (mx + 22, top + 40)], w, taper=(0, 0), col=col, rough=.3)
    mug = [(mx - 28, top, 1), (mx + 28, top, 1), (mx + 26, top + 58, 1), (mx - 26, top + 58, 1)]

    def enamel():
        c.o.append(f'<path d="M{mx - 40} {top + 46}H{mx + 40}V{top + 70}H{mx - 40}Z" fill="#2b4f8a"/>')
        c.o.append(f'<path d="M{mx + 8} {top - 10}H{mx + 40}V{top + 70}H{mx + 6}Z" fill="{INK}" opacity=".14"/>')
        stroke(c, [(mx - 16, top + 16), (mx - 17, top + 38)], 7, col='#ffffff')
        # a chip off the enamel
        c.o.append(f'<path d="{d(curve([(mx + 6, top + 22), (mx + 16, top + 18), (mx + 18, top + 30), (mx + 8, top + 33)], True))}" fill="#3a3230"/>')
    shape(c, mug, '#f1ece0', [], 11, extra=enamel)
    # its rim, blue enamel round the dark inside
    shape(c, ell(mx, top, 29, 9, 0, 12), '#2b4f8a', [], 9)
    c.o.append(f'<ellipse cx="{mx:.1f}" cy="{top + 1:.1f}" rx="19" ry="4.5" fill="#3a2418"/>')
    # the carabiner, gate on the right, a locking sleeve
    K = [(kx - 16, ky + 4), (kx + 6, ky - 4), (kx + 22, ky + 10), (kx + 24, ky + 40), (kx + 12, ky + 64), (kx - 6, ky + 68), (kx - 20, ky + 52), (kx - 22, ky + 22)]
    stroke(c, K, 24, closed=True, raw=False)
    stroke(c, K, 11, closed=True, col=STEEL, rough=.3)
    stroke(c, [(kx - 18, ky + 14), (kx - 21, ky + 32)], 6, col='#ffffff', taper=(1, 1))
    shape(c, [(kx + 15, ky + 18, 1), (kx + 33, ky + 22, 1), (kx + 31, ky + 40, 1), (kx + 13, ky + 36, 1)], '#f08a24', [], 9)
    if level >= 2:
        # the mug has caught the acid and brims over
        c.o.append(f'<ellipse cx="{mx:.1f}" cy="{top + 1:.1f}" rx="20" ry="5" fill="{pen.ACID}"/>')
        R.coat(c, [(mx - 27, top + 2), (mx - 8, top + 6), (mx + 10, top + 6), (mx + 27, top + 2)], 7 + 2 * (level - 2),
                 [(mx - 8, 26 + 14 * (level - 2), 18, 10, 0)], random.Random(level + 30))
        pen.drop(c, mx - 7, top + 96 + 10 * (level - 2), 8 + 2 * (level - 2))
    _coat_on(c, i - 4, i + 4, level, (.5,), (34,), 6)


# -- prayer flags

FLAGS = ['#2f6db5', '#f4efe2', '#d23c2c', '#3f8f4a', '#f2c21d']


def prayer_flags(c, level):
    """A string of prayer flags left by a climber who came down in a hurry,
    tied from the horn's crown to its tip."""
    i0, i1 = GROOVE[2] + 2, GROOVE[6] - 4
    A, B = _back(i0, 2), _back(i1, 2)
    # the string's sag, a parabola
    n = 40
    t = np.linspace(0, 1, n)
    S = A[None, :] * (1 - t)[:, None] + B[None, :] * t[:, None]
    S[:, 1] += 84 * 4 * t * (1 - t)
    stroke(c, [tuple(p) for p in S], 9, taper=(0, 0), raw=True)
    # the knots round the horn
    for i in (i0, i1):
        stroke(c, [tuple(_front(i, 4, False)), tuple(_across(i, 0) + HT[i] * 6), tuple(_back(i, 4))], 13, taper=(0, 0))
        stroke(c, [tuple(_front(i, 4, False)), tuple(_across(i, 0) + HT[i] * 6), tuple(_back(i, 4))], 6, col='#e8dcc0', taper=(0, 0), rough=0)
    rnd = random.Random(2)
    for k, col in enumerate(FLAGS):
        u = .13 + k * .185
        j = int(u * (n - 1))
        p = S[j]
        tg = S[min(n - 1, j + 1)] - S[max(0, j - 1)]
        tg = tg / np.hypot(*tg)
        a0 = p - tg * 20
        a1 = p + tg * 20
        h = 46 + rnd.uniform(-3, 3)
        fl = rnd.uniform(-6, 6)
        P = [tuple(a0) + (1,), tuple(a1) + (1,), (a1[0] + 4 + fl, a1[1] + h, 1), ((a0[0] + a1[0]) / 2 + fl, (a0[1] + a1[1]) / 2 + h + 6), (a0[0] + fl, a0[1] + h - 2, 1)]
        def mark(col=col, a0=a0, a1=a1, h=h, fl=fl):
            # the printed horse and lines, as a darker block
            cx, cy = (a0[0] + a1[0]) / 2 + fl * .5, (a0[1] + a1[1]) / 2 + h * .52
            c.o.append(f'<ellipse cx="{cx:.1f}" cy="{cy:.1f}" rx="10" ry="12" fill="{lighten(col, -.3)}"/>')
            c.o.append(f'<path d="M{a1[0] - 10:.1f} {a1[1]:.1f}L{a1[0] + 10:.1f} {a1[1]:.1f}L{a1[0] + 10 + fl:.1f} {a1[1] + h + 4:.1f}L{a1[0] - 6 + fl:.1f} {a1[1] + h:.1f}Z" fill="{INK}" opacity=".16"/>')
        shape(c, P, col, [], 9, extra=mark)
    if level >= 2:
        p = S[int(.5 * (n - 1))]
        pen.splash(c, float(p[0]) + 4, float(p[1]) + 22, 16 + 3 * (level - 2), random.Random(8), run=30 + 20 * (level - 2), beads=2)
    _coat_on(c, i0 - 3, i0 + 3, level, (.5,), (20,), 7)


# -- the tally

def tally(c, level):
    """Days snowed in, cut into the horn and rubbed with chalk, five to a gate."""
    def cut(q, j):
        # cut with a knife, the cut rubbed with chalk so it shows
        q = np.array(q, float)
        stroke(c, q, 18, taper=(0, 0), rough=.4, raw=False)
        inner = [q[0] * .88 + q[1] * .12, q[1], q[2] * .88 + q[1] * .12]
        stroke(c, [tuple(p) for p in inner], 8, col='#f3ead2', taper=(0, 0), rough=.4)

    def gate(js, slash=True):
        for j in js:
            cut([tuple(_across(j, -.32)), tuple(_across(j, -.02)), tuple(_across(j, .3))], j)
        if slash:
            m = (js[0] + js[-1]) // 2
            cut([tuple(_across(js[0] - 2, .24)), tuple(_across(m, -.02)), tuple(_across(js[-1] + 2, -.28))], m)
    g = GROOVE
    gate([g[3] + 3, g[3] + 7, g[3] + 11, g[3] + 15])
    gate([g[4] + 3, g[4] + 7, g[4] + 11, g[4] + 15])
    gate([g[5] + 3, g[5] + 7, g[5] + 11], slash=False)
    _coat_on(c, g[4] - 6, g[4] + 6, level, (.5,), (40,), 9)


# -- the trail blaze

RED, WHITE = '#d4362b', '#f4efe2'


def trail_blaze(c, level):
    """Painted red-white-red like the waymarks on the path: so they find him."""
    g = GROOVE
    i0, i1 = g[3] + 1, g[5] - 1
    k = (i1 - i0) / 3
    cuts = [i0, int(round(i0 + k)), int(round(i0 + 2 * k)), i1]
    rnd = random.Random(12)

    def painted(a, b, col):
        P = band(a, b, 2, .1, knuckle=True)
        shape(c, P, col, [(strip(a - 3, b + 3, .1, .9), lighten(col, -.22))], 9,
              extra=lambda: stroke(c, [tuple(_across(j, -.28)) for j in range(a + 1, b)], 7, col=lighten(col, .3)))
    painted(cuts[0], cuts[1], RED)
    painted(cuts[2], cuts[3], RED)
    painted(cuts[1], cuts[2], WHITE)
    # the knuckle's groove still cut through the paint
    for i in g[3:6]:
        if i0 < i < i1:
            a = HF[i]
            b = HC[i] + HN[i] * HW[i] * .3
            stroke(c, [tuple(a), tuple((a + b) / 2 + HT[i] * 9), tuple(b)], 9)
    # a run of red paint off the underside
    j = (cuts[2] + cuts[3]) // 2
    x, y = _back(j, 2)
    shape(c, [(x - 12, y - 8), (x + 10, y - 8), (x + 6, y + 22), (x + 8, y + 34), (x, y + 44), (x - 8, y + 34), (x - 6, y + 18)], RED, [], 8)
    _coat_on(c, cuts[1], cuts[2], level, (.4,), (44,), 11)


# -- the gilded tip

GOLD, GOLD_LO, GOLD_HI = '#f0bf2c', '#b47c14', '#fff2b0'


def gilded(c, level):
    """The tip leafed in gold: the one thing in the hut worth anything."""
    i0 = GROOVE[5] + 6
    P = [tuple(_front(i, 3)) for i in range(i0, HM)] + [tuple(_back(i, 3)) for i in range(HM - 1, i0 - 1, -1)]
    m0 = (_front(i0, 3) + _back(i0, 3)) / 2 + HT[i0] * HW[i0] * .12
    P = [P[0] + (1,)] + P[1:len(P) - 1] + [P[-1] + (1,), tuple(m0)]

    def leaf():
        stroke(c, [tuple(_across(i, -.26)) for i in range(i0 + 2, HM - 4, 2)], 9, col=GOLD_HI, taper=(1, 1))
        for i in range(i0 + 5, HM - 5, 5):
            stroke(c, [tuple(_across(i, -.1)), tuple(_across(i + 2, .3))], 5, col='#ffe27a', taper=(1, 1))
    shape(c, P, GOLD, [(strip(i0 - 2, HM - 1, .08, .9), GOLD_LO)], 11, extra=leaf)
    # the collar where the leaf ends: a twisted gold wire
    for j, f in ((i0 - 3, None),):
        shape(c, band(i0 - 3, i0 + 1, 7, .12), '#c98f1e', [], 10,
              extra=lambda: [c.o.append(f'<ellipse cx="{_across(i0 - 1, q)[0]:.1f}" cy="{_across(i0 - 1, q)[1]:.1f}" rx="5" ry="4" fill="{GOLD_HI}"/>') for q in (-.38, -.13, .12, .37)])
    # a glint
    x, y = _front(HM - 16, 22)
    shape(c, [(x, y - 26, 1), (x + 6, y - 6), (x + 26, y, 1), (x + 6, y + 6), (x, y + 26, 1), (x - 6, y + 6), (x - 26, y, 1), (x - 6, y - 6)], '#fffbe6', [], 7)
    _coat_on(c, i0 - 3, i0 + 10, level, (.55,), (40,), 13)


HORNS = {
    'brass-rings': brass_rings,
    'cowbell': cowbell,
    'sling': sling,
    'prayer-flags': prayer_flags,
    'tally': tally,
    'trail-blaze': trail_blaze,
    'gilded': gilded,
}
HORN_WEIGHTS = {'tally': 20, 'brass-rings': 18, 'trail-blaze': 17, 'cowbell': 15, 'sling': 13, 'prayer-flags': 10, 'gilded': 7}


def eyes(c, name, level=0):
    EYES[name](c, level)


def horn(c, name, level=0):
    HORNS[name](c, level)

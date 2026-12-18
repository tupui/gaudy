"""The Last Hut, as first drawn (tools/hut.py, tools/ink.py), cut into the
page's slots and kept whole inside the frame.

The drawing, the brush and the expressions are hut.py's. What changes:
the figure is scaled about the bottom centre so nothing reaches the top,
left or right edge; the far horn curls lower so it fits; each layer is
its own document, cut at the slot markers like build_layers.py did.
"""
import math
import sys
import os

sys.path.insert(0, os.path.join(os.path.dirname(os.path.abspath(__file__)), '..'))
import numpy as np  # noqa: E402

import ink  # noqa: E402
from ink import INK, Cv, curve, d, dots, ell, hatch, lighten, shape, stroke  # noqa: E402

# the whole figure, scaled about the bottom centre
FIT = .87


class Rig(Cv):
    """ink's canvas without a background, able to take pen.py's calls too."""

    def __init__(self, seed, fit=None):
        super().__init__(seed, '#000')
        self.fit = FIT if fit is None else fit
        self.o = []
        self.body = self.o

    def add(self, s):
        self.o.append(s)

    def id(self, p='k'):
        self.n += 1
        return f'{p}{self.n}'

    def clip(self, d_, fn):
        i = self.id('c')
        self.defs.append(f'<clipPath id="{i}"><path d="{d_}"/></clipPath>')
        self.o.append(f'<g clip-path="url(#{i})">')
        fn()
        self.o.append('</g>')

    def group(self, fn, transform=''):
        self.o.append(f'<g transform="{transform}">' if transform else '<g>')
        fn()
        self.o.append('</g>')

    def svg(self, px=900):
        g = f'translate(500 1000) scale({self.fit}) translate(-500 -1000)'
        return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1000 1000" width="{px}" height="{px}">'
                f'<defs>{"".join(self.defs)}</defs><g transform="{g}">{"".join(self.o)}</g></svg>')


def horn_geom(base, mid, tip, w, n):
    """A horn's centre line C, its knuckled front edge, its back edge and width W."""
    C = curve([base] + mid + [tip])
    m = len(C)
    T = np.gradient(C, axis=0)
    T /= np.hypot(T[:, 0], T[:, 1])[:, None]
    N = np.c_[-T[:, 1], T[:, 0]]
    t = np.linspace(0, 1, m)
    W = w * (1 - t) ** .62 + 5
    bump = np.abs(np.sin(t ** .82 * math.pi * n)) * .30 * W * (t < .9)
    return C, C - N * (W / 2 + bump)[:, None], C + N * (W / 2)[:, None], W, T, N


def horn_d(geom):
    C, out, inn = geom[:3]
    return d(np.vstack([out[::5], inn[::-5]]))


def horns(c, base, mid, tip, w, col, n):
    """A tapered arc with the knuckled front edge that makes an ibex an ibex."""
    C = curve([base] + mid + [tip])
    m = len(C)
    T = np.gradient(C, axis=0)
    T /= np.hypot(T[:, 0], T[:, 1])[:, None]
    N = np.c_[-T[:, 1], T[:, 0]]
    t = np.linspace(0, 1, m)
    W = w * (1 - t) ** .62 + 5
    bump = np.abs(np.sin(t ** .82 * math.pi * n)) * .30 * W * (t < .9)
    out = C - N * (W / 2 + bump)[:, None]
    inn = C + N * (W / 2)[:, None]
    P = [tuple(p) for p in np.vstack([out[::5], inn[::-5]])]
    mid2 = [tuple(p) for p in np.vstack([(C + N * (W * .06)[:, None])[::6], (inn + N * 8)[::-6]])]
    shape(c, P, col, [(mid2, lighten(col, -.3))], 13)
    for k in range(1, n):
        i = min(m - 1, int(m * ((k / n) ** (1 / .82))))
        if t[i] > .88:
            continue
        a = out[i]
        b = C[i] + N[i] * W[i] * .30
        stroke(c, [tuple(a), tuple((a + b) / 2 + T[i] * 9), tuple(b)], 9)
    return out, inn, C, W


FAR_HORN = ((452, 268), [(436, 160), (482, 66), (590, 14)], (742, 22))
NEAR_HORN = ((592, 300), [(578, 170), (650, 60), (780, 40)], (945, 120))
NEAR = dict(w=116, n=8)   # the near horn's base width and knuckles

# where a stem enters the mouth: the front corner of the lips, on the
# muzzle's edge; the head layer, drawn over the chew, covers anything to the
# right of it. MOUTH_LINE is the lips' line, front to back.
MOUTH = (220, 706)
MOUTH_LINE = [(222, 708), (270, 704), (330, 704), (400, 716), (462, 690), (474, 668)]

# what the eye layer draws over: the eyes (x, y, rx, ry), the brows' centre
# lines, and the shapes in front of the brows it must stay under
EYE_N = (520, 428, 58, 44)
EYE_F = (356, 432, 36, 32)
BROW_N = [(446, 392), (510, 358), (600, 378)]
BROW_F = [(330, 394), (356, 374), (396, 386)]
FORELOCK = [(400, 300), (380, 350), (404, 410, 1), (424, 372), (446, 420, 1), (470, 366), (498, 396, 1), (512, 330), (560, 270), (470, 240)]


def near_horn():
    return horn_geom(*NEAR_HORN, NEAR['w'], NEAR['n'])


def eye(c, x, y, rx, ry, eyec, lo, lid, look=-.2, lit=False, glow=None):
    """hut.py's eye: the iris fills it, a level pupil, a heavy lid line.
    lid is where the lid's edge crosses the eye, from -1 (open, at the top)
    to 0 (half down, hut.py's own)."""
    def inner():
        px = x + rx * look
        ly = y + ry * lid
        if lit:
            glow(c, px + rx * .15, max(ly + ry * .4, y + ry * .1), ry * .34)
        else:
            py = max(ly + ry * .16, y - ry * .3)
            h = ry * .46
            c.o.append(f'<rect x="{px - rx * .48:.0f}" y="{py:.0f}" width="{rx * .96:.0f}" height="{h:.0f}" rx="{ry * .2:.0f}" fill="{INK}"/>'
                       f'<circle cx="{px - rx * .2:.0f}" cy="{py + h * .35:.0f}" r="5" fill="#fff"/>')
        c.o.append(f'<path d="M{x - rx * 1.4} {y - ry * 1.6}H{x + rx * 1.4}V{ly - ry * .1}L{x - rx * 1.4} {ly + ry * .12}Z" fill="{lo}"/>')
        stroke(c, [(x - rx * 1.3, ly + ry * .1), (x, ly), (x + rx * 1.3, ly - ry * .08)], 13, taper=(0, 0))
    shape(c, ell(x, y, rx, ry), ink.NIGHT if lit else eyec, [], 12, extra=inner)


import hut  # noqa: E402
import ink  # noqa: E402
import random  # noqa: E402

import pen  # noqa: E402

# expressions: near and far lid, where the pupils look, brow lift
# (near, far) and whether the eye has bags. 'deadpan' is hut.py's own.
FACES = dict(
    deadpan=dict(lid=(0, 0), look=-.2, brow=(0, 0), bags=True),
    hooded=dict(lid=(-.38, -.32), look=-.12, brow=(6, 4), bags=True),
    skeptic=dict(lid=(-.42, -.1), look=-.22, brow=(-14, 14), bags=True),
    side=dict(lid=(-.34, -.3), look=-.42, brow=(4, 0), bags=False),
    squint=dict(lid=(-.22, -.18), look=-.1, brow=(10, 8), bags=True),
)


MOLTEN = '#6fa524'


def look(sk, level=0):
    """A member's colours; at Molten the acid has turned it green, horns and all but the horn."""
    fur = sk['fur']
    v = dict(fur=fur, lo=lighten(fur, -.25), lo2=lighten(fur, -.48), hi=lighten(fur, .35), horn=sk.get('horn', '#a58b62'),
             beard=sk.get('beard') or lighten(fur, -.48), ear=lighten('#d99a8a', -.1), muzzle=lighten(fur, .35), molten=level >= 4)
    if level >= 4:
        # a deeper, toxic green than the acid itself, so the pour still stands out on it
        a = MOLTEN
        v.update(fur=a, lo=lighten(a, -.25), lo2=lighten(a, -.48), hi=lighten(a, .3), muzzle=lighten(a, .28),
                 beard=lighten(a, -.3), ear=lighten(a, -.45))
    return v


# hut.py's pours: the crown's and the near horn's top edges, and their drips
# (t along the edge, length, width). VARY stretches each third drip so the
# skins don't pour alike.
CROWN_TOP = [(336, 400), (350, 338), (394, 294), (470, 250), (570, 250), (654, 294), (690, 380)]
CROWN_DRIPS = [(.05, 34, 15), (.31, 230, 27), (.46, 62, 18), (.64, 44, 18), (.8, 150, 24), (.965, 240, 27)]
HORN_TOP = [(690, 86), (760, 46), (860, 66), (950, 112)]
HORN_DRIPS = [(.2, 130, 22), (.5, 66, 18), (.76, 170, 23), (.95, 60, 15)]
VARY = [(1, 1, 1), (.8, 1.2, .9), (1.15, .85, 1.1)]


def coat(c, top, thick, drips, rnd=None, w=11, on=None, seed=0, drops=()):
    """ink.goo along `top`, `thick` deep in the middle and thinner at the ends.
    Drips are (t, length, width), or pen.coat's (x, length, foot, stream[, sway])."""
    top = [tuple(p[:2]) for p in top]
    n = len(top)
    bottom = [(x + (2 if j == n - 1 else 0), y + thick * (.45 + .55 * math.sin(math.pi * j / max(1, n - 1))) + 4)
              for j, (x, y) in enumerate(top)]
    x0, x1 = top[0][0], top[-1][0]
    dr = []
    for q in drips:
        if len(q) == 3:
            dr.append(q)
        else:
            x, length, foot, stream = q[:4]
            dr.append(((x - x0) / (x1 - x0) if x1 != x0 else .5, length, stream * 1.2))
    dr = [q for q in dr if 0 <= q[0] <= 1 and q[1] > 0]
    old = c.r
    c.r = rnd or random.Random(seed)
    ink.goo(c, top, bottom, dr, w=w, drops=drops)
    c.r = old
HEAD = [(392, 300), (470, 256), (570, 256), (650, 300), (682, 380), (676, 470), (630, 560), (570, 640), (530, 710), (480, 762),
        (400, 782), (310, 776), (246, 742), (222, 690), (232, 620), (268, 552), (300, 470), (326, 400), (350, 340)]
NECK = [(470, 560), (690, 440), (770, 620), (800, 800), (700, 850), (520, 850), (430, 800)]
def far_horn(c, sk, level=0):
    v = look(sk, level)
    out, inn, C, W = horns(c, *FAR_HORN, 92, lighten(v['horn'], -.2), 7)
    if level >= 3:
        n = len(C)
        top = [tuple(p) for p in out[int(n * .36):int(n * .72):6]]
        k = 1.4 if level >= 4 else 1
        coat(c, top, 26, [(.4, 90 * k, 21), (.85, 150 * k, 24)], seed=4 + sk.get('i', 0))


def neck(c, sk, level=0):
    v = look(sk, level)
    shape(c, NECK, v['lo'], [([(700, 440), (800, 640), (820, 820), (700, 860), (700, 640)], v['lo2'])], 13)
    hatch(c, [(560, 700), (600, 760), (690, 790)], 70, 50, 10, 9)
    hatch(c, [(690, 560), (730, 640), (750, 720)], 75, 46, 9, 9)


def head(c, sk, level=0, face=None):
    """Ears, beard, face, muzzle, forelock and the near horn, and the acid on
    them. What it chews is its own slot (chew.py), drawn under this one: the
    head's lips cover the stem's end, so it is held in the mouth. The eyes are their own slot (flair.py), unless
    `face` names one of FACES."""
    v = look(sk, level)
    f = FACES.get(face)
    fur, lo, lo2, hi = v['fur'], v['lo'], v['lo2'], v['hi']
    i = sk.get('i', 0)
    r = c.r
    shape(c, [(370, 352), (290, 318), (196, 322, 1), (236, 372), (320, 398), (380, 400)], lo, [], 12)
    shape(c, [(640, 370), (740, 322), (870, 330, 1), (846, 400), (760, 446), (660, 446)], fur,
          [([(660, 400), (750, 360), (850, 342), (800, 410), (720, 436)], v['ear'])], 13)
    shape(c, [(330, 742), (318, 830), (346, 900), (352, 965, 1), (388, 920), (400, 972, 1), (430, 900), (450, 930, 1), (470, 840), (480, 740)],
          v['beard'], [], 12)
    for p in ([(360, 770), (356, 840), (372, 900)], [(400, 770), (404, 850), (398, 920)], [(440, 770), (442, 830), (428, 890)]):
        stroke(c, p, 7, col=lighten(v['beard'], .28))
    hd_d = d(curve(HEAD, True))
    def hd():
        for (x0, y0, x1, y1, n) in ((560, 300, 660, 520, 34), (470, 560, 600, 680, 20)):
            for _ in range(n):
                x, y = r.uniform(x0, x1), r.uniform(y0, y1)
                stroke(c, [(x, y), (x - 7, y + 14), (x - 10, y + 30)], 5, col=lo2 if r.random() < .5 else lo)
        c.o.append(f'<path d="{d(curve([(300, 480), (340, 420), (392, 440), (400, 540), (380, 620), (330, 640), (250, 620)], True))}" fill="{hi}" opacity=".55"/>')
    shape(c, HEAD, fur, [([(590, 250), (700, 320), (710, 470), (640, 590), (540, 740), (450, 800), (330, 800), (440, 720), (530, 600), (590, 500), (610, 380)], lo)],
          15, extra=hd)
    shape(c, [(222, 640), (262, 586), (340, 566), (430, 588), (486, 640), (494, 700), (460, 760), (390, 786), (300, 780), (240, 748), (216, 700)], v['muzzle'],
          [([(494, 650), (500, 740), (440, 800), (300, 800), (236, 756), (330, 762), (420, 742), (464, 690)], lighten(v['muzzle'], -.2))], 13)
    shape(c, [(224, 632), (258, 588), (330, 580), (372, 604), (352, 640), (304, 658), (250, 664)], lo2,
          [([(240, 624), (270, 598), (326, 590), (290, 608), (256, 636)], lo)], 11)
    shape(c, ell(268, 630, 17, 9, -32), INK, [], 0)
    shape(c, ell(332, 620, 20, 9, -14), INK, [], 0)
    stroke(c, [(300, 658), (302, 684), (296, 700)], 8)
    stroke(c, MOUTH_LINE, 13)
    stroke(c, [(466, 664), (484, 676), (486, 698)], 8)
    stroke(c, [(330, 752), (372, 756), (404, 746)], 7)
    dots(c, lambda q: (q.uniform(390, 450), q.uniform(630, 680)), 7, lo2, 3, 5)
    if f:
        for (x, y, rx, ry), lid in zip((EYE_F, EYE_N), (f['lid'][1], f['lid'][0])):
            eye(c, x, y, rx, ry, sk.get('eyec', '#e9b949'), lo, lid, f['look'])
        if f['bags']:
            stroke(c, [(462, 486), (520, 498), (576, 478)], 9)
            stroke(c, [(480, 508), (526, 518), (566, 504)], 6)
            stroke(c, [(322, 474), (352, 484), (384, 476)], 7)
        bn, bf = f['brow']
        stroke(c, [(446, 392 - bn * .4), (510, 358 - bn), (600, 378 - bn * .6)], 26, col=lo2)
        stroke(c, [(330, 394 - bf * .4), (356, 374 - bf), (396, 386 - bf * .6)], 22, col=lo2)
    stroke(c, [(400, 470), (384, 530), (392, 566)], 7)
    shape(c, FORELOCK, lo2, [], 11)
    g = near_horn()
    horns(c, *NEAR_HORN, NEAR['w'], v['horn'], NEAR['n'])
    acid(c, i, level)


def acid(c, i, level):
    """The head's acid at a level, cumulative, for skin i."""
    # the acid, cumulative, poured the way hut.py poured it: a thick cap,
    # long drips with a shaded side and a gloss streak, drops in the air
    var = VARY[i % 3]  # only the horn's drips vary by skin: the crown and chin pour alike, so scars and snow can be masked under them
    if level == 1:
        coat(c, HORN_TOP[:3], 22, [(.55, 56, 18)], seed=i)
    if level >= 2:
        coat(c, HORN_TOP, {2: 24, 3: 36, 4: 44}[level], [(t, l * var[j % 3] * (.6 if level == 2 else 1), q) for j, (t, l, q) in enumerate(HORN_DRIPS)],
             seed=10 + i, drops=[(880, 360, 13)] if level >= 3 else ())
    if level == 2:
        coat(c, CROWN_TOP, 26, [(t, l * .5, q * .9) for t, l, q in CROWN_DRIPS if l > 100], seed=20 + i)
    if level >= 3:
        k = 1.25 if level >= 4 else 1
        coat(c, CROWN_TOP, 70 if level == 3 else 84, [(t, l * k, q) for t, l, q in CROWN_DRIPS], seed=30 + i,
             drops=[(676, 700, 14)])
        stroke(c, [(386, 322), (430, 292)], 13, col=ink.GLOSS)
    if level >= 4:
        for p, w in (([(318, 470), (300, 540)], 12), ([(400, 610), (440, 630)], 11), ([(700, 370), (780, 346)], 9), ([(660, 470), (630, 545)], 9)):
            stroke(c, p, w, col=ink.GLOSS)
        ink.goo(c, [(226, 740), (310, 782), (400, 790), (490, 764), (560, 690)], [(220, 752), (310, 800), (400, 812), (496, 782), (574, 696)],
                [(.05, 90, 21), (.22, 130, 24), (.42, 140, 28), (.62, 120, 25), (.86, 110, 22)])
        ink.goo(c, [(664, 440), (760, 444), (852, 396)], [(660, 456), (764, 462), (862, 402)], [(.15, 90, 18), (.5, 190, 25), (.86, 100, 18)])
        ink.goo(c, [(200, 330), (240, 374), (330, 400)], [(196, 344), (240, 390), (334, 414)], [(.25, 130, 18), (.7, 60, 14)])


def member(c, fur, horn='#a58b62', beard=None, eyec='#e9b949', chew='edelweiss', extra=None, face='deadpan',
           wear='jumper', forelock=True, level=0, i=0):
    """A whole member, Clean unless level says, with the slot markers."""
    sk = dict(fur=fur, horn=horn, beard=beard, eyec=eyec, chew=chew, i=i)
    far_horn(c, sk, level)
    c.o.append('<!--W-->')
    hut.WEAR[wear](c, c.r)
    c.o.append('<!--S-->')
    neck(c, sk, level)
    c.o.append('<!--N-->')
    hut.NECK[wear](c, c.r)
    c.o.append('<!--C-->')
    if chew:
        import chew as CH
        CH.chew(c, chew, level)
    head(c, sk, level, face)
    return c


# the five members, as build_layers.py drew them
SKINS = [
    dict(fur='#a67c52', horn='#a58b62', chew='edelweiss'),
    dict(fur='#e7e0d2', horn='#b9ad8a', chew='straw', beard='#b9ae99'),
    dict(fur='#6f6a6c', horn='#a58b62', chew='edelweiss'),
    dict(fur='#c59a6b', horn='#8c7a5a', chew=None),
    dict(fur='#8a5440', horn='#a58b62', chew='straw'),
]

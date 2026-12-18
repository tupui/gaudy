"""What the ibex holds in its mouth: a slot of its own, drawn UNDER the head
(hut_rig.head), so the head's muzzle and lips cover the stem's inner end and
it reads as gripped between the lips at hut_rig.MOUTH.

The artist's file. Draws in hut_rig's 1000 frame, with ink.py's brush:
silhouettes 11-13, details 5-9, flat shades lit from the upper left.

Every stem is one `_held` tube: it lies along the lips' line inside the
mouth and leaves it at the lips' front corner pinched hard by the bite,
just outside the muzzle's ink, then swells and springs out to what it
carries. Nothing of a chew crosses the muzzle, so the head's ink always
closes over the bite.

Levels: 0-1 clean; 2 a drop of acid hanging off the head; 3 a splash on a
petal's edge and its drop; 4 Molten: burnt, each chew charred toward its own
colour, wilted, the ember in its cracks and at its tips. Nothing smokes: a
burnt bowl or a lit tip in a mouth would read as a pipe or a cigarette.
"""
import math
import random

import numpy as np

import hut_rig as R  # first: it puts tools/ on the path
import pen
from ink import INK, curve, d, ell, lighten, shape, stroke

# the lips' corner, where every stem leaves the mouth
LX, LY = R.MOUTH[0] - 2, R.MOUTH[1] + 1
# inside the mouth, along the lips' line
GRIP = [(330, 709), (280, 707), (LX + 22, LY)]

# Molten: char, the ember in its cracks and the hot core
SOOT = '#1c120e'
CHAR = '#2a1d18'
CHAR_LO = '#140c09'
EMBER = '#ff7a22'
CORE = '#ffc23a'


def burnt(col, f=.62):
    """A colour charred: its own hue, kept, under soot."""
    return pen.blend(col, SOOT, f)


def at(cx, cy, rot=0.0, s=1.0):
    """A local frame: (x, y) about the origin, turned by rot degrees, to the page."""
    a = math.radians(rot)
    ca, sa = math.cos(a), math.sin(a)

    def f(x, y, *k):
        return (cx + s * (x * ca - y * sa), cy + s * (x * sa + y * ca)) + tuple(k)
    return f


def _outline(c, poly, w):
    """ink.shape's line round a polygon already dense."""
    c.o.append(f'<path d="{d(poly)}" fill="none" stroke="{INK}" stroke-width="{w * .82:.1f}" stroke-linejoin="round"/>')
    stroke(c, poly, w, closed=True, raw=True)


def _held(c, out, w, col, lo, hi=None, tip_w=None, ink_w=9, molten=False):
    """The stem: from inside the mouth, out between the lips, along `out`
    (points, or (x, y, 1) for a kink). w is its width once out, tip_w at its
    far end. Returns its centre line, widths, normals, tangents and the
    index where it leaves the lips."""
    tip_w = tip_w if tip_w is not None else w * .7
    C = curve(GRIP + [(LX, LY)] + list(out))
    n = len(C)
    seg = np.r_[0, np.cumsum(np.hypot(*np.diff(C, axis=0).T))]
    i0 = int(np.argmax(C[:, 0] < LX))
    s = seg - seg[i0]
    L = seg[-1] - seg[i0]
    # pinched by the bite where it clears the muzzle's ink, then swollen
    W = np.interp(s, [-200, -10, 7, 24, 44, L], [w * .8, w * .8, w * .6, w * 1.12, w, tip_w])
    T = np.gradient(C, axis=0)
    T /= np.maximum(1e-6, np.hypot(T[:, 0], T[:, 1]))[:, None]
    N = np.c_[-T[:, 1], T[:, 0]]
    A, B = C + N * (W / 2)[:, None], C - N * (W / 2)[:, None]
    poly = np.vstack([A, B[::-1]])
    c.o.append(f'<path d="{d(poly)}" fill="{col}"/>')
    # the shade on the side away from the upper-left light
    sd = 1 if np.mean(N[i0:] @ np.array([.55, .83])) > 0 else -1
    k = slice(max(0, i0 - 30), n)
    S = np.vstack([C[k] + N[k] * (sd * W[k] * .12)[:, None], (C[k] + N[k] * (sd * W[k] * .6)[:, None])[::-1]])
    c.o.append(f'<path d="{d(S)}" fill="{lo}"/>')
    if hi:
        k = slice(i0 + 14, i0 + int((n - i0) * .75))
        H = C[k] - N[k] * (sd * W[k] * .2)[:, None]
        if len(H) > 6:
            stroke(c, [tuple(p) for p in H[::3]], max(5, w * .18), col=hi, taper=(1, 1))
    # the bite: the stem creased where the lips close on it
    j = int(np.argmin(np.abs(s - 6)))
    q = N[j] * W[j] * .34
    stroke(c, [tuple(C[j] + q), tuple(C[j] - T[j] * 3), tuple(C[j] - q)], 6, taper=(1, 1), col=lighten(lo, -.4))
    _outline(c, poly, ink_w)
    if molten:
        r = random.Random(int(L))
        for t in (.3, .55, .8):
            j = i0 + int((n - i0) * t)
            if j < n - 3:
                p, tt = C[j], T[j]
                q = [tuple(p - tt * 8 + N[j] * W[j] * .18), tuple(p + N[j] * W[j] * r.uniform(-.08, .08)), tuple(p + tt * 9 - N[j] * W[j] * .14)]
                stroke(c, q, 6, col=EMBER)
    return C, W, N, T, i0


def _leaf(c, base, ang, length, wd, col, lo, ink_w=9, bend=0.0, rib=True):
    """A leaf from base, along ang degrees, its tip curling by bend."""
    f = at(base[0], base[1], ang)
    P = [f(0, 0, 1), f(length * .3, -wd * .5 + bend * .2), f(length * .7, -wd * .4 + bend * .6),
         f(length, bend, 1), f(length * .7, wd * .4 + bend * .6), f(length * .3, wd * .5 + bend * .2)]
    sh = [f(length * .05, 0), f(length * .5, bend * .4), f(length * .95, bend), f(length * .7, wd * .4 + bend * .6), f(length * .3, wd * .5 + bend * .2)]
    shape(c, P, col, [(sh, lo)], ink_w)
    if rib:
        stroke(c, [f(length * .1, 0), f(length * .5, bend * .35), f(length * .78, bend * .8)], 5, col=lighten(lo, -.3))


def _acid(c, level, hang, edge, seed):
    """Lime acid on the chew, the chew still itself: at Dripping a drop
    hanging off its lowest point, at Soaked a splash on a petal's edge too."""
    if level == 2:
        pen.drop(c, hang[0], hang[1] + 16, 8)
    elif level == 3:
        # a stain soaked into the head, and its drop
        x, y = edge
        pen.acid_fill(c, pen.ell_d(x, y, 15, 9, -20), w=pen.FLOOR, rim=4)
        pen.spec(c, x - 4, y - 3, 5, 3.5)
        pen.drop(c, hang[0], hang[1] + 20, 10)


def _embers(c, pts):
    """Live coals in a burnt head."""
    for x, y, q in pts:
        c.o.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{q * 1.7:.0f}" fill="{EMBER}" opacity=".35"/>'
                   f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{q:.0f}" fill="{CORE}"/>')


def _petal(c, g, q, wd, fill, lo, tip=None, w=11, notch=False, droop=0.0):
    """A petal along +x of frame g, length q, half-width wd, its lower half in
    shade, its tip in `tip`. notch gives it arnica's teeth; droop bends it."""
    dr = droop
    if notch:
        P = [g(8, -wd * .35), g(q * .45, -wd + dr * .2), g(q * .86, -wd * .9 + dr * .7), g(q, -wd * .55 + dr, 1), g(q * .9, -wd * .15 + dr, 1),
             g(q * 1.02, wd * .1 + dr, 1), g(q * .9, wd * .4 + dr, 1), g(q * .97, wd * .75 + dr, 1), g(q * .8, wd * .95 + dr * .7), g(q * .45, wd + dr * .2), g(8, wd * .35)]
    else:
        P = [g(8, -wd * .4), g(q * .4, -wd + dr * .2), g(q * .78, -wd * .55 + dr * .7), g(q, dr, 1), g(q * .78, wd * .55 + dr * .7), g(q * .4, wd + dr * .2), g(8, wd * .4)]
    sh = [g(6, wd * .05), g(q * .5, wd * .15 + dr * .3), g(q * .95, dr + wd * .1), g(q * .78, wd * .55 + dr * .7), g(q * .4, wd + dr * .2), g(6, wd * .4)]
    shades = [(sh, lo)]
    if tip:
        shades.append(([g(q * .76, -wd * 1.5 + dr), g(q * 1.2, dr), g(q * .76, wd * 1.5 + dr)], tip))
    shape(c, P, fill, shades, w)
    return P


# ---------------------------------------------------------------- the chews

def _star(c, x, y, sc, m, seed):
    """An edelweiss bloom: a sharp, unequal star of felted bracts round a
    clutch of florets; burnt, ash with its points lit."""
    fill, felt, base, tip = ('#f8f6ee', '#d6dac8', '#bcc4a3', None) if not m else ('#a39d94', '#77706a', '#4a423d', EMBER)
    r = random.Random(seed)
    bracts = []
    for k in range(10):
        a = k * 36 + 6 + r.uniform(-8, 8)
        q = (92 if k % 2 == 0 else 62) * r.uniform(.88, 1.08) * sc
        bracts.append((a, q, (12 if k % 2 == 0 else 10) * max(sc, .85)))
    if m:
        bracts = [(a, q * .84, wd) for a, q, wd in bracts]
    for a, q, wd in sorted(bracts, key=lambda z: -z[1]):
        g = at(x, y, a)
        _petal(c, g, q, wd, fill, felt, tip, 10 if sc > .8 else 9, droop=(6 if m else 0))
        c.o.append(f'<path d="{d(curve([g(9, -wd * .35), g(q * .3, -wd * .6), g(q * .36, 0), g(q * .3, wd * .6), g(9, wd * .35)], True))}" fill="{base}" opacity=".75"/>')
        if not m and sc > .8:
            stroke(c, [g(q * .38, -wd * .3), g(q * .66, -wd * .22)], 5, col='#ffffff')
    cols = ('#f1d443', '#c9a51e') if not m else (CHAR, CHAR_LO)
    for dx, dy, q in ((-12, 9, 11), (12, 10, 11), (2, -12, 11), (-14, -8, 9), (16, -6, 9), (0, 3, 12)):
        px, py, q = x + dx * sc, y + dy * sc, max(7, q * sc)
        shape(c, ell(px, py, q, q), cols[0], [(ell(px + q * .35, py + q * .4, q * .75, q * .6), cols[1])], 6)
        if not m and sc > .8:
            c.o.append(f'<circle cx="{px - q * .3:.0f}" cy="{py - q * .3:.0f}" r="3.5" fill="#fff6c4"/>')
    if m:
        _embers(c, [(x - 12 * sc, y + 9 * sc, 5 * sc), (x + 2 * sc, y - 12 * sc, 4), (x + 12 * sc, y + 10 * sc, 4)])


def edelweiss(c, level):
    """The rare one: two blooms on one stem, the sharp felted star of the
    Last Hut and a smaller one off a side stalk; two grey woolly leaves at
    the lips. Burnt, they are ash, their points still lit."""
    m = level >= 4
    stem, stem_lo, stem_hi = ('#aab38f', '#818b69', '#d2d7bd') if not m else (burnt('#aab38f'), CHAR_LO, None)
    # the side stalk and its smaller bloom, behind
    side = [(140, 690), (104, 690), (70, 694), (44, 700)]
    stroke(c, side, 17, taper=(0, 0))
    stroke(c, side, 8, taper=(0, 0), col=stem)
    _star(c, 40, 702, .6, m, 5)
    out = [(190, 708), (156, 700), (126, 680), (106, 652), (94, 622)]
    _held(c, out, 22, stem, stem_lo, stem_hi, 16, molten=m)
    lf, lf_lo = ('#c3c8ab', '#959d7b') if not m else (burnt('#c3c8ab', .5), CHAR)
    _leaf(c, (194, 709), 162 if not m else 140, 74, 20, lf, lf_lo, bend=12 if not m else 26)
    _leaf(c, (160, 700), 214, 62, 18, lf, lf_lo, bend=-10)
    x, y = 88, 598
    _star(c, x, y, 1, m, 7)
    _acid(c, level, (x + 10, y + 74), (x - 30, y - 26), 11)


def straw(c, level):
    """A golden stalk, jointed, its far end split and frayed by the chewing.
    Burnt, it is snapped and hangs, the ember in its splits, its end dead."""
    m = level >= 4
    col, lo, hi = ('#ecc659', '#bf912d', '#fbeaa8') if not m else (burnt('#ecc659', .7), CHAR_LO, None)
    out = ([(186, 709), (140, 702), (94, 686), (52, 664), (20, 642)] if not m else
           [(186, 709), (146, 704), (110, 694, 1), (84, 716), (60, 748)])
    C, W, N, T, i0 = _held(c, out, 26, col, lo, hi, 20, molten=m)
    n = len(C)
    for t in (.42, .8):
        j = i0 + int((n - i0) * t)
        p, q = C[j], N[j] * W[j] * .56
        stroke(c, [tuple(p + q), tuple(p - T[j] * 2), tuple(p - q)], 7, taper=(0, 0))
    if m:
        # the break, glowing in its split
        j = int(np.argmin(np.hypot(*(C - (110, 694)).T)))
        stroke(c, [tuple(C[j] + N[j] * 9 - T[j] * 6), tuple(C[j] + T[j] * 2), tuple(C[j] - N[j] * 6 + T[j] * 8)], 7, col=EMBER)
    p, t, nn = C[-1], T[-1], N[-1]
    for sp, ln in ((-1, 30), (.1, 40), (1, 28)) if not m else ((-1, 18), (1, 16)):
        a = p - t * 6 + nn * sp * 5
        b = p + t * ln * .5 + nn * sp * 9
        e = p + t * ln + nn * sp * 18
        stroke(c, [tuple(a), tuple(b), tuple(e)], 13, taper=(0, 1), col=INK)
        stroke(c, [tuple(a + t * 3), tuple(b), tuple(e - t * 6)], 6, taper=(0, 1), col=col)
    _acid(c, level, (60, 664), (100, 680), 13)


def gentian(c, level):
    """A deep blue trumpet held up and out, its five pointed lobes flared
    round a pale, green-freckled throat. Burnt, it wilts mouth-down."""
    m = level >= 4
    stem, stem_lo, stem_hi = ('#5f8b3a', '#3e6324', '#8bb25c') if not m else (burnt('#5f8b3a'), CHAR_LO, None)
    out = [(190, 708), (160, 700), (138, 682), (126, 660)]
    _held(c, out, 22, stem, stem_lo, stem_hi, 18, molten=m)
    lf, lf_lo = ('#5f8b3a', '#3e6324') if not m else (burnt('#5f8b3a'), CHAR_LO)
    _leaf(c, (190, 709), 172 if not m else 150, 64, 26, lf, lf_lo, bend=12 if not m else 24)
    _leaf(c, (150, 694), 222, 50, 22, lf, lf_lo, bend=-6)
    rot = -112 if not m else 116       # up and out; burnt, it hangs
    f = at(126, 664, rot)
    blue, blue_lo, blue_hi = ('#2c50d6', '#1a2f8c', '#7593f6') if not m else (burnt('#2c50d6', .55), burnt('#1a2f8c', .6), burnt('#7593f6', .55))
    cal = [f(-4, -13), f(30, -20, 1), f(22, -8), f(34, 0, 1), f(22, 8), f(30, 20, 1), f(-4, 13)]
    shape(c, cal, lf, [([f(0, 2), f(30, 3), f(30, 20), f(-4, 13)], lf_lo)], 10)
    sq = .86 if m else 1             # wilted, a little shrunk
    tube = [f(18, -16), f(56, -21 * sq), f(92 * sq, -32 * sq), f(112 * sq, -44 * sq), f(116 * sq, 44 * sq), f(92 * sq, 32 * sq), f(56, 21 * sq), f(18, 16)]

    def cracks():
        if m:
            for u, v in ((50, -6), (78, 10)):
                stroke(c, [f(u, v - 10), f(u + 8, v), f(u + 2, v + 12)], 6, col=EMBER)
    shape(c, tube, blue, [([f(14, 3), f(56, 6), f(96, 10), f(116, 44), f(92, 32), f(56, 21), f(18, 16)], blue_lo)], 12, extra=cracks)
    if not m:
        stroke(c, [f(30, -9), f(62, -13), f(94, -22)], 8, col=blue_hi)
    mx, my = f(114 * sq, 0)
    g = at(mx, my, rot)
    rx, ry = 24 * sq, 50 * sq
    star = []
    for k in range(5):
        a = math.radians(k * 72 - 90)
        b = math.radians(k * 72 - 54)
        star.append(g(math.cos(a) * rx * 1.75, math.sin(a) * ry * 1.42, 1))
        star.append(g(math.cos(b) * rx * .95, math.sin(b) * ry * .95))
    inner = [g(math.cos(t) * rx * .98, math.sin(t) * ry * .98) for t in np.linspace(0, 2 * math.pi, 14, endpoint=False)]
    shades = [(inner, blue_lo), ([g(-rx * 3, ry * .2), g(rx * 3, ry * .2), g(rx * 3, ry * 3), g(-rx * 3, ry * 3)], blue_hi)]
    if m:
        # the lobes' points lit
        for k in range(5):
            a = math.radians(k * 72 - 90)
            tx, ty = math.cos(a) * rx * 1.75, math.sin(a) * ry * 1.42
            shades.append(([g(tx * .72 - ty * .12, ty * .72 + tx * .12), g(tx * 1.2, ty * 1.2), g(tx * .72 + ty * .12, ty * .72 - tx * .12)], EMBER))
    shape(c, star, blue, shades, 12)
    if not m:
        th = [g(math.cos(t) * rx * .6, math.sin(t) * ry * .6) for t in np.linspace(0, 2 * math.pi, 12, endpoint=False)]
        shape(c, th, '#d7e7bf', [([g(-rx, ry * .1), g(rx, ry * .1), g(rx, ry), g(-rx, ry)], '#a7c784')], 7)
        for dx, dy in ((-6, -14), (5, -4), (-3, 10), (8, 14), (-9, 2)):
            px, py = g(dx, dy)
            c.o.append(f'<circle cx="{px:.0f}" cy="{py:.0f}" r="4.5" fill="#2f5c22"/>')
        _acid(c, level, f(40, 22), f(70, -6), 17)


def arnica(c, level):
    """A shaggy orange-yellow sun: ragged, notched rays, a few hanging, round
    a deep orange disc; a pair of broad leaves on the stem. Burnt, its rays
    curl and hang, the ember at their teeth, the disc a coal."""
    m = level >= 4
    stem, stem_lo, stem_hi = ('#6f9440', '#4b6c27', '#98ba67') if not m else (burnt('#6f9440'), CHAR_LO, None)
    out = [(190, 708), (154, 698), (124, 676), (104, 646), (94, 614)]
    C, W, N, T, i0 = _held(c, out, 20, stem, stem_lo, stem_hi, 15, molten=m)
    j = i0 + int((len(C) - i0) * .45)
    p = C[j]
    lf, lf_lo = ('#749a42', '#4e7029') if not m else (burnt('#749a42'), CHAR_LO)
    _leaf(c, (p[0] + 4, p[1] + 4), 200 if not m else 150, 58, 28, lf, lf_lo, bend=8 if not m else 20)
    _leaf(c, (p[0] + 6, p[1] - 2), 120, 50, 24, lighten(lf, .08), lf_lo, bend=-8)
    x, y = 90, 594
    fill, lo, tip = ('#f7b51c', '#d9861a', None) if not m else (burnt('#f7b51c', .55), burnt('#d9861a', .7), EMBER)
    r = random.Random(23)
    rays = []
    for k in range(11):
        a = k * 360 / 11 + r.uniform(-9, 9)
        q = r.uniform(60, 76)
        droop = r.uniform(-8, 8) + (10 if 20 < a % 360 < 160 else 0)
        rays.append((a, q, droop))
    if m:
        rays = [(a, q * .72, dr + 14) for a, q, dr in rays]
    for a, q, dr in rays:
        g = at(x, y, a)
        _petal(c, g, q, 13, fill, lo, tip, 11, notch=True, droop=dr)
        if not m:
            stroke(c, [g(q * .3, dr * .1), g(q * .72, dr * .5)], 5, col='#c97a12')
    dc, dlo = ('#e8781a', '#b5520f') if not m else (CHAR, CHAR_LO)
    shape(c, ell(x, y, 25, 24), dc, [(ell(x + 9, y + 10, 22, 18), dlo)], 11)
    if not m:
        for k in range(9):
            a = k * 2.4
            rr = 6 + (k % 3) * 5
            c.o.append(f'<circle cx="{x + math.cos(a) * rr:.0f}" cy="{y + math.sin(a) * rr:.0f}" r="3.5" fill="#8f3d0c"/>')
        c.o.append(f'<circle cx="{x - 9:.0f}" cy="{y - 9:.0f}" r="5" fill="#ffc46a"/>')
    else:
        _embers(c, [(x - 6, y - 4, 6), (x + 8, y + 6, 4), (x - 4, y + 12, 3.5)])
    _acid(c, level, (x + 12, y + 70), (x - 40, y - 16), 19)


def alpenrose(c, level):
    """The alpine rose: a woody twig, a dome of small crimson-pink funnels,
    a rosette of dark leathery leaves, rust beneath. Burnt, the blooms are
    clinkers, each with a coal at its heart."""
    m = level >= 4
    wood, wood_lo, wood_hi = ('#8a5a38', '#5f3b22', '#b28059') if not m else (burnt('#8a5a38'), CHAR_LO, None)
    out = [(190, 708), (156, 698), (128, 676), (110, 648)]
    _held(c, out, 20, wood, wood_lo, wood_hi, 16, molten=m)
    x, y = 98, 606
    lv, lv_lo, rust, rust_lo = ('#3f6a35', '#284a22', '#a5592b', '#7a3c1a')
    if m:
        lv, lv_lo, rust, rust_lo = burnt(lv), CHAR_LO, burnt(rust, .55), CHAR_LO
    for a, ln, b in ((150, 78, 10), (196, 72, -12), (238, 60, 8), (108, 66, -8), (62, 54, 10)):
        if m:
            b += 14
        _leaf(c, (x + 6, y + 18), a, ln, 26, rust if a == 238 else lv, rust_lo if a == 238 else lv_lo, bend=b)
    pink, pink_lo, pink_hi = ('#e0396f', '#a81d4d', '#ff86ab') if not m else (burnt('#e0396f', .55), burnt('#a81d4d', .65), None)
    r = random.Random(31)
    spots = [(-34, -26), (0, -42), (34, -28), (-46, 6), (-14, -8), (22, -2), (50, 8), (-24, 24), (14, 26)]
    for i, (dx, dy) in enumerate(spots):
        px, py = x + dx, y + dy - 10
        rot = math.degrees(math.atan2(dy - 20, dx)) + r.uniform(-10, 10)
        g = at(px, py, rot)
        P = []
        for k in range(5):
            a = math.radians(k * 72 + 18)
            b = math.radians(k * 72 + 54)
            P.append(g(math.cos(a) * 22, math.sin(a) * 22, 1))
            P.append(g(math.cos(b) * 14, math.sin(b) * 14))
        shape(c, P, pink, [([g(-30, 4), g(30, 4), g(30, 30), g(-30, 30)], pink_lo)], 9)
        if not m:
            c.o.append(f'<circle cx="{px:.0f}" cy="{py:.0f}" r="5.5" fill="{pink_lo}"/><circle cx="{px - 8:.0f}" cy="{py - 8:.0f}" r="3.5" fill="{pink_hi}"/>')
        elif i % 2 == 0:
            _embers(c, [(px, py, 5)])
    _acid(c, level, (x - 26, y + 20), (x + 24, y - 40), 29)


def pasqueflower(c, level):
    """A violet cup on a silky stem, open like a tulip, its gold boss
    showing between the front tepals, silver hairs on its back. Burnt, it
    wilts head-down, the ember at its points."""
    m = level >= 4
    stem, stem_lo, stem_hi = ('#8f9a6c', '#66714a', '#c4cba6') if not m else (burnt('#8f9a6c'), CHAR_LO, None)
    out = [(190, 708), (156, 696), (130, 670), (116, 638)]
    C, W, N, T, i0 = _held(c, out, 20, stem, stem_lo, stem_hi, 16, molten=m)
    # two silky leaflets at the stem's top
    p = C[-8]
    lf, lf_lo = ('#8fa462', '#61763c') if not m else (burnt('#8fa462'), CHAR_LO)
    _leaf(c, (p[0] + 2, p[1] + 4), 150, 44, 16, lf, lf_lo, bend=8, rib=False)
    _leaf(c, (p[0] + 4, p[1]), 30, 40, 14, lf, lf_lo, bend=-8, rib=False)
    rot = -118 if not m else 126
    f = at(114, 632, rot, 1.2)
    vio, vio_lo, vio_in = ('#7d4cc9', '#4f2a8e', '#c2a6f2') if not m else (burnt('#7d4cc9', .55), burnt('#4f2a8e', .6), burnt('#c2a6f2', .6))
    tip = EMBER if m else None
    s = .84 if m else 1
    # the back tepals: their inner faces, pale
    for v in (-34, 0, 34):
        P = [f(10, v * .2), f(50 * s, v * .9 - 16), f(96 * s, v * 1.05, 1), f(50 * s, v * .9 + 16)]
        shades = [([f(40, v), f(100, v), f(100, v + 30), f(40, v + 30)], vio_lo if m else '#a184db')]
        if tip:
            shades.append(([f(80 * s, v - 14), f(104 * s, v), f(80 * s, v + 14)], tip))
        shape(c, P, vio_in, shades, 10)
    # the gold boss
    gx, gy = f(78 * s, 0)
    gold, gold_lo = ('#f6c51c', '#c48d0e') if not m else (CHAR, CHAR_LO)
    shape(c, ell(gx, gy, 29 * s, 24 * s, rot), gold, [(ell(gx + 8, gy + 8, 20, 16), gold_lo)], 9)
    if not m:
        for u, v in ((96, -10), (100, 4), (92, 14), (88, -2)):
            px, py = f(u, v)
            c.o.append(f'<circle cx="{px:.0f}" cy="{py:.0f}" r="5" fill="#fff0a0"/>')
    else:
        _embers(c, [(gx, gy, 5)])
    # the two front tepals, a V between them
    for side in (-1, 1):
        P = [f(-2, side * 4), f(30, side * 30), f(70 * s, side * 42), f(96 * s, side * 32, 1), f(68 * s, side * 22), f(30, side * 8)]
        shades = [([f(0, side * 6), f(60, side * 30), f(98, side * 22), f(98, side * 60), f(0, side * 60)], vio_lo)] if side > 0 else []
        if tip:
            shades.append(([f(80 * s, side * 34), f(104 * s, side * 22), f(80 * s, side * 6)], tip))
        shape(c, P, vio if side < 0 else lighten(vio, -.08), shades, 12)
        if not m:
            for u, v in ((22, 18), (46, 30), (68, 34)):
                a, b = f(u, side * v), f(u + 5, side * (v + 10))
                stroke(c, [a, b], 5, col='#e6dafb')
    if not m:
        stroke(c, [f(14, -8), f(40, -22), f(66, -30)], 7, col='#a982ec')
        _acid(c, level, f(-6, 30), f(40, -20), 37)


def pine(c, level):
    """A sprig of stone pine: a woody twig, tufts of long needles, a cone.
    Burnt, the needles are black wire, a few still lit, the cone a coal."""
    m = level >= 4
    wood, wood_lo, wood_hi = ('#8b6040', '#5e3e26', '#b48861') if not m else (burnt('#8b6040'), CHAR_LO, None)
    out = [(190, 708), (150, 700), (110, 680), (72, 650), (40, 618)]
    C, W, N, T, i0 = _held(c, out, 20, wood, wood_lo, wood_hi, 13, molten=m)
    n = len(C)
    needle, needle_lo = ('#3f7a3c', '#295a2a') if not m else (burnt('#3f7a3c', .7), CHAR)
    r = random.Random(41)

    def tuft(j, spread, ln, k=9):
        p = C[j]
        base = math.degrees(math.atan2(T[j][1], T[j][0]))
        for i in range(k):
            a = math.radians(base + spread * (i / (k - 1) - .5) * 2 + r.uniform(-5, 5) + (12 if m else 0))
            l = ln * r.uniform(.8, 1.05) * (.8 if m else 1)
            e = (p[0] + math.cos(a) * l, p[1] + math.sin(a) * l)
            mid = (p[0] + math.cos(a) * l * .5 - math.sin(a) * 4, p[1] + math.sin(a) * l * .5 + math.cos(a) * 4)
            stroke(c, [tuple(p), mid, e], 12, taper=(0, 1), col=INK)
            stroke(c, [tuple(p), mid, e], 5.5, taper=(0, 1), col=needle if i % 2 else needle_lo)
            if m and i % 3 == 1:
                stroke(c, [mid, e], 5, taper=(0, 1), col=EMBER)
    j = i0 + int((n - i0) * .55)
    p = C[j]
    g = at(p[0] - 4, p[1] + 34, 100)
    cone, cone_lo = ('#8a5a33', '#5c3a1f') if not m else (burnt('#8a5a33'), CHAR_LO)
    P = [g(-30, 0), g(-16, -24), g(14, -26), g(36, -12), g(42, 0, 1), g(36, 12), g(14, 26), g(-16, 24)]

    def scales():
        for u in (-14, 4, 22):
            for v in (-14, 0, 14):
                q = [g(u - 8, v - 8), g(u + 4, v), g(u - 8, v + 8)]
                stroke(c, q, 5 if not m else 6, col=cone_lo if not m else EMBER, taper=(0, 0))
    shape(c, P, cone, [([g(-30, 6), g(42, 4), g(36, 12), g(14, 26), g(-16, 24)], cone_lo)], 11, extra=scales)
    tuft(i0 + int((n - i0) * .35), 50, 56, 7)
    tuft(i0 + int((n - i0) * .7), 58, 66)
    tuft(n - 2, 70, 72, 11)
    q = C[n - 2]
    _acid(c, level, g(44, 0), (q[0] + 14, q[1] + 6), 43)


def barley(c, level):
    """An ear of mountain barley nodding off a long stalk: plump spikelets in
    a chevron, long awns swept back. Burnt, the ear hangs, its awns gone to
    stubs, the ember between its grains."""
    m = level >= 4
    stem, stem_lo, stem_hi = ('#c9b45a', '#97822e', '#ecdc96') if not m else (burnt('#c9b45a', .66), CHAR_LO, None)
    out = ([(190, 709), (150, 702), (114, 686), (88, 660), (74, 628), (72, 600)] if not m else
           [(190, 709), (150, 702), (118, 690), (94, 680)])
    C, W, N, T, i0 = _held(c, out, 18, stem, stem_lo, stem_hi, 13, molten=m)
    n = len(C)
    j = i0 + int((n - i0) * .3)
    p = C[j]
    lf, lf_lo = ('#a8a64e', '#7a7a2c') if not m else (burnt('#a8a64e'), CHAR_LO)
    _leaf(c, (p[0], p[1] + 2), 205 if not m else 160, 104, 16, lf, lf_lo, bend=30, rib=False)
    # the ear carries the stalk on, bending over: nodding left, or hanging
    p, t = C[-1], T[-1]
    a0 = math.degrees(math.atan2(t[1], t[0]))
    a1 = a0 - 60 if not m else a0 - 95
    grain, grain_lo, grain_hi = ('#e8c45e', '#b8902e', '#fae7a6') if not m else (burnt('#e8c45e', .6), CHAR_LO, None)
    awn = '#d9b85a' if not m else burnt('#d9b85a', .6)
    k = 7
    spik = []
    for i in range(k):
        u = i / (k - 1)
        a = math.radians(a0 + (a1 - a0) * u)
        p = p + np.array([math.cos(a), math.sin(a)]) * (18 if i else 4)
        spik.append((p.copy(), math.degrees(a), 1 - u * .35))
    # the awns first, behind the grains
    for pp, a, sc in spik:
        for side in (-1, 1):
            g = at(pp[0], pp[1], a + side * 32)
            ln = (78 if not m else 16) * sc
            e1, e2 = g(18 * sc, 0), g(18 * sc + ln, side * -10)
            stroke(c, [e1, g(18 * sc + ln * .5, side * -3), e2], 11, taper=(0, 1), col=INK)
            stroke(c, [e1, g(18 * sc + ln * .5, side * -3), e2], 5, taper=(0, 1), col=awn)
    # the grains, base to tip, each over the last
    for i, (pp, a, sc) in enumerate(spik):
        for side in (-1, 1):
            g = at(pp[0], pp[1], a + side * 32)
            P = [g(0, 0, 1), g(8 * sc, -9 * sc), g(18 * sc, -8 * sc), g(26 * sc, 0, 1), g(18 * sc, 8 * sc), g(8 * sc, 9 * sc)]
            sh = [g(2, 1), g(26 * sc, 1), g(18 * sc, 8 * sc), g(8 * sc, 9 * sc)]
            shape(c, P, grain, [(sh, grain_lo)], 8)
        if m and i % 2 == 1:
            _embers(c, [(pp[0], pp[1], 4.5)])
    pp = spik[-1][0]
    g = at(pp[0], pp[1], spik[-1][1])
    shape(c, [g(0, -7), g(20, -6), g(30, 0, 1), g(20, 6), g(0, 7)], grain, [([g(0, 1), g(30, 0), g(20, 6), g(0, 7)], grain_lo)], 8)
    if not m:
        q = spik[2][0]
        _acid(c, level, (q[0] - 6, q[1] + 22), spik[4][0], 47)


CHEWS = dict(edelweiss=edelweiss, gentian=gentian, alpenrose=alpenrose, arnica=arnica, pasqueflower=pasqueflower,
             pine=pine, barley=barley, straw=straw)

# how often each turns up among the ibexes that chew something, out of 100
WEIGHTS = dict(edelweiss=3, gentian=11, alpenrose=11, arnica=13, pasqueflower=9, pine=15, barley=17, straw=21)


def chew(c, name, level=0):
    CHEWS[name](c, level)

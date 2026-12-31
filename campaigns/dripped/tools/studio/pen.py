"""The studio's pen: curves, ink lines and Gaudy's acid, as SVG.

Every layer is drawn on a 1000-unit frame and rendered at its final size, so
nothing is resampled. The rules that keep layers crisp and seamless:

- One silhouette weight (OUT) and one inner-line weight (LINE) for every slot,
  and no mark thinner than FLOOR: at 120 px one pixel is about 8 units.
- Light comes from the upper left on everything.
- Where an upper layer meets a lower one, the upper one carries the ink, so
  the seam is always under a line and never shows the background.
"""
import math

import numpy as np

INK = '#16110e'
OUT = 15      # silhouettes
LINE = 10     # inner lines
FLOOR = 8     # nothing thinner
GOO_W = 11    # the acid's outline

ACID = '#b6f01c'
ACID_LO = '#73b012'
ACID_DEEP = '#4d7d0b'
ACID_HI = '#f2ffc4'
GLOW = '#e9ff8a'


def blend(a, b, f):
    va = [int(a[i:i + 2], 16) for i in (1, 3, 5)]
    vb = [int(b[i:i + 2], 16) for i in (1, 3, 5)]
    return '#%02x%02x%02x' % tuple(round(x + (y - x) * f) for x, y in zip(va, vb))


# ---------- curves

def _bez(pts, closed):
    """Cubic segments through the points: (x, y) smooth, (x, y, 1) a corner."""
    P = [np.array(p[:2], float) for p in pts]
    corner = [len(p) > 2 and p[2] for p in pts]
    n = len(P)
    segs = []
    last = n if closed else n - 1
    for i in range(last):
        a, b = P[i], P[(i + 1) % n]
        pa = P[(i - 1) % n] if (closed or i > 0) else a
        pb = P[(i + 2) % n] if (closed or i + 2 < n) else b
        ta = (b - pa) / 6 if not corner[i] else np.zeros(2)
        tb = (pb - a) / 6 if not corner[(i + 1) % n] else np.zeros(2)
        segs.append((a, a + ta, b - tb, b))
    return segs


def path(pts, closed=True):
    segs = _bez(pts, closed)
    s = 'M%.1f %.1f' % tuple(segs[0][0])
    for _, c1, c2, b in segs:
        s += 'C%.1f %.1f %.1f %.1f %.1f %.1f' % (*c1, *c2, *b)
    return s + ('Z' if closed else '')


def sample(pts, closed=False, step=3.0):
    """The curve through the points as a dense polyline."""
    out = []
    for a, c1, c2, b in _bez(pts, closed):
        L = np.linalg.norm(c1 - a) + np.linalg.norm(c2 - c1) + np.linalg.norm(b - c2)
        k = max(2, int(L / step))
        t = np.linspace(0, 1, k, endpoint=False)[:, None]
        out.append((1 - t) ** 3 * a + 3 * (1 - t) ** 2 * t * c1 + 3 * (1 - t) * t ** 2 * c2 + t ** 3 * b)
    out.append(np.array([_bez(pts, closed)[-1][3]]))
    return np.vstack(out)


def poly(L, closed=True):
    return 'M' + 'L'.join('%.1f %.1f' % (x, y) for x, y in L) + ('Z' if closed else '')


def ell(x, y, rx, ry, rot=0, n=12):
    a = math.radians(rot)
    return [(x + rx * math.cos(t) * math.cos(a) - ry * math.sin(t) * math.sin(a),
             y + rx * math.cos(t) * math.sin(a) + ry * math.sin(t) * math.cos(a))
            for t in np.linspace(0, 2 * math.pi, n, endpoint=False)]


def ell_d(x, y, rx, ry, rot=0):
    return (f'M{x - rx:.1f} {y:.1f}a{rx:.1f} {ry:.1f} 0 1 0 {2 * rx:.1f} 0a{rx:.1f} {ry:.1f} 0 1 0 {-2 * rx:.1f} 0Z'
            if not rot else path(ell(x, y, rx, ry, rot, 16)))


# ---------- marks


def fill(doc, d, col, extra=''):
    doc.add(f'<path d="{d}" fill="{col}"{extra}/>')


def ink(doc, d, w=OUT, col=INK):
    doc.add(f'<path d="{d}" fill="none" stroke="{col}" stroke-width="{max(w, FLOOR):.1f}" '
            'stroke-linejoin="round" stroke-linecap="round"/>')


def stroke(doc, pts, w=LINE, col=INK, taper=(1, 1), closed=False):
    """A brush line: full width in the middle, tapering at the ends."""
    L = sample(pts, closed, 2.5)
    n = len(L)
    if n < 3:
        return
    T = np.gradient(L, axis=0)
    T /= np.maximum(1e-6, np.hypot(T[:, 0], T[:, 1]))[:, None]
    N = np.c_[-T[:, 1], T[:, 0]]
    t = np.linspace(0, 1, n)
    W = np.full(n, max(w, FLOOR) / 2)
    if taper[0]:
        W *= np.minimum(1, .35 + t / .3) if taper[0] == 1 else np.minimum(1, .7 + t / .3)
    if taper[1]:
        W *= np.minimum(1, .35 + (1 - t) / .3) if taper[1] == 1 else np.minimum(1, .7 + (1 - t) / .3)
    W = np.maximum(W, FLOOR / 2 * .8)
    A, B = L + N * W[:, None], L - N * W[:, None]
    # round ends
    def cap(p, r, back):
        return f'A{r:.1f} {r:.1f} 0 0 1 {p[0]:.1f} {p[1]:.1f}'
    s = 'M%.1f %.1fL' % tuple(A[0]) + 'L'.join('%.1f %.1f' % tuple(p) for p in A[1:])
    s += cap(B[-1], W[-1], 0)
    s += 'L' + 'L'.join('%.1f %.1f' % tuple(p) for p in B[::-1][1:])
    s += cap(A[0], W[0], 1) + 'Z'
    doc.add(f'<path d="{s}" fill="{col}"/>')


# ---------- Gaudy's acid
#
# The drip is web/drips.js's: a wide shoulder where the goo leaves its edge, a
# stream that thins as it runs, a drop barely wider than the stream.

def _drip(x, y, foot, stream, length, sway=0.0):
    """One drip from its right foot to its left, as web/drips.js draws it: a
    broad lip where the goo leaves the edge, a stream that pinches as it
    runs, and a drop at its end a little wider than the stream above it."""
    half = foot / 2
    n0 = stream / 2
    n1 = n0 * .72
    r = n1 * 1.45
    sh = min(foot * .85, length * .42)
    end = y + length - r
    ex = x + sway
    join = end - math.sqrt(max(r * r - n1 * n1, 0))
    if join < y + sh + 4:
        sh = max(4, join - y - 4)
    mid = (y + sh + join) / 2
    return (f'C{x + half:.1f} {y + sh * .3:.1f} {x + n0:.1f} {y + sh * .4:.1f} {x + n0:.1f} {y + sh:.1f}'
            f'C{x + n0:.1f} {mid:.1f} {ex + n1:.1f} {mid:.1f} {ex + n1:.1f} {join:.1f}'
            f'A{r:.1f} {r:.1f} 0 1 1 {ex - n1:.1f} {join:.1f}'
            f'C{ex - n1:.1f} {mid:.1f} {x - n0:.1f} {mid:.1f} {x - n0:.1f} {y + sh:.1f}'
            f'C{x - n0:.1f} {y + sh * .4:.1f} {x - half:.1f} {y + sh * .3:.1f} {x - half:.1f} {y:.1f}')


def goo_d(top, bottom, drips):
    """The outline of a pour: along `top` left to right, then back along
    `bottom` right to left, with each drip (x, length, foot, stream) hanging
    from the bottom edge where it crosses x."""
    T = sample(top, False, 3)
    B = sample(bottom, False, 3)
    s = poly(T, False)
    drips = sorted(drips, key=lambda q: -q[0])
    bx = B[:, 0]

    def y_at(x):
        i = int(np.argmin(np.abs(bx - x)))
        return B[i][1]

    s += 'L%.1f %.1f' % tuple(B[-1])
    i = len(B) - 1
    for q in drips:
        x, length, foot, stream = q[:4]
        sway = q[4] if len(q) > 4 else 0
        if length <= 0:
            continue
        half = foot / 2
        while i > 0 and B[i][0] > x + half:
            s += 'L%.1f %.1f' % tuple(B[i])
            i -= 1
        y = y_at(x) - 2
        s += 'L%.1f %.1f' % (x + half, y)
        s += _drip(x, y, foot, stream, length, sway)
        while i > 0 and B[i][0] > x - half:
            i -= 1
    while i >= 0:
        s += 'L%.1f %.1f' % tuple(B[i])
        i -= 1
    return s + 'Z'


def acid_fill(doc, d, col=ACID, lo=ACID_LO, hi=ACID_HI, w=GOO_W, rim=12, on=None):
    """Goo lit like everything else: its lower-right rim in shade, ink outside
    its edge only, and, when `on` (the surface's path) is given, its shadow
    cast down and right on that surface. `d` may be a list of parts, drawn as
    their union: all the ink first, then all the goo over it."""
    ds = d if isinstance(d, list) else [d]
    if on:
        def shadow():
            for p in ds:
                fill(doc, p, '#1a0f08', ' opacity=".28" transform="translate(9 12)"')
        doc.clip(on, shadow)
    for p in ds:
        ink(doc, p, w * 2)
    c = doc.id('c')
    doc.defs.append(f'<clipPath id="{c}">' + ''.join(f'<path d="{p}"/>' for p in ds) + '</clipPath>')
    doc.add(f'<g clip-path="url(#{c})">')
    for p in ds:
        fill(doc, p, lo)
    for p in ds:
        fill(doc, p, col, f' transform="translate({-rim * .7:.1f} {-rim:.1f})"')
    doc.add('</g>')


def spec(doc, x, y, rx, ry, rot=-30):
    """One specular hit."""
    fill(doc, ell_d(x, y, rx, ry, rot), ACID_HI)


def gloss(doc, x, y, length, stream, sway=0.0):
    """The shine of a drip: a hit on the upper left of its drop, and a short
    one high on the stream when it is long."""
    n1 = stream / 2 * .72
    r = n1 * 1.45
    ex, ey = x + sway, y + length - r
    spec(doc, ex - r * .38, ey - r * .3, max(r * .3, 5), max(r * .2, 4))
    if length > stream * 3:
        stroke(doc, [(x - stream * .22, y + length * .22), (x - stream * .2 + sway * .3, y + length * .42)],
               max(FLOOR, stream * .2), ACID_HI, (1, 1))


def drop(doc, x, y, r, col=ACID, lo=ACID_LO):
    """A falling drop: a point on top, round below."""
    d = (f'M{x:.1f} {y - r * 2.1:.1f}C{x + r * .35:.1f} {y - r * 1.2:.1f} {x + r:.1f} {y - r * .55:.1f} {x + r:.1f} {y:.1f}'
         f'A{r:.1f} {r:.1f} 0 1 1 {x - r:.1f} {y:.1f}C{x - r:.1f} {y - r * .55:.1f} {x - r * .35:.1f} {y - r * 1.2:.1f} {x:.1f} {y - r * 2.1:.1f}Z')
    acid_fill(doc, d, col, lo, ACID_HI, max(FLOOR, min(GOO_W, r * .6)), rim=max(4, r * .35))


def splash(doc, x, y, q, rnd, col=ACID, run=0, beads=3, on=None):
    """Where a gob of acid hit: a bold lobed pool, a few beads thrown off
    without ink (they are too small to carry a line), and, when `run` is set,
    one drip from its lower lip."""
    P = []
    k = 16
    ph, lobes = rnd.uniform(0, 6.3), rnd.choice((3, 4))
    for i in range(k):
        a = 2 * math.pi * i / k
        m = q * (1 + .16 * math.sin(lobes * a + ph) + .05 * math.sin(7 * a + ph * 2))
        P.append((x + math.cos(a) * m, y + math.sin(a) * m * .74))
    d = [path(P)]
    # the spray thrown on from the hit, away from where it came from
    th = rnd.uniform(-.5, .5) + (0 if x > 500 else math.pi)
    for j, (da, ln) in enumerate(((0, 1.9), (.5, 1.4), (-.55, 1.5))):
        a = th + da
        tip = (x + math.cos(a) * q * ln, y + math.sin(a) * q * ln * .74)
        base_l = (x + math.cos(a + .32) * q * .7, y + math.sin(a + .32) * q * .52)
        base_r = (x + math.cos(a - .32) * q * .7, y + math.sin(a - .32) * q * .52)
        r = q * .13
        d.append(f'M{base_l[0]:.1f} {base_l[1]:.1f}L{tip[0] + math.cos(a + 1.57) * r:.1f} {tip[1] + math.sin(a + 1.57) * r:.1f}'
                 f'A{r:.1f} {r:.1f} 0 1 0 {tip[0] - math.cos(a + 1.57) * r:.1f} {tip[1] - math.sin(a + 1.57) * r:.1f}'
                 f'L{base_r[0]:.1f} {base_r[1]:.1f}Z')
    if run:
        foot = q * 1.3
        d.append(goo_d([(x - foot * .6, y), (x + foot * .6, y)], [(x - foot * .6, y + q * .55), (x + foot * .6, y + q * .55)],
                       [(x + q * .1, run, foot, max(q * .55, 18))]))
    acid_fill(doc, d, col, ACID_LO, ACID_HI, GOO_W, rim=max(6, q * .3), on=on)
    spec(doc, x - q * .35, y - q * .3, max(6, q * .3), max(4, q * .16))
    if run:
        gloss(doc, x + q * .1, y + q * .55, run, max(q * .55, 18))
    for i in range(beads):
        a = th + rnd.uniform(-.9, .9)
        m = q * rnd.uniform(2.1, 2.6)
        r = max(9, q * rnd.uniform(.17, .26))
        bx, by = x + math.cos(a) * m, y + math.sin(a) * m * .8
        fill(doc, ell_d(bx, by, r, r * .88), ACID_LO)
        fill(doc, ell_d(bx - r * .15, by - r * .15, r * .8, r * .7), col)


def glow_eye(doc, x, y, r):
    """An eye lit by the acid from inside: a ring of light, no pupil."""
    fill(doc, ell_d(x, y, r * 1.6, r * 1.6), GLOW)
    fill(doc, ell_d(x, y, r * 1.05, r * 1.05), ACID_DEEP)
    fill(doc, ell_d(x, y, r * .78, r * .78), ACID)
    fill(doc, ell_d(x - r * .1, y - r * .1, r * .42, r * .42), GLOW)
    fill(doc, ell_d(x - r * .28, y - r * .3, max(r * .16, 4.5), max(r * .16, 4.5)), '#ffffff')


def coat(doc, top, thick, drips, rnd=None, w=GOO_W, on=None):
    """A coat of goo lying on a surface along `top` (left to right): thickest
    in the middle, thinning to nothing at both ends, sagging a little, with
    its drips (x, length, foot, stream) hanging straight down."""
    rnd = rnd or __import__('random').Random(len(top))
    T = sample(top, False, 6)
    n = len(T)
    u = np.linspace(0, 1, n)
    wob = np.interp(u, np.linspace(0, 1, 6), [rnd.uniform(.8, 1.2) for _ in range(6)])
    k = thick * np.sin(np.pi * u) ** .55 * wob + 3
    bottom = [(x, y + kk) for (x, y), kk in zip(T, k)]
    top_pts = [tuple(p) for p in T]
    # keep the drips inside the coat's span
    x0, x1 = T[0][0], T[-1][0]
    drips = [q for q in drips if x0 + q[2] * .6 < q[0] < x1 - q[2] * .6]
    d = goo_d(top_pts[::3] + [top_pts[-1]], bottom[::3] + [bottom[-1]], drips)
    acid_fill(doc, d, ACID, ACID_LO, ACID_HI, w, on=on)
    B = np.array(bottom)
    # one hit along the coat, on its upper left
    i = max(1, n // 4)
    spec(doc, T[i][0] + 6, T[i][1] + k[i] * .4, max(10, thick * .3), max(5, thick * .14), -20)
    for q in drips:
        x, length, foot, stream = q[:4]
        if length > 0:
            y = B[int(np.argmin(np.abs(B[:, 0] - x)))][1]
            gloss(doc, x, y, length, stream, q[4] if len(q) > 4 else 0)
    return d

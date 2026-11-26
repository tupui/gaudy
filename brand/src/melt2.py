#!/usr/bin/env python3
"""Two-colour studies of the GAUDY melt: bone letters, acid goo.

Writes brand/gaudy-melt2-<n>-wordmark.svg, -wordmark-clear.svg (no ground,
viewBox tight on the ink, for the page header) and -symbol.svg, then
brand/melt2-compare.png next to the single-colour melt.

The bone letters are the Rubik Mono One outlines from geom.py, untouched. The
goo is one more path on top. It is drawn as a smooth signed-distance field
(smooth unions give the wide shoulders, the necks and the drops of a liquid),
then traced into closed paths. Where the goo covers a letter's edge it hangs
over it by T units, so the bone edge always sits under acid: the two colours
overlap and never just touch, which is what leaves seams.

Plain paths only: no text, fonts, images, filters or clip paths.

Run with the same Python as build.py (it also needs numpy):
    /opt/homebrew/opt/python@3.14/bin/python3.14 -I -B brand/src/melt2.py           # all, then the sheet
    /opt/homebrew/opt/python@3.14/bin/python3.14 -I -B brand/src/melt2.py 2         # one study
    /opt/homebrew/opt/python@3.14/bin/python3.14 -I -B brand/src/melt2.py compare   # the sheet only
"""

import math
import sys
from collections import defaultdict
from pathlib import Path

import numpy as np

sys.path.insert(0, str(Path(__file__).resolve().parent))

from geom import (ACID, ASH, BONE, BRAND, ROT, SLUDGE, VOID, _f, add_drip, d, flat, glyph, move,  # noqa: E402,F401
                  scale, seg_len, seg_point, smooth, svg, word)


# ── fields ──────────────────────────────────────────────────────────────────

def _polylines(contours, step):
    out = []
    for con in contours:
        pts = []
        for s in con:
            n = 1 if s[0] == 'L' else max(2, math.ceil(seg_len(s) / step))
            pts += [seg_point(s, i / n) for i in range(n)]
        out.append(np.asarray(pts, float))
    return out


def letter_sdf(contours, X, Y, step=3.0):
    """Signed distance to the outline (negative inside, even-odd)."""
    polys = _polylines(contours, step)
    A = np.concatenate(polys)
    B = np.concatenate([np.roll(p, -1, 0) for p in polys])
    AB = B - A
    L2 = (AB ** 2).sum(1)
    L2[L2 == 0] = 1e-12
    dy = AB[:, 1].copy()
    dy[dy == 0] = 1e-12
    P = np.stack([X.ravel(), Y.ravel()], 1)
    D = np.empty(len(P))
    W = np.zeros(len(P), bool)
    for i in range(0, len(P), 2048):
        p = P[i:i + 2048]
        ap = p[:, None, :] - A[None]
        t = np.clip((ap * AB[None]).sum(2) / L2[None], 0, 1)
        q = ap - t[..., None] * AB[None]
        D[i:i + 2048] = np.sqrt((q ** 2).sum(2).min(1))
        py = p[:, 1:2]
        cross = (A[None, :, 1] > py) != (B[None, :, 1] > py)
        xint = A[None, :, 0] + (py - A[None, :, 1]) * AB[None, :, 0] / dy[None]
        W[i:i + 2048] = ((cross & (p[:, 0:1] < xint)).sum(1) % 2) == 1
    D[W] *= -1
    return D.reshape(X.shape)


def smin(a, b, k):
    """Smooth union: k is roughly the radius of the fillet where a meets b."""
    if k <= 0:
        return np.minimum(a, b)
    h = np.clip(0.5 + 0.5 * (b - a) / k, 0, 1)
    return b * (1 - h) + a * h - k * h * (1 - h)


def smax(a, b, k):
    return -smin(-a, -b, k)


def capsule(X, Y, a, b, r):
    ax, ay = a
    bx, by = b
    px, py = X - ax, Y - ay
    vx, vy = bx - ax, by - ay
    t = np.clip((px * vx + py * vy) / (vx * vx + vy * vy + 1e-12), 0, 1)
    return np.hypot(px - t * vx, py - t * vy) - r


def circle(X, Y, c, r):
    return np.hypot(X - c[0], Y - c[1]) - r


def ellipse(X, Y, c, a, b, ang=0.0):
    """Ellipse with half-axes a, b, turned by ang radians (approximate distance)."""
    ca, sa = math.cos(ang), math.sin(ang)
    u = (X - c[0]) * ca + (Y - c[1]) * sa
    v = -(X - c[0]) * sa + (Y - c[1]) * ca
    return (np.hypot(u / a, v / b) - 1) * min(a, b)


def curve_y(X, pts):
    """y(x) of a smooth curve through pts (sorted by x), flat beyond the ends."""
    segs = smooth(pts, tension=1.0)
    s = np.array([seg_point(sg, i / 40) for sg in segs for i in range(41)])
    order = np.argsort(s[:, 0])
    return np.interp(X, s[order, 0], s[order, 1])


# ── tracing ─────────────────────────────────────────────────────────────────

_CASES = {
    1: [('L', 'B')], 2: [('B', 'R')], 3: [('L', 'R')], 4: [('T', 'R')],
    6: [('T', 'B')], 7: [('L', 'T')], 8: [('L', 'T')], 9: [('T', 'B')],
    11: [('T', 'R')], 12: [('L', 'R')], 13: [('B', 'R')], 14: [('L', 'B')],
}


def trace(F, xs, ys):
    """Closed loops of the zero level of F (marching squares, linear edges)."""
    ny, nx = F.shape
    ins = F < 0
    code = (ins[:-1, :-1] * 8 + ins[:-1, 1:] * 4 + ins[1:, 1:] * 2 + ins[1:, :-1] * 1)

    def key(i, j, e):
        return {'T': ('h', i, j), 'B': ('h', i + 1, j), 'L': ('v', i, j), 'R': ('v', i, j + 1)}[e]

    def pt(k):
        kind, i, j = k
        if kind == 'h':
            a, b = F[i, j], F[i, j + 1]
            t = a / (a - b)
            return (xs[j] + t * (xs[j + 1] - xs[j]), ys[i])
        a, b = F[i, j], F[i + 1, j]
        t = a / (a - b)
        return (xs[j], ys[i] + t * (ys[i + 1] - ys[i]))

    nbr = defaultdict(list)
    for i, j in np.argwhere((code > 0) & (code < 15)):
        c = int(code[i, j])
        if c in (5, 10):
            centre = F[i:i + 2, j:j + 2].mean() < 0
            if (c == 5) == centre:
                pairs = [('L', 'T'), ('B', 'R')]
            else:
                pairs = [('L', 'B'), ('T', 'R')]
        else:
            pairs = _CASES[c]
        for e1, e2 in pairs:
            k1, k2 = key(i, j, e1), key(i, j, e2)
            nbr[k1].append(k2)
            nbr[k2].append(k1)

    loops, seen = [], set()
    for start in list(nbr):
        if start in seen:
            continue
        loop, prev, cur = [], None, start
        while True:
            seen.add(cur)
            loop.append(pt(cur))
            nxt = [k for k in nbr[cur] if k != prev]
            if not nxt:
                break
            prev, cur = cur, nxt[0]
            if cur == start:
                break
        if len(loop) > 8:
            loops.append(loop)
    return loops


def _rdp(pts, tol):
    if len(pts) < 3:
        return pts
    a, b = np.asarray(pts[0]), np.asarray(pts[-1])
    v = b - a
    n = np.hypot(*v) or 1.0
    P = np.asarray(pts)
    dist = np.abs((P[:, 0] - a[0]) * v[1] - (P[:, 1] - a[1]) * v[0]) / n
    i = int(dist.argmax())
    if dist[i] <= tol:
        return [pts[0], pts[-1]]
    return _rdp(pts[:i + 1], tol)[:-1] + _rdp(pts[i:], tol)


def to_paths(loops, tol=0.6):
    """Smooth closed contours (Catmull-Rom through a simplified loop)."""
    out = []
    for loop in loops:
        P = np.asarray(loop)
        far = int(np.hypot(*(P - P[0]).T).argmax())
        pts = _rdp(loop[:far + 1], tol)[:-1] + _rdp(loop[far:] + [loop[0]], tol)[:-1]
        if len(pts) >= 4:
            out.append(cr_closed(pts))
    return out


def cr_closed(pts):
    """Centripetal Catmull-Rom through pts as closed cubic segments (no cusps, no overshoot)."""
    n = len(pts)
    segs = []
    for i in range(n):
        p0, p1, p2, p3 = pts[i - 1], pts[i], pts[(i + 1) % n], pts[(i + 2) % n]
        d1, d2, d3 = (max(math.dist(a, b), 1e-9) for a, b in ((p0, p1), (p1, p2), (p2, p3)))
        s1, s2, s3 = math.sqrt(d1), math.sqrt(d2), math.sqrt(d3)
        c1 = tuple((d1 * p2[k] - d2 * p0[k] + (2 * d1 + 3 * s1 * s2 + d2) * p1[k]) / (3 * s1 * (s1 + s2))
                   for k in (0, 1))
        c2 = tuple((d3 * p1[k] - d2 * p3[k] + (2 * d3 + 3 * s3 * s2 + d2) * p2[k]) / (3 * s3 * (s3 + s2))
                   for k in (0, 1))
        segs.append(('C', tuple(p1), c1, c2, tuple(p2)))
    return segs


# ── goo ─────────────────────────────────────────────────────────────────────

def cone(X, Y, x, ya, ra, yb, rb):
    """A vertical stream: radius ra at (x, ya) to radius rb at (x, yb), tangent sides."""
    h = max(abs(yb - ya), 1e-6)
    px = np.abs(X - x)
    py = (Y - ya) * (1 if yb >= ya else -1)
    b = (ra - rb) / h
    a = math.sqrt(max(1 - b * b, 1e-9))
    k = -b * px + a * py
    return np.where(k < 0, np.hypot(px, py) - ra,
                    np.where(k > a * h, np.hypot(px, py - h) - rb, a * px + b * py - ra))


def drip(X, Y, x, y0, length, w, r):
    """A stream leaving y0 `w` wide, thinning to a neck, ending in a drop of radius r."""
    yc = y0 + length - r
    stream = cone(X, Y, x, y0 - 30, w / 2, yc - r * 0.8, w * 0.36)
    return smin(stream, circle(X, Y, (x, yc), r), r * 0.7)


class Goo:
    """The goo on one letter, in that letter's coordinates.

    mode   'pour': acid above `line` (a smooth curve through (x, y) points);
           'dip': acid below it, creeping up the letter's edges by `climb`;
           'full': the whole letter; 'none': only the streams below.
    runs   (x, y0, length, w, r): streams that hang from the acid and stop on the face.
    falls  (x, edge_y, length, w, r[, wf]): a run `wf` wide down the face to
           an edge, spreading along it, then off it as a drip `w` wide.
    drips  (x, edge_y, length, w, r): a drip off an edge the acid already covers.
    T      how far the acid hangs over the letter's edges.
    """

    def __init__(self, letter, mode='pour', line=None, runs=(), falls=(), drips=(), T=8.0,
                 shoulder=90.0, climb=0.0, reach=45.0, outside=1.0):
        self.letter, self.mode, self.line = letter, mode, line
        self.runs, self.falls, self.drips = runs, falls, drips
        self.T, self.shoulder, self.climb, self.reach = T, shoulder, climb, reach
        self.outside = outside

    def field(self, X, Y, dl):
        T = self.T
        if self.mode == 'full':
            face = np.full(X.shape, -1e3)
        elif self.mode == 'none':
            face = np.full(X.shape, 1e3)
        elif self.mode == 'pour':
            face = Y - curve_y(X, self.line)
        else:
            creep = self.climb * np.exp(-np.abs(dl) / self.reach)
            face = (curve_y(X, self.line) - creep) - Y
        for x, y0, length, w, r in self.runs:
            face = smin(face, drip(X, Y, x, y0, length, w, r), self.shoulder)
        for x, ey, length, w, r, *wf in self.falls:
            wf = wf[0] if wf else w * 0.7
            # a thin run down the face that flares where it meets the edge, the
            # way a run spreads into the bead that forms along an edge
            run = cone(X, Y, x, -300, wf * 0.45, ey, wf * 0.55)
            slope = (edge_near(self.letter, x + 12, ey) - edge_near(self.letter, x - 12, ey)) / 24
            ang = math.atan(slope)
            # sat a little inside the edge, so its ends cross the outline
            # at an angle instead of thinning out along it
            lens = ellipse(X, Y, (x + w * 0.14 * math.sin(ang), ey - w * 0.14 * math.cos(ang)),
                           w * 1.05, w * 0.26, ang)
            face = smin(face, smin(run, lens, w * 0.55), self.shoulder)
        # the cover over the edges thins out a little towards the goo's own
        # edge, so it does not end in a step where the goo crosses the outline
        Te = T * (0.5 + 0.5 * np.clip(-face / 120, 0, 1))
        on = smax(face, dl - Te, T * 0.5)
        for x, ey, length, w, r, *_ in self.falls:
            on = smin(on, drip(X, Y, x, ey + T * 0.3, length, w, r), w * self.outside)
        for x, ey, length, w, r in self.drips:
            on = smin(on, drip(X, Y, x, ey + T * 0.3, length, w, r), w * self.outside)
        return on


def goo_paths(letter, goo, res=4.0, tol=0.6, margin=160.0, below=900.0, dl_cache={}):
    x0, y0, x1, y1 = _bb(letter)
    box = (x0 - margin, y0 - margin, x1 + margin, y1 + below)
    xs = np.arange(box[0], box[2] + res, res)
    ys = np.arange(box[1], box[3] + res, res)
    X, Y = np.meshgrid(xs, ys)
    key = (round(x0, 3), round(y0, 3), round(x1, 3), round(y1, 3), len(letter), res, margin, below)
    if key not in dl_cache:
        dl_cache[key] = letter_sdf(letter, X, Y, step=4.0)
    F = goo.field(X, Y, dl_cache[key])
    F[0, :] = F[-1, :] = F[:, 0] = F[:, -1] = 1.0
    return to_paths(trace(F, xs, ys), tol)


def _bb(contours):
    pts = np.concatenate(_polylines(contours, 4.0))
    return pts[:, 0].min(), pts[:, 1].min(), pts[:, 0].max(), pts[:, 1].max()


# ── output ──────────────────────────────────────────────────────────────────

def P(contours, fill):
    return f'<path fill="{fill}" fill-rule="evenodd" d="{d(contours)}"/>'


def ink_box(contours):
    return _bb(contours)


def write(n, kind, text):
    p = BRAND / f'gaudy-melt2-{n}-{kind}.svg'
    p.write_text(text)
    print('wrote', p.name, f'{len(text) / 1024:.1f}K')


def wordmark(n, bone, acid, title, base=BONE, pad=150.0, clear_pad=8.0):
    x0, y0, x1, y1 = ink_box(bone + acid)
    layers = P(bone, base) + P(acid, ACID)
    w, h = x1 - x0 + 2 * pad, y1 - y0 + 2 * pad
    body = f'<g transform="translate({_f(pad - x0)} {_f(pad - y0)})">{layers}</g>'
    write(n, 'wordmark', svg(w, h, body, title, size=(round(w / 4), round(h / 4))))
    # the header copy: no ground, the viewBox tight on the ink
    m = clear_pad
    vb = f'{_f(x0 - m)} {_f(y0 - m)} {_f(x1 - x0 + 2 * m)} {_f(y1 - y0 + 2 * m)}'
    cw, ch = x1 - x0 + 2 * m, y1 - y0 + 2 * m
    text = (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="{vb}" width="{_f(cw / 4)}" height="{_f(ch / 4)}">'
            f'<title>{title}</title>{layers}</svg>\n')
    write(n, 'wordmark-clear', text)


def symbol(n, bone, acid, title, box=(5, 2.5, 22, 27.5), base=BONE):
    """The same box as the single-colour melt symbol, top-aligned under its
    drips; a G without drips below it is centred instead."""
    x0, y0, x1, y1 = ink_box(bone + acid)
    bx, by, bw, bh = box
    k = min(bw / (x1 - x0), bh / (y1 - y0))
    dx = bx + (bw - (x1 - x0) * k) / 2
    if (y1 - y0) < 1.1 * (x1 - x0):
        by = (32 - (y1 - y0) * k) / 2

    def tf(cs):
        return move(scale(move(cs, -x0, -y0), k), dx, by)

    body = P(tf(bone), base) + P(tf(acid), ACID)
    write(n, 'symbol', svg(32, 32, body, title, size=(32, 32)))


# ── helpers for placing goo ─────────────────────────────────────────────────

def edge_ys(letter, x):
    """Every y where the vertical line at x crosses the letter's outline, sorted."""
    from geom import seg_x_hits
    return sorted(seg_point(s, t)[1] for con in letter for s in con for t in seg_x_hits(s, x))


def bottom(letter, x):
    return edge_ys(letter, x)[-1]


def edge_near(letter, x, y):
    return min(edge_ys(letter, x), key=lambda v: abs(v - y))


def ledge(letter, x, near):
    """The crossing at x closest to y = near (an edge the goo can hang from)."""
    return min(edge_ys(letter, x), key=lambda y: abs(y - near))


def build(letters, goos, res=4.0, tol=0.7):
    acid = []
    for L, g in zip(letters, goos):
        if isinstance(g, Goo):
            acid += goo_paths(L, g, res=res, tol=tol)
        elif g:
            acid += g                    # exact contours, used as they are
    return acid




# ── 1 · pour ────────────────────────────────────────────────────────────────
# Acid poured over bone letters: it coats the tops, runs down the faces and
# drips off the bottoms and off the ledges inside the letters.

def pour():
    L, _ = word('GAUDY', gap=46)
    G, A, U, D, Y = L
    goos = [
        Goo(G, line=[(-80, 150), (40, 165), (190, 210), (330, 160), (470, 135), (600, 122), (740, 142),
                     (860, 150)],
            falls=[(190, bottom(G, 190), 250, 100, 56)]),
        Goo(A, line=[(780, 250), (980, 215), (1203, 110), (1420, 200), (1640, 260)],
            runs=[(1352, 180, 270, 70, 42)]),
        Goo(U, line=[(1620, 215), (1700, 232), (1785, 258), (1880, 222), (2017, 200), (2150, 188), (2262, 205),
                     (2410, 225)],
            falls=[(1785, bottom(U, 1785), 470, 90, 52)], runs=[(2262, 185, 170, 64, 38)]),
        Goo(D, line=[(2400, 180), (2470, 195), (2558, 228), (2680, 168), (2780, 122), (3000, 172), (3180, 250)],
            falls=[(2558, bottom(D, 2558), 270, 88, 50)]),
        Goo(Y, line=[(3170, 140), (3330, 178), (3460, 200), (3577, 252), (3700, 205), (3830, 165), (3990, 140)],
            falls=[(3322, ledge(Y, 3322, 200), 230, 62, 38)]),
    ]
    return flat(L), build(L, goos)


def pour_symbol():
    """Poured on, running down the face; nothing reaches the bottom yet, so the
    G keeps its round silhouette and sits centred in the tile."""
    G = glyph('G')
    g = Goo(G, line=[(0, 360), (250, 375), (450, 330), (640, 380), (900, 380)], T=8, shoulder=120,
            runs=[(190, 360, 230, 110, 62), (660, 380, 170, 100, 56)])
    return G, goo_paths(G, g, tol=1.5)


# ── 2 · dip ─────────────────────────────────────────────────────────────────
# Bone letters dipped in acid to the waist: the acid creeps up their edges and
# drips off the bottoms where the single-colour melt drips.

def dip():
    L, _ = word('GAUDY', gap=46)
    G, A, U, D, Y = L
    kw = dict(mode='dip', climb=55, reach=38)
    goos = [
        Goo(G, line=[(-80, 425), (150, 410), (440, 395), (640, 415), (840, 430)], **kw,
            drips=[(412, bottom(G, 412), 200, 108, 60)]),
        Goo(A, line=[(780, 350), (1000, 330), (1203, 320), (1420, 335), (1640, 350)], **kw,
            drips=[(1203, ledge(A, 1203, 595), 150, 64, 38)]),
        Goo(U, line=[(1620, 400), (1800, 420), (2017, 395), (2250, 415), (2410, 420)], **kw,
            drips=[(2002, bottom(U, 2002), 600, 86, 50)]),
        Goo(D, line=[(2400, 435), (2600, 420), (2800, 445), (3000, 430), (3180, 440)], **kw,
            drips=[(2687, bottom(D, 2687), 330, 82, 48)]),
        Goo(Y, line=[(3170, 430), (3450, 440), (3577, 420), (3700, 440), (3990, 430)], **kw),
    ]
    return flat(L), build(L, goos)


def dip_symbol():
    G = glyph('G')
    g = Goo(G, mode='dip', line=[(0, 430), (250, 410), (500, 395), (750, 415), (900, 420)],
            climb=70, reach=50, T=8, shoulder=110,
            drips=[(330, bottom(G, 330), 380, 136, 80), (600, bottom(G, 600), 170, 124, 70)])
    return G, goo_paths(G, g, tol=1.5)


# ── 3 · spread ──────────────────────────────────────────────────────────────
# The G is the mutant, all acid, exactly the single-colour melt G; the
# contamination spreads from it into the word and thins out until the Y is
# still clean. The rest of the word is ash, not bone: bone and acid are almost
# the same lightness (about 1.05:1), so on bone the spread only shows by hue at
# header size, while on ash it reads as live acid eating dead letters.

def melt_g():
    """The G of the single-colour melt, exactly as build.py draws it."""
    return add_drip(glyph('G'), 470, 175, 108, 180, 60, thin_at=0.4)


def spread():
    L, _ = word('GAUDY', gap=46)
    Gm = word('G', mods={0: lambda g: melt_g()})[0][0]
    G, A, U, D, Y = L
    goos = [
        Gm,
        Goo(A, line=[(780, 760), (950, 750), (1060, 705), (1130, 680), (1152, 560), (1178, 482), (1210, 466),
                     (1420, 430), (1640, 405)],
            drips=[(905, bottom(A, 905), 230, 90, 52)], runs=[(1460, 420, 150, 64, 38)]),
        Goo(U, line=[(1620, 360), (1785, 345), (2017, 320), (2250, 300), (2410, 290)],
            falls=[(1785, bottom(U, 1785), 470, 90, 52)], runs=[(2262, 300, 150, 60, 36)]),
        Goo(D, line=[(2400, 190), (2558, 175), (2780, 112), (3000, 100), (3180, 95)],
            runs=[(2558, 175, 170, 66, 40)]),
        None,
    ]
    return flat([A, U, D, Y]), build(L, goos)


def spread_symbol():
    """The mutant G is all acid: the single-colour melt symbol, unchanged."""
    g = add_drip(glyph('G'), 330, 200, 136, 380, 80)
    g = add_drip(g, 600, 135, 124, 170, 70, thin_at=0.4)
    return [], g


VARIANTS = {1: (pour, pour_symbol, 'pour', BONE), 2: (dip, dip_symbol, 'dip', BONE),
            3: (spread, spread_symbol, 'spread', ASH)}

# ── comparison sheet ────────────────────────────────────────────────────────

def compare(out=BRAND / 'melt2-compare.png'):
    """brand/melt2-compare.png: the current melt and the three studies, large,
    at 40 px in a header bar, and as the symbol at 32 and 16 px (plus a pixel
    zoom of each, so the raster can be judged)."""
    import re
    import subprocess
    import tempfile
    from PIL import Image, ImageDraw, ImageFont

    tmp = Path(tempfile.mkdtemp())

    def rgb(h):
        return tuple(int(h[i:i + 2], 16) for i in (1, 3, 5))

    def render(src, **size):
        dst = tmp / f'{len(list(tmp.iterdir()))}.png'
        args = ['rsvg-convert'] + [f'--{k}={v}' for k, v in size.items()] + [str(src), '-o', str(dst)]
        subprocess.run(args, check=True)
        return Image.open(dst).convert('RGBA')

    # the current mark, cropped to its ink like web/assets/gaudy.svg
    cur = (BRAND / 'gaudy-1-wordmark.svg').read_text()
    cur = re.sub(r'<rect[^>]*/>', '', cur, count=1)
    cur = re.sub(r'viewBox="[^"]*" width="[^"]*" height="[^"]*"',
                 'viewBox="142 142 3984 1380" width="996" height="345"', cur, count=1)
    cur_clear = tmp / 'cur.svg'
    cur_clear.write_text(cur)
    rows = [('GAUDY 1 · melt  (current, one colour)', cur_clear, BRAND / 'gaudy-1-symbol.svg')]
    for n, (_, _, name, base) in sorted(VARIANTS.items()):
        rows.append((f'melt2-{n} · {name}, {"bone" if base == BONE else "ash"} + acid', BRAND / f'gaudy-melt2-{n}-wordmark-clear.svg',
                     BRAND / f'gaudy-melt2-{n}-symbol.svg'))

    W, RH, M, FH = 1840, 380, 40, 150
    sheet = Image.new('RGB', (W, M + RH * len(rows) + FH), rgb(VOID))
    dr = ImageDraw.Draw(sheet)
    font = ImageFont.truetype('/System/Library/Fonts/Menlo.ttc', 22)
    small = ImageFont.truetype('/System/Library/Fonts/Menlo.ttc', 15)
    for i, (label, wm, sym) in enumerate(rows):
        y = M + i * RH
        if i:
            dr.line([(M, y - 20), (W - M, y - 20)], fill=rgb(ROT), width=2)
        dr.text((M, y), label, font=font, fill=rgb(BONE))
        big = render(wm, height=250)
        sheet.paste(big, (M, y + 48), big)
        x = M + 1010
        # header bar: the mark at 40 px tall, as web/theme.css sets it
        bar = Image.new('RGB', (760, 72), rgb(VOID))
        bd = ImageDraw.Draw(bar)
        bd.rectangle([0, 0, 759, 71], outline=rgb(ROT), width=1)
        logo = render(wm, height=40)
        bar.paste(logo, (16, 16), logo)
        bd.text((16 + logo.width + 24, 26), '65.9M keys/s', font=small, fill=rgb(ASH))
        sheet.paste(bar, (x, y + 48))
        dr.text((x, y + 128), 'header, 40 px', font=small, fill=rgb(ASH))
        # the symbol at size, and blown up pixel for pixel
        s32, s16 = render(sym, width=32, height=32), render(sym, width=16, height=16)
        sy = y + 180
        sheet.paste(s32, (x, sy), s32)
        dr.text((x, sy + 44), '32 px', font=small, fill=rgb(ASH))
        sheet.paste(s16, (x + 90, sy + 8), s16)
        dr.text((x + 82, sy + 44), '16 px', font=small, fill=rgb(ASH))
        z32 = s32.resize((128, 128), Image.NEAREST)
        z16 = s16.resize((128, 128), Image.NEAREST)
        bgz = Image.new('RGBA', (128, 128), rgb(VOID) + (255,))
        sheet.paste(Image.alpha_composite(bgz, z32), (x + 190, sy - 6))
        dr.text((x + 190, sy + 128), '32 px ×4', font=small, fill=rgb(ASH))
        sheet.paste(Image.alpha_composite(bgz, z16), (x + 350, sy - 6))
        dr.text((x + 350, sy + 128), '16 px ×8', font=small, fill=rgb(ASH))
        # a browser tab at 16 px
        tab = Image.new('RGB', (200, 36), rgb(SLUDGE))
        td = ImageDraw.Draw(tab)
        td.rectangle([0, 0, 199, 35], outline=rgb(ROT), width=1)
        tab.paste(s16, (12, 10), s16)
        td.text((38, 9), 'gaudy', font=small, fill=rgb(BONE))
        sheet.paste(tab, (x + 510, sy + 40))
        dr.text((x + 510, sy + 84), 'tab, 16 px', font=small, fill=rgb(ASH))
    # the same comparison with the letters, not the drips, at one height: at a
    # fixed 40 px a mark with shorter drips gets bigger letters for free
    y = M + len(rows) * RH
    dr.line([(M, y - 20), (W - M, y - 20)], fill=rgb(ROT), width=2)
    dr.text((M, y), 'same letter height (cap = 21 px, as the current mark at 40 px)', font=font, fill=rgb(BONE))
    x = M
    for label, wm, _ in rows:
        vb = [float(v) for v in re.search(r'viewBox="([^"]*)"', Path(wm).read_text()).group(1).split()]
        img = render(wm, height=round(21 * vb[3] / 700))
        sheet.paste(img, (x, y + 44), img)
        dr.text((x, y + 52 + img.height), label.split('  (')[0].split(',')[0], font=small, fill=rgb(ASH))
        x += img.width + 70
    sheet.save(out)
    print('wrote', out.name)


if __name__ == '__main__':
    import time
    if sys.argv[1:] == ['compare']:
        compare()
        sys.exit()
    which = [int(a) for a in sys.argv[1:]] or sorted(VARIANTS)
    for n in which:
        t0 = time.time()
        wm, sym, name, base = VARIANTS[n]
        bone, acid = wm()
        wordmark(n, bone, acid, f'GAUDY, melt, {name}', base=base)
        bone, acid = sym()
        symbol(n, bone, acid, f'GAUDY, melt, {name}', base=base)
        print(f'  {name}: {time.time() - t0:.1f}s')
    compare()

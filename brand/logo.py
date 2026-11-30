#!/usr/bin/env python3
"""Writes the logo: brand/gaudy-1-wordmark.svg and brand/gaudy-1-symbol.svg.

Both are plain paths on the void ground. The letters are Rubik Mono One
outlines (web/assets/fonts, SIL OFL 1.1), and each drip is part of its
letter's outline.

Coordinates are SVG-like: y grows down, a glyph's baseline sits at y = 700
and its cap height at y = 0 (1000 units per em). A contour is a list of
segments: ('L', p0, p1) or ('C', p0, c1, c2, p1), with points as (x, y).

Run with a Python that has fontTools (here Homebrew 3.14) and the brotli CLI on PATH:
    /opt/homebrew/opt/python@3.14/bin/python3.14 -I brand/logo.py
"""

import math
import subprocess
import sys
import types
from pathlib import Path

BRAND = Path(__file__).resolve().parent
FONT = BRAND.parent / 'web' / 'assets' / 'fonts' / 'rubik-mono-one-400.woff2'

CAP = 700.0
PAD = 150.0

VOID = '#050604'
ACID = '#C6FF1A'

def _install_brotli():
    """fontTools needs brotli to read woff2; borrow the brotli CLI if the module is missing."""
    try:
        import brotli  # noqa: F401
    except ImportError:
        mod = types.ModuleType('brotli')

        def decompress(data):
            return subprocess.run(['brotli', '-d', '-c'], input=data, capture_output=True, check=True).stdout

        mod.decompress = decompress
        sys.modules['brotli'] = mod

_install_brotli()

from fontTools.pens.basePen import BasePen  # noqa: E402
from fontTools.ttLib import TTFont  # noqa: E402

class _SegPen(BasePen):
    def __init__(self, glyphset):
        super().__init__(glyphset)
        self.contours = []
        self.cur = None
        self.start = None
        self.pos = None

    def _p(self, pt):
        return (float(pt[0]), CAP - float(pt[1]))

    def _moveTo(self, pt):
        self.cur = []
        self.start = self.pos = self._p(pt)

    def _lineTo(self, pt):
        p = self._p(pt)
        self.cur.append(('L', self.pos, p))
        self.pos = p

    def _curveToOne(self, a, b, c):
        a, b, c = self._p(a), self._p(b), self._p(c)
        self.cur.append(('C', self.pos, a, b, c))
        self.pos = c

    def _qCurveToOne(self, a, b):
        q, e = self._p(a), self._p(b)
        s = self.pos
        c1 = (s[0] + 2 / 3 * (q[0] - s[0]), s[1] + 2 / 3 * (q[1] - s[1]))
        c2 = (e[0] + 2 / 3 * (q[0] - e[0]), e[1] + 2 / 3 * (q[1] - e[1]))
        self.cur.append(('C', s, c1, c2, e))
        self.pos = e

    def _closePath(self):
        if self.pos != self.start:
            self.cur.append(('L', self.pos, self.start))
        self.contours.append(self.cur)
        self.cur = None

    _endPath = _closePath

_FONT = TTFont(str(FONT))

def glyph(ch):
    glyphs = _FONT.getGlyphSet()
    pen = _SegPen(glyphs)
    glyphs[_FONT.getBestCmap()[ord(ch)]].draw(pen)
    return pen.contours

def map_pts(contours, fn):
    return [[(s[0],) + tuple(fn(p) for p in s[1:]) for s in con] for con in contours]

def move(contours, dx, dy=0.0):
    return map_pts(contours, lambda p: (p[0] + dx, p[1] + dy))

def scale(contours, k):
    return map_pts(contours, lambda p: (p[0] * k, p[1] * k))

def _lerp(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)

def seg_point(s, t):
    if s[0] == 'L':
        return _lerp(s[1], s[2], t)
    p0, p1, p2, p3 = s[1:]
    u = 1 - t
    return (u ** 3 * p0[0] + 3 * u * u * t * p1[0] + 3 * u * t * t * p2[0] + t ** 3 * p3[0],
            u ** 3 * p0[1] + 3 * u * u * t * p1[1] + 3 * u * t * t * p2[1] + t ** 3 * p3[1])

def seg_tangent(s, t):
    if s[0] == 'L':
        d = (s[2][0] - s[1][0], s[2][1] - s[1][1])
    else:
        e = 1e-4
        a = seg_point(s, max(0.0, t - e))
        b = seg_point(s, min(1.0, t + e))
        d = (b[0] - a[0], b[1] - a[1])
    m = math.hypot(*d) or 1.0
    return (d[0] / m, d[1] / m)

def seg_split(s, t):
    if s[0] == 'L':
        m = _lerp(s[1], s[2], t)
        return ('L', s[1], m), ('L', m, s[2])
    p0, p1, p2, p3 = s[1:]
    a = _lerp(p0, p1, t)
    b = _lerp(p1, p2, t)
    c = _lerp(p2, p3, t)
    d = _lerp(a, b, t)
    e = _lerp(b, c, t)
    m = _lerp(d, e, t)
    return ('C', p0, a, d, m), ('C', m, e, c, p3)

def seg_len(s, n=24):
    pts = [seg_point(s, i / n) for i in range(n + 1)]
    return sum(math.dist(pts[i], pts[i + 1]) for i in range(n))

def seg_x_hits(s, x):
    """Parameters t where the segment crosses the vertical line at x."""
    out = []
    if s[0] == 'L':
        x0, x1 = s[1][0], s[2][0]
        if x0 != x1 and (x0 - x) * (x1 - x) <= 0:
            out.append((x - x0) / (x1 - x0))
        return out
    n = 64
    prev_t, prev_v = 0.0, seg_point(s, 0.0)[0] - x
    for i in range(1, n + 1):
        t = i / n
        v = seg_point(s, t)[0] - x
        if prev_v == 0:
            out.append(prev_t)
        elif prev_v * v < 0:
            lo, hi = prev_t, t
            for _ in range(40):
                mid = (lo + hi) / 2
                if (seg_point(s, lo)[0] - x) * (seg_point(s, mid)[0] - x) <= 0:
                    hi = mid
                else:
                    lo = mid
            out.append((lo + hi) / 2)
        prev_t, prev_v = t, v
    return out

def bbox(contours):
    xs, ys = [], []
    for con in contours:
        for s in con:
            for i in range(9):
                p = seg_point(s, i / 8)
                xs.append(p[0])
                ys.append(p[1])
    return min(xs), min(ys), max(xs), max(ys)

def rev_seg(s):
    return (s[0],) + tuple(reversed(s[1:]))

def reverse(con):
    return [rev_seg(s) for s in reversed(con)]

def _bottom_hit(con, x):
    best = None
    for si, s in enumerate(con):
        for t in seg_x_hits(s, x):
            p = seg_point(s, t)
            if best is None or p[1] > best[0]:
                best = (p[1], si, t, p)
    return best

def _drip_lr(pl, tl, pr, tr, cx, y0, w, length, r, lean=0.0, thin_at=0.55):
    """Cubic segments of one drip from pl to pr (left to right), hanging below y0.

    One curve flares from the edge into the stream like a horn, so the shoulder
    and the taper are the same gesture; the stream is thinnest (width w) about
    `thin_at` of the way down, then swells into a rounded drop of radius r,
    only slightly wider than the stream.
    """
    yc = y0 + length - r                  # centre of the drop
    yt = y0 + thin_at * (yc - y0)         # thinnest point of the stream
    h = w / 2
    bx = cx + lean
    K = 0.5523
    ry = 1.08 * r                         # the drop hangs a little long
    segs = []
    cur = pl

    def c(a, b, e):
        nonlocal cur
        segs.append(('C', cur, a, b, e))
        cur = e

    dl = abs((cx - h) - pl[0])
    dr = abs(pr[0] - (cx + h))
    c((pl[0] + tl[0] * 0.8 * dl, pl[1] + tl[1] * 0.8 * dl), (cx - h, yt - 0.62 * (yt - y0)), (cx - h, yt))
    c((cx - h, yt + 0.5 * (yc - yt)), (bx - r, yc - 0.5 * (yc - yt)), (bx - r, yc))
    c((bx - r, yc + K * ry), (bx - K * r, yc + ry), (bx, yc + ry))
    c((bx + K * r, yc + ry), (bx + r, yc + K * ry), (bx + r, yc))
    c((bx + r, yc - 0.5 * (yc - yt)), (cx + h, yt + 0.5 * (yc - yt)), (cx + h, yt))
    c((cx + h, yt - 0.62 * (yt - y0)), (pr[0] - tr[0] * 0.8 * dr, pr[1] - tr[1] * 0.8 * dr), pr)
    return segs

def add_drip(contours, cx, s, w, length, r, lean=0.0, thin_at=0.55):
    """Replace a stretch of the lowest edge under x = cx by a drip of goo.

    The drip becomes part of that contour: no extra shape, no seam.
    `s` is the half-width where the shoulder leaves the edge, `w` the width of
    the stream at its thinnest, `length` how far below the edge it hangs and
    `r` the radius of the drop.
    """
    pick = None
    for ci, con in enumerate(contours):
        h = _bottom_hit(con, cx)
        if h and (pick is None or h[0] > pick[1][0]):
            pick = (ci, h)
    ci, mid = pick
    con = contours[ci]
    y0 = mid[0]
    a = _bottom_hit(con, cx - s)
    b = _bottom_hit(con, cx + s)
    na = len(con)

    def fwd_len(h1, h2):
        i, t = h1[1], h1[2]
        j, u = h2[1], h2[2]
        if i == j and t <= u:
            return abs(u - t) * seg_len(con[i])
        total = seg_len(seg_split(con[i], t)[1])
        k = (i + 1) % na
        while k != j:
            total += seg_len(con[k])
            k = (k + 1) % na
        return total + seg_len(seg_split(con[j], u)[0])

    start, end = (a, b) if fwd_len(a, b) <= fwd_len(b, a) else (b, a)
    si, ts, ps = start[1], start[2], start[3]
    ei, te, pe = end[1], end[2], end[3]
    t_s = seg_tangent(con[si], ts)
    t_e = seg_tangent(con[ei], te)

    if ps[0] < pe[0]:
        drip = _drip_lr(ps, t_s, pe, t_e, cx, y0, w, length, r, lean, thin_at)
    else:
        flip = lambda t: (-t[0], -t[1])  # noqa: E731
        drip = reverse(_drip_lr(pe, flip(t_e), ps, flip(t_s), cx, y0, w, length, r, lean, thin_at))

    head = seg_split(con[si], ts)[0]
    tail = seg_split(con[ei], te)[1]
    out = [tail]
    k = (ei + 1) % na
    if si == ei:
        for _ in range(na - 1):
            out.append(con[k])
            k = (k + 1) % na
    else:
        while k != si:
            out.append(con[k])
            k = (k + 1) % na
    out.append(head)
    out.extend(drip)
    out = [sg for sg in out if seg_len(sg, 4) > 1e-6]
    new = list(contours)
    new[ci] = out
    return new

def _f(v):
    s = f'{v:.2f}'.rstrip('0').rstrip('.')
    return '0' if s in ('-0', '') else s

def d(contours):
    out = []
    for con in contours:
        if not con:
            continue
        p = con[0][1]
        parts = [f'M{_f(p[0])} {_f(p[1])}']
        for s in con:
            if s[0] == 'L':
                parts.append(f'L{_f(s[2][0])} {_f(s[2][1])}')
            else:
                parts.append('C' + ' '.join(f'{_f(q[0])} {_f(q[1])}' for q in s[2:]))
        parts.append('Z')
        out.append(''.join(parts))
    return ''.join(out)

def svg(w, h, body, size):
    """The contours on the void ground; `size` sets the width and height attributes."""
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {_f(w)} {_f(h)}" width="{size[0]}" height="{size[1]}">'
            f'<title>GAUDY, melt</title><rect width="{_f(w)}" height="{_f(h)}" fill="{VOID}"/>{body}</svg>\n')

def fit(contours, box):
    """Scale and move contours to the top of box = (x, y, w, h), keeping proportions."""
    x0, y0, x1, y1 = bbox(contours)
    bx, by, bw, bh = box
    k = min(bw / (x1 - x0), bh / (y1 - y0))
    return move(scale(move(contours, -x0, -y0), k), bx + (bw - (x1 - x0) * k) / 2, by)


def wordmark():
    """The word is its own address (G·A·UDY). Goo leaves the letters where it
    would pool: the low points of the bowls and the flat of the D."""
    drips = {
        0: lambda g: add_drip(g, 470, 175, 108, 180, 60, thin_at=0.4),
        2: lambda g: add_drip(g, 410, 215, 86, 640, 50, lean=-2),
        3: lambda g: add_drip(g, 335, 140, 82, 330, 48),
    }
    contours, pen = [], 0.0
    for i, ch in enumerate('GAUDY'):
        g = glyph(ch)
        x0, _, x1, _ = bbox(g)
        contours += move(drips[i](g) if i in drips else g, pen - x0)
        pen += x1 - x0 + 46
    x0, y0, x1, y1 = bbox(contours)
    w, h = x1 - x0 + 2 * PAD, y1 - y0 + 2 * PAD
    body = f'<g transform="translate({_f(PAD - x0)} {_f(PAD - y0)})"><path fill="{ACID}" d="{d(contours)}"/></g>'
    return svg(w, h, body, (round(w / 4), round(h / 4)))


def symbol():
    g = add_drip(glyph('G'), 330, 200, 136, 380, 80)
    g = add_drip(g, 600, 135, 124, 170, 70, thin_at=0.4)
    return svg(32, 32, f'<path fill="{ACID}" d="{d(fit(g, (5, 2.5, 22, 27.5)))}"/>', (32, 32))


if __name__ == '__main__':
    (BRAND / 'gaudy-1-wordmark.svg').write_text(wordmark())
    (BRAND / 'gaudy-1-symbol.svg').write_text(symbol())

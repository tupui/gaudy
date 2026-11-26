"""Outlines and the small amount of geometry the marks need.

Letterforms are Rubik Mono One outlines (SIL OFL 1.1, licence in ../fonts),
read from the woff2 and converted to paths, so no SVG depends on a font.
Coordinates are SVG-like: y grows down, a glyph's baseline sits at y = 700
and its cap height at y = 0 (1000 units per em).

A contour is a list of segments. A segment is ('L', p0, p1) or
('C', p0, c1, c2, p1), with points as (x, y) tuples.
"""

import math
import subprocess
import sys
import types
from pathlib import Path

BRAND = Path(__file__).resolve().parent.parent
FONT = BRAND / 'fonts' / 'rubik-mono-one-400.woff2'

CAP = 700.0

VOID = '#050604'
SLUDGE = '#10140B'
ROT = '#2A3320'
ASH = '#7C886F'
BONE = '#EEF3E2'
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


_FONT = None


def glyph(ch):
    global _FONT
    if _FONT is None:
        _FONT = TTFont(str(FONT))
    gs = _FONT.getGlyphSet()
    name = _FONT.getBestCmap()[ord(ch)]
    pen = _SegPen(gs)
    gs[name].draw(pen)
    return pen.contours


# ── transforms ──────────────────────────────────────────────────────────────

def map_pts(contours, fn):
    return [[(s[0],) + tuple(fn(p) for p in s[1:]) for s in con] for con in contours]


def move(contours, dx, dy=0.0):
    return map_pts(contours, lambda p: (p[0] + dx, p[1] + dy))


def scale(contours, k, ox=0.0, oy=0.0):
    return map_pts(contours, lambda p: (ox + (p[0] - ox) * k, oy + (p[1] - oy) * k))


def skew_x(contours, k, oy=CAP):
    """Shear horizontally around the line y = oy (positive k leans right)."""
    return map_pts(contours, lambda p: (p[0] + (oy - p[1]) * k, p[1]))


def rotate(contours, deg, ox, oy):
    a = math.radians(deg)
    ca, sa = math.cos(a), math.sin(a)
    return map_pts(contours, lambda p: (ox + (p[0] - ox) * ca - (p[1] - oy) * sa,
                                        oy + (p[0] - ox) * sa + (p[1] - oy) * ca))


# ── segments ────────────────────────────────────────────────────────────────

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


# ── drips ───────────────────────────────────────────────────────────────────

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


# ── text ────────────────────────────────────────────────────────────────────

def word(text, gap=50.0, x=0.0, mods=None):
    """Glyphs of `text` set side by side, `gap` units between their ink boxes.

    `mods` maps a letter index to a function applied to that glyph (in its own
    coordinates) before it is placed. Returns (per-letter contours, right edge).
    """
    mods = mods or {}
    letters = []
    pen = x
    for i, ch in enumerate(text):
        g = glyph(ch)
        x0, _, x1, _ = bbox(g)
        if i in mods:
            g = mods[i](g)
        letters.append(move(g, pen - x0))
        pen += (x1 - x0) + gap
    return letters, pen - gap


def flat(letters):
    return [con for g in letters for con in g]


# ── shapes ──────────────────────────────────────────────────────────────────

def poly(pts):
    pts = list(pts)
    return [('L', pts[i], pts[(i + 1) % len(pts)]) for i in range(len(pts))]


def rect(x, y, w, h):
    return poly([(x, y), (x + w, y), (x + w, y + h), (x, y + h)])


def circle(cx, cy, r, ccw=False):
    K = 0.5523 * r
    segs = [
        ('C', (cx + r, cy), (cx + r, cy + K), (cx + K, cy + r), (cx, cy + r)),
        ('C', (cx, cy + r), (cx - K, cy + r), (cx - r, cy + K), (cx - r, cy)),
        ('C', (cx - r, cy), (cx - r, cy - K), (cx - K, cy - r), (cx, cy - r)),
        ('C', (cx, cy - r), (cx + K, cy - r), (cx + r, cy - K), (cx + r, cy)),
    ]
    return reverse(segs) if ccw else segs


def signed_area(con):
    pts = []
    for s in con:
        for i in range(8):
            pts.append(seg_point(s, i / 8))
    return 0.5 * sum(pts[i][0] * pts[(i + 1) % len(pts)][1] - pts[(i + 1) % len(pts)][0] * pts[i][1]
                     for i in range(len(pts)))


# ── output ──────────────────────────────────────────────────────────────────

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


def path(contours, fill, extra=''):
    return f'<path fill="{fill}"{extra} d="{d(contours)}"/>'


def svg(w, h, body, title, bg=VOID, size=None):
    """A standalone SVG on the void ground; `size` sets the width/height attributes."""
    sw, sh = size or (w, h)
    bg_el = f'<rect width="{_f(w)}" height="{_f(h)}" fill="{bg}"/>' if bg else ''
    return (f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {_f(w)} {_f(h)}" width="{_f(sw)}" height="{_f(sh)}">'
            f'<title>{title}</title>{bg_el}{body}</svg>\n')


# ── more shapes ─────────────────────────────────────────────────────────────

def chamfer_rect(x, y, w, h, c):
    return poly([(x + c, y), (x + w - c, y), (x + w, y + c), (x + w, y + h - c),
                 (x + w - c, y + h), (x + c, y + h), (x, y + h - c), (x, y + c)])


def round_rect(x, y, w, h, r):
    K = 0.5523 * r
    return [
        ('L', (x + r, y), (x + w - r, y)),
        ('C', (x + w - r, y), (x + w - r + K, y), (x + w, y + r - K), (x + w, y + r)),
        ('L', (x + w, y + r), (x + w, y + h - r)),
        ('C', (x + w, y + h - r), (x + w, y + h - r + K), (x + w - r + K, y + h), (x + w - r, y + h)),
        ('L', (x + w - r, y + h), (x + r, y + h)),
        ('C', (x + r, y + h), (x + r - K, y + h), (x, y + h - r + K), (x, y + h - r)),
        ('L', (x, y + h - r), (x, y + r)),
        ('C', (x, y + r), (x, y + r - K), (x + r - K, y), (x + r, y)),
    ]


def lens(cx, cy, w, h):
    """A vertical slit (two arcs meeting in points top and bottom)."""
    k = 0.62
    top, bot = (cx, cy - h / 2), (cx, cy + h / 2)
    return [
        ('C', top, (cx + w / 2 * 1.33, cy - h / 2 * k), (cx + w / 2 * 1.33, cy + h / 2 * k), bot),
        ('C', bot, (cx - w / 2 * 1.33, cy + h / 2 * k), (cx - w / 2 * 1.33, cy - h / 2 * k), top),
    ]


def smooth(pts, closed=False, tension=1.0):
    """Catmull-Rom through pts, as cubic segments."""
    n = len(pts)
    segs = []
    rng = range(n) if closed else range(n - 1)
    for i in rng:
        p0 = pts[(i - 1) % n] if (closed or i > 0) else pts[i]
        p1 = pts[i]
        p2 = pts[(i + 1) % n]
        p3 = pts[(i + 2) % n] if (closed or i + 2 < n) else p2
        c1 = (p1[0] + (p2[0] - p0[0]) / 6 * tension, p1[1] + (p2[1] - p0[1]) / 6 * tension)
        c2 = (p2[0] - (p3[0] - p1[0]) / 6 * tension, p2[1] - (p3[1] - p1[1]) / 6 * tension)
        segs.append(('C', p1, c1, c2, p2))
    return segs


def clip_def(cid, contours):
    return f'<clipPath id="{cid}"><path d="{d(contours)}"/></clipPath>'


def seg_y_hits(s, y):
    swapped = (s[0],) + tuple((p[1], p[0]) for p in s[1:])
    return seg_x_hits(swapped, y)


def x_extent_at(contours, y):
    """Leftmost and rightmost crossing of the horizontal line at y."""
    xs = [seg_point(s, t)[0] for con in contours for s in con for t in seg_y_hits(s, y)]
    return (min(xs), max(xs)) if xs else None


def fit(contours, box, align='center'):
    """Scale and move contours into box = (x, y, w, h), keeping proportions."""
    x0, y0, x1, y1 = bbox(contours)
    bx, by, bw, bh = box
    k = min(bw / (x1 - x0), bh / (y1 - y0))
    c = scale(move(contours, -x0, -y0), k)
    w, h = (x1 - x0) * k, (y1 - y0) * k
    dx = bx + (bw - w) / 2
    dy = by + (bh - h) / 2 if align == 'center' else by
    return move(c, dx, dy)

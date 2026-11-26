#!/usr/bin/env python3
"""Writes brand/<name>-<n>-wordmark.svg and brand/<name>-<n>-symbol.svg.

Every mark is plain paths on the void ground: no text, no fonts, no images,
no filters. Letterforms are Rubik Mono One outlines (see geom.py); everything
else (drips, slices, tape, key, plate, goo, eyes) is drawn here.

Run with a Python that has fontTools (here Homebrew 3.14) and the brotli CLI on PATH:
    /opt/homebrew/opt/python@3.14/bin/python3.14 -I brand/src/build.py
"""

import sys
from pathlib import Path

sys.path.insert(0, str(Path(__file__).resolve().parent))

from geom import (ACID, ASH, BONE, BRAND, VOID, _f, add_drip, bbox, chamfer_rect,  # noqa: E402
                  clip_def, d, fit, flat, glyph, lens, move, poly, rect, reverse,
                  rotate, round_rect, scale, smooth, svg, word, x_extent_at)

PAD = 150.0


def P(contours, fill, evenodd=False, extra=''):
    rule = ' fill-rule="evenodd"' if evenodd else ''
    return f'<path fill="{fill}"{rule}{extra} d="{d(contours)}"/>'


def frame(layers, bounds, title, pad=PAD, defs=''):
    """Wordmark SVG: the layers moved so their ink sits `pad` units inside the void ground."""
    x0, y0, x1, y1 = bbox(bounds)
    w, h = x1 - x0 + 2 * pad, y1 - y0 + 2 * pad
    body = (f'<defs>{defs}</defs>' if defs else '') + \
        f'<g transform="translate({_f(pad - x0)} {_f(pad - y0)})">{"".join(layers)}</g>'
    return svg(w, h, body, title, size=(round(w / 4), round(h / 4)))


def icon(layers, title, defs=''):
    body = (f'<defs>{defs}</defs>' if defs else '') + ''.join(layers)
    return svg(32, 32, body, title, size=(32, 32))


def write(name, n, kind, text):
    p = BRAND / f'{name}-{n}-{kind}.svg'
    p.write_text(text)
    print('wrote', p.name)


# ── GAUDY 1 · melt ──────────────────────────────────────────────────────────
# The word is its own address (G·A·UDY). Goo leaves the letters where it would
# pool: the low points of the bowls and the flat of the D. Each drip is part
# of its letter's outline.

def gaudy_1():
    mods = {
        0: lambda g: add_drip(g, 470, 175, 108, 180, 60, thin_at=0.4),
        2: lambda g: add_drip(g, 410, 215, 86, 640, 50, lean=-2),
        3: lambda g: add_drip(g, 335, 140, 82, 330, 48),
    }
    letters, _ = word('GAUDY', gap=46, mods=mods)
    c = flat(letters)
    write('gaudy', 1, 'wordmark', frame([P(c, ACID)], c, 'GAUDY, melt'))

    g = add_drip(glyph('G'), 330, 200, 136, 380, 80)
    g = add_drip(g, 600, 135, 124, 170, 70, thin_at=0.4)
    g = fit(g, (5, 2.5, 22, 27.5), align='top')
    write('gaudy', 1, 'symbol', icon([P(g, ACID)], 'GAUDY, melt'))


# ── GAUDY 2 · reel ──────────────────────────────────────────────────────────
# The grinder caught mid-spin: the word cut into bands that slip like a reel.

def _bands(contours, bands, fill, prefix, margin=400):
    x0, _, x1, _ = bbox(contours)
    defs, layers = [], []
    for i, (top, bot, dx) in enumerate(bands):
        cid = f'{prefix}{i}'
        defs.append(clip_def(cid, [rect(x0 - margin, top, x1 - x0 + 2 * margin, bot - top)]))
        layers.append(f'<g clip-path="url(#{cid})">{P(move(contours, dx), fill)}</g>')
    return defs, layers


def gaudy_2():
    letters, _ = word('GAUDY', gap=46)
    c = flat(letters)
    bands = [(-40, 226, 0), (250, 462, 58), (486, 740, -22)]
    defs, layers = _bands(c, bands, ACID, 'r')
    x0, y0, x1, y1 = bbox(c)
    bounds = [rect(x0 - 22, y0, x1 - x0 + 58 + 22, y1 - y0)]
    write('gaudy', 2, 'wordmark', frame(layers, bounds, 'GAUDY, reel', defs=''.join(defs)))

    g = fit(glyph('G'), (5.5, 4.5, 21, 23))
    bands = [(2, 15.6, -2.0), (17.4, 30, 1.2)]
    defs, layers = _bands(g, bands, ACID, 's', margin=8)
    write('gaudy', 2, 'symbol', icon(layers, 'GAUDY, reel', defs=''.join(defs)))


# ── DIBS 1 · tape ───────────────────────────────────────────────────────────
# Pause the feed and it freezes behind hazard tape; DIBS is the label on it.

def _zigzag(x, top, bot, amp, teeth, side, seed=7):
    """Torn edge points from top to bottom; side = -1 tears to the left.

    Teeth vary in depth and pitch (seeded, so the build is repeatable).
    """
    import random
    rnd = random.Random(seed)
    w = [rnd.uniform(0.6, 1.4) for _ in range(teeth)]
    ys = [top]
    for wi in w:
        ys.append(ys[-1] + wi)
    ys = [top + (y - top) * (bot - top) / (ys[-1] - top) for y in ys]
    pts = []
    for i, y in enumerate(ys):
        depth = 0 if i % 2 == 0 else amp * rnd.uniform(0.45, 1.0)
        pts.append((x + side * depth, y))
    return pts


def _stripes(x0, x1, top, bot, width, period):
    out = []
    hgt = bot - top
    sx = x0 - hgt
    while sx < x1 + hgt:
        out.append(poly([(sx, top), (sx + width, top), (sx + width - hgt, bot), (sx - hgt, bot)]))
        sx += period
    return out


def dibs_1():
    letters, right = word('DIBS', gap=40)
    c = flat(letters)
    top, bot = -190, 890
    px0, px1 = -200, right + 200                # the label patch
    xl, xr = px0 - 860, px1 + 860               # torn ends of the tape
    zl = _zigzag(xl, top, bot, 70, 13, -1, seed=3)
    zr = _zigzag(xr, top, bot, 70, 11, 1, seed=11)
    tape = poly([(xl, top), (xr, top)] + zr[1:-1] + [(xr, bot), (xl, bot)] + list(reversed(zl))[1:-1])
    # The stripes are clipped exactly only at the label; on the outer sides they run
    # past the tape over the void, so no acid hairline is left along its edges.
    m = 300
    left = poly([(xl - m, top - m), (px0, top - m), (px0, bot + m), (xl - m, bot + m)])
    right_ = poly([(px1, top - m), (xr + m, top - m), (xr + m, bot + m), (px1, bot + m)])
    stripes = (_stripes(xl - m, px0, top - 150, bot + 150, 150, 300)
               + _stripes(px1, xr + m, top - 150, bot + 150, 150, 300))

    cx, cy = (xl + xr) / 2, (top + bot) / 2
    rot = lambda cs: rotate(cs, -4, cx, cy)  # noqa: E731
    tape, c, clip, stripes = rot([tape]), rot(c), rot([left, right_]), rot(stripes)
    layers = [P(tape, ACID), f'<g clip-path="url(#t)">{P(stripes, VOID)}</g>', P(c, VOID)]
    write('dibs', 1, 'wordmark', frame(layers, tape, 'DIBS, tape', defs=clip_def('t', clip)))

    # symbol: the label patch with a strip of tape under it
    D = fit(glyph('D'), (8, 4.5, 16, 15.5))
    band = [rect(0, 23, 32, 9)]
    st = _stripes(-2, 34, 23, 32, 2.9, 5.8)
    layers = [P([rect(0, 0, 32, 32)], ACID), P(D, VOID), f'<g clip-path="url(#b)">{P(st, VOID)}</g>']
    write('dibs', 1, 'symbol', icon(layers, 'DIBS, tape', defs=clip_def('b', band)))


# ── DIBS 2 · key ────────────────────────────────────────────────────────────
# The I is a key: the account you grab runs on your key and only yours.

def key(kx, ky=0.0, bow=320, bow_h=300, shaft=110, length=700, bit=130, notch=(525, 580, 65),
        hole=(120, 110), c=46, c2=40):
    """The key outline plus the hole in its bow (fill with evenodd)."""
    sl = kx + (bow - shaft) / 2
    sr = sl + shaft
    bt = ky + length - 250                      # top of the bit
    n0, n1, nd = notch
    pts = [(kx + c, ky), (kx + bow - c, ky), (kx + bow, ky + c), (kx + bow, ky + bow_h),
           (sr, ky + bow_h), (sr, bt), (sr + bit, bt), (sr + bit, ky + n0), (sr + bit - nd, ky + n0),
           (sr + bit - nd, ky + n1), (sr + bit, ky + n1), (sr + bit, ky + length - c2),
           (sr + bit - c2, ky + length), (sl, ky + length), (sl, ky + bow_h), (kx, ky + bow_h),
           (kx, ky + c)]
    hw, hh = hole
    hx, hy = kx + (bow - hw) / 2, ky + (bow_h - hh) / 2
    return [poly(pts), reverse(rect(hx, hy, hw, hh))]


def dibs_2():
    D, _ = word('D')
    dx = bbox(flat(D))[2] + 70
    k = key(dx)
    kx1 = bbox(k)[2] + 70
    BS, _ = word('BS', gap=40, x=kx1)
    bone = flat(D) + flat(BS)
    layers = [P(bone, BONE), P(k, ACID, evenodd=True)]
    write('dibs', 2, 'wordmark', frame(layers, bone + k, 'DIBS, key'))

    k = key(0, bow=360, bow_h=330, shaft=130, length=760, bit=150, notch=(560, 640, 80),
            hole=(140, 130), c=56, c2=50)
    k = rotate(k, 45, 180, 380)
    k = fit(k, (3, 3, 26, 26))
    write('dibs', 2, 'symbol', icon([P(k, ACID, evenodd=True)], 'DIBS, key'))


# ── ADDY 1 · cursor ─────────────────────────────────────────────────────────
# Set like a row of the feed: the fixed G in ash, the word lit, and the
# grinder's cursor still running after it.

def addy_1():
    letters, right = word('GADDY', gap=46)
    g, rest = letters[0], flat(letters[1:])
    cur = [rect(right + 70, 590, 470, 110)]
    layers = [P(g, ASH), P(rest, ACID), P(cur, ACID)]
    write('addy', 1, 'wordmark', frame(layers, flat(letters) + cur, 'ADDY, cursor'))

    A = fit(glyph('A'), (5.5, 3.5, 21, 18.5))
    layers = [P(A, ACID), P([rect(5.5, 24.5, 21, 4)], ACID)]
    write('addy', 1, 'symbol', icon(layers, 'ADDY, cursor'))


# ── ADDY 2 · plate ──────────────────────────────────────────────────────────
# A vanity plate for a wallet: the address is the plate number.

def addy_2():
    k = 1.28
    letters, right = word('ADDY', gap=40)
    c = scale(flat(letters), k)
    W, H = right * k + 2 * 330, 2160
    plate = [chamfer_rect(0, 0, W, H, 150)]
    ring = [chamfer_rect(80, 80, W - 160, H - 160, 110), reverse(chamfer_rect(124, 124, W - 248, H - 248, 92))]
    slots = [round_rect(W * 0.2 - 130, 210, 260, 86, 43), round_rect(W * 0.8 - 130, 210, 260, 86, 43)]
    small, sr = word('VANITY', gap=60)
    small = move(scale(flat(small), 0.2), W / 2 - sr * 0.2 / 2, 205)
    c = move(c, 330, (H - 700 * k) / 2 + 95)
    layers = [P(plate, ACID), P(ring, VOID, evenodd=True), P(slots, VOID), P(small, VOID), P(c, VOID)]
    write('addy', 2, 'wordmark', frame(layers, plate, 'ADDY, plate'))

    plate = [chamfer_rect(1, 5.5, 30, 21, 2.6)]
    slots = [round_rect(5, 8, 4.6, 1.9, 0.95), round_rect(22.4, 8, 4.6, 1.9, 0.95)]
    A = fit(glyph('A'), (10, 11.2, 12, 12.4))
    layers = [P(plate, ACID), P(slots, VOID), P(A, VOID)]
    write('addy', 2, 'symbol', icon(layers, 'ADDY, plate'))


# ── OOZE 1 · sink ───────────────────────────────────────────────────────────
# Bone letters sinking into acid goo; the goo climbs their sides and runs off.

def _goo(letters, yw, yb, reach, climb, mw, drips=()):
    """Goo pooled around the feet of the letters, as (back, front) layers.

    `back` sits behind the letters: the surface at yw climbs `climb` up each
    letter's sides over a run of `mw` and bridges the narrow gaps between them.
    `front` is the pool itself, in front of the letters from yw down to yb,
    with rounded ends and drips. Both are acid, so they read as one body.
    """
    xs = [x_extent_at(g, yw - climb) for g in letters]
    L, R = xs[0][0] - reach, xs[-1][1] + reach
    e = min((yb - yw) * 0.75, reach * 0.4)         # how far the rounded ends bulge
    dip = yw + 0.3 * (yb - yw)                     # the back layer tucks under the pool here
    tuck = mw * 0.045                              # how far the back layer runs behind a letter
    x_in = min(L + 1.6 * e, xs[0][0] - mw)        # where the back layer starts and ends,
    x_out = max(R - 1.6 * e, xs[-1][1] + mw)      # well inside the pool's rounded ends
    segs = []
    cur = (x_in, dip)

    def c(p1, p2, p3):
        nonlocal cur
        segs.append(('C', cur, p1, p2, p3))
        cur = p3

    def line(p):
        nonlocal cur
        segs.append(('L', cur, p))
        cur = p

    def rise(x):                                   # flat surface climbing a left side at x
        line((x - mw, yw))
        c((x - mw * 0.4, yw), (x - tuck * 0.4, yw - climb * 0.5), (x + tuck, yw - climb))

    def fall(x):                                   # a right side at x back down to the flat
        c((x + tuck * 0.4, yw - climb * 0.5), (x + mw * 0.4, yw), (x + mw, yw))

    line((x_in, yw))
    for i, (a, b) in enumerate(xs):
        if i == 0:
            rise(a)
        line((b - tuck, yw - climb))               # hidden behind the letter
        if i + 1 < len(xs):
            a2 = xs[i + 1][0]
            gap = a2 - b
            if gap < 2 * mw:                       # a narrow gap: the goo bridges it
                sag = min(climb * 0.35, gap * 0.12)
                line((b, yw - climb))
                c((b + gap * 0.3, yw - climb + sag), (a2 - gap * 0.3, yw - climb + sag), (a2, yw - climb))
                line((a2 + tuck, yw - climb))
            else:
                line((b, yw - climb))
                fall(b)
                rise(a2)
        else:
            line((b, yw - climb))
            fall(b)
    line((x_out, yw))
    line((x_out, dip))
    back = [segs]

    front = [[
        ('L', (L + e, yw), (R - e, yw)),
        ('C', (R - e, yw), (R - e * 0.2, yw), (R, yw + (yb - yw) * 0.25), (R, (yw + yb) / 2)),
        ('C', (R, (yw + yb) / 2), (R, yb - (yb - yw) * 0.2), (R - e * 0.3, yb), (R - e, yb)),
        ('L', (R - e, yb), (L + e, yb)),
        ('C', (L + e, yb), (L + e * 0.3, yb), (L, yb - (yb - yw) * 0.2), (L, (yw + yb) / 2)),
        ('C', (L, (yw + yb) / 2), (L, yw + (yb - yw) * 0.25), (L + e * 0.2, yw), (L + e, yw)),
    ]]
    for dr in drips:
        front = add_drip(front, *dr)
    return back, front


def ooze_1():
    letters, _ = word('OOZE', gap=44)
    o0 = bbox(letters[0])
    z = bbox(letters[2])
    back, front = _goo(letters, 640, 790, 340, climb=120, mw=180,
                       drips=[((o0[0] + o0[2]) / 2 + 30, 200, 92, 440, 52),
                              ((z[0] + z[2]) / 2 + 80, 160, 100, 210, 56, 0, 0.4)])
    layers = [P(back, ACID), P(flat(letters), BONE), P(front, ACID)]
    write('ooze', 1, 'wordmark', frame(layers, flat(letters) + front, 'OOZE, sink'))

    # the symbol: an O going under, the goo running off every edge of the tile
    O = fit(glyph('O'), (6, 3, 20, 22))
    back, front = _goo([O], 18, 36, 14, climb=3.2, mw=3.6)
    layers = [P(back, ACID), P(O, BONE), P(front, ACID)]
    write('ooze', 1, 'symbol', icon(layers, 'OOZE, sink'))


# ── OOZE 2 · eyes ───────────────────────────────────────────────────────────
# The double O looks back at you: two slit-pupilled eyes, eyeing the next drop.

def _eye(o, shift):
    outer, counter = sorted(o, key=lambda con: bbox([con])[2] - bbox([con])[0], reverse=True)
    cx0, cy0, cx1, cy1 = bbox([counter])
    cx, cy = (cx0 + cx1) / 2, (cy0 + cy1) / 2
    white = scale([reverse(counter)], 1.12, cx, cy)
    pupil = [lens(cx + shift, cy + 18, 78, (cy1 - cy0) * 0.74)]
    return white, pupil


def ooze_2():
    letters, _ = word('OOZE', gap=44)
    whites, pupils = [], []
    for i in (0, 1):
        w, p = _eye(letters[i], 46)
        whites += w
        pupils += p
    c = flat(letters)
    layers = [P(whites, BONE), P(c, ACID), P(pupils, VOID)]
    write('ooze', 2, 'wordmark', frame(layers, c, 'OOZE, eyes'))

    ring = [round_rect(3, 3.5, 26, 25, 10.5), reverse(round_rect(10, 9, 12, 14, 5))]
    white = [round_rect(9.4, 8.4, 13.2, 15.2, 5.6)]
    pupil = [lens(17.6, 16.4, 4.6, 10.6)]
    layers = [P(white, BONE), P(ring, ACID, evenodd=True), P(pupil, VOID)]
    write('ooze', 2, 'symbol', icon(layers, 'OOZE, eyes'))


CONCEPTS = [gaudy_1, gaudy_2, dibs_1, dibs_2, addy_1, addy_2, ooze_1, ooze_2]

if __name__ == '__main__':
    for fn in CONCEPTS:
        fn()

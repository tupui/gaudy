"""The Bottom Feeders' kit: what the anglerfish carries, wears and bears.

    05-gear    behind everything, the spines included: it shows only left of
               the head, in the top-left corner and in a wedge right of the
               jaw; never on an edge, never down to the bottom
    20-outfit  the bust, on feeder_rig.B so the neck and head sit on every
               one; the only layer on the bottom edge; flat opaque cloth
               under the word's patch
    64-marks   over the head and the eyes: what the deep or a hook left;
               clear of the near eye, the lure's stalk and the patch

Drawn in feeders.py's unscaled 1000 frame with ink.py's brush. Nothing here
is filled with a skin colour, so every option sits on all five skins and on
the green of Molten. Marks lie under the head's pour (a mask of it, as
grit.under_acid does for the ibex), so the acid runs over them level by
level; at Molten the raised ones take goo of their own. Gear takes goo at
Molten where the pour would reach it. Outfits keep their colour.
"""
import math
import random

import numpy as np

import hut_rig as R  # first: it puts tools/ on the path
import feeder_rig as F
from ink import INK, curve, d, ell, lighten, shape, stroke

STEEL, STEEL_LO, STEEL_HI = '#aeb6bf', '#6f7883', '#eef3f7'
WOOD, WOOD_LO = '#8a5a34', '#5e3a1e'
RUST, RUST_LO, RUST_HI = '#84472a', '#55301c', '#c0662e'
ROPE, ROPE_LO = '#e8dcc0', '#b8a888'
BLOOD, BLOOD_LO = '#b3121b', '#6e0a10'
SCAR, WOUND = '#e9a7a0', 'rgba(60,8,10,.55)'
MONO = '#dfe6ea'
HIVIS = '#ff5a14'  # hi-vis monofilament, the one line colour of the kit


# ---------------------------------------------------------------- helpers

def coat(c, top, thick, drips, seed=0, drops=(), w=10):
    F.coat(c, top, thick, drips, seed=seed, drops=drops, w=w)


def corded(c, pts, w, col, edge=6, taper=(0, 0)):
    """A cord, line or hose: ink under, its colour over."""
    stroke(c, pts, w + edge * 2, taper=taper)
    stroke(c, pts, w, col=col, taper=taper)


def limb(c, pts, w0, w1, col, lo, ink_w=13, suckers=None, side=1):
    """A tapering tentacle along pts, w0 wide at its root to w1 at its tip,
    shaded on one side; suckers on the other: (colour, centre)."""
    L = curve(pts)
    n = len(L)
    T = np.gradient(L, axis=0)
    T /= np.maximum(1e-6, np.hypot(T[:, 0], T[:, 1]))[:, None]
    N = np.c_[-T[:, 1], T[:, 0]] * side
    t = np.linspace(0, 1, n)
    W = (w0 + (w1 - w0) * t ** .8)[:, None] / 2
    a, b = L + N * W, L - N * W
    tip = [tuple(L[-1] + T[-1] * W[-1, 0] * .9)]
    P = [tuple(p) for p in a] + tip + [tuple(p) for p in b[::-1]]
    sh = [tuple(p) for p in (L - N * W * .25)] + tip + [tuple(p) for p in b[::-1]]
    pts_ = [(x, y, 1) if i in (0, len(P) - 1) else (x, y) for i, (x, y) in enumerate(P)]
    shape(c, pts_, col, [(sh, lo)], ink_w)
    if suckers:
        sc, sc_in = suckers
        step = max(6, n // 22)
        for i in range(step, n - step, step):
            w = W[i, 0]
            if w < 9:
                break
            for k, o in ((0, .55), (1, .55)) if w > 34 else ((0, .5),):
                off = o if k == 0 else -.05
                x, y = L[i] + N[i] * w * off + T[i] * (w * .5 if k else 0)
                q = w * (.3 if k == 0 else .22)
                shape(c, ell(x, y, q, q * .8, math.degrees(math.atan2(T[i][1], T[i][0])), 10), sc, [], max(5, q * .4))
                c.o.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{q * .4:.1f}" fill="{sc_in}"/>')
    return L, W, N


def under_acid(c, level, draw):
    """draw(c) masked by the head's pour at `level` on every skin, so the goo
    runs over the mark (grit.under_acid, for the anglerfish's head). From
    level 3 the pour covers so much of the head that a mask would bury the
    mark, so it is drawn whole, in its own colours, and takes goo of its own
    instead."""
    if level == 0 or level >= 3:
        draw(c)
        return
    t = R.Rig(0)
    t.n = 9000  # its clip ids must not meet this layer's own
    for i, sk in enumerate(F.SKINS):
        F._acid(t, dict(sk, i=i), level)
    m, f = f'kacid{level}', f'kacidk{level}'
    box = 'x="-1000" y="-1000" width="3000" height="3000"'
    c.defs.append(f'<filter id="{f}" filterUnits="userSpaceOnUse" {box}><feMorphology operator="dilate" radius="3"/>'
                  '<feColorMatrix type="matrix" values="0 0 0 0 0  0 0 0 0 0  0 0 0 0 0  0 0 0 1 0"/></filter>'
                  f'<mask id="{m}" maskUnits="userSpaceOnUse" {box}><rect {box} fill="#fff"/>'
                  f'<g filter="url(#{f})">{"".join(t.defs)}{"".join(t.o)}</g></mask>')
    c.o.append(f'<g mask="url(#{m})">')
    draw(c)
    c.o.append('</g>')


# ================================================================ 05-gear
#
# Behind the spines (10), the bust (20) and the head (60). Visible: left of
# the head (x -45..185), the top-left corner (y down to -95), and right of
# the jaw (x 900..1045, y 600..980). Every lower end tucks inside F.B.

def scuba_tank(c, level):
    """A brushed-steel dive tank upright behind the left shoulder, a pale
    band round it, its harness strap over the shoulder; on the valve the
    regulator's first stage, one hose back behind the head to the mouth, the
    spare's mouthpiece dangling down the tank's side."""
    st, st_lo, st_hi = '#8f9aa5', '#5f6a75', '#d6dde3'
    hose = '#1c1a20'
    # the regulator's hose: off the first stage, in behind the head and the
    # bust, and up again off the right shoulder to the second stage, held
    # out beside the jaw, clear of the teeth
    corded(c, [(146, 262), (196, 240), (240, 300)], 18, hose, edge=5)
    corded(c, [(880, 930), (960, 890), (1004, 820), (998, 770)], 20, hose, edge=6)
    # the body, leaning a little out
    ax, ay, bx, by = 74, 380, 122, 930
    r = 64
    ux, uy = (bx - ax), (by - ay)
    n = math.hypot(ux, uy)
    ux, uy = ux / n, uy / n
    nx, ny = -uy, ux

    def at(s, k):
        return (ax + ux * s + nx * r * k, ay + uy * s + ny * r * k)
    body = [at(60, -1), at(10, -.86), at(-34, -.5), at(-50, 0), at(-34, .5), at(10, .86), at(60, 1), at(n, 1, ), at(n + 30, .5),
            at(n + 36, 0), at(n + 30, -.5), at(n, -1)]
    body = [(x, y, 1) if i in (6, 0) else (x, y) for i, (x, y) in enumerate(body)]
    shade = [at(60, .45), at(10, .5), at(-30, .3), at(-30, 1.2), at(n + 40, 1.2), at(n + 34, .3), at(n, .45)]

    def tex():
        # brushed: long streaks down the metal
        for k, col in ((-.75, st_hi), (-.55, st_hi), (-.2, '#a7b1bb'), (.75, '#4c5660')):
            stroke(c, [at(140, k), at(320, k), at(500, k)], 9 if col == st_hi else 7, col=col, taper=(1, 1))
        # the pale band, wrapping round, with a dark stencil on it
        band = [at(70, -1.1), at(64, 0), at(70, 1.1), at(130, 1.1), at(124, 0), at(130, -1.1)]
        c.o.append(f'<path d="{d(curve(band, True))}" fill="#efe6d2"/>')
        stroke(c, [at(70, -.95), at(64, 0), at(70, .95)], 8, taper=(0, 0))
        stroke(c, [at(130, -.95), at(124, 0), at(130, .95)], 8, taper=(0, 0))
        stroke(c, [at(97, -.5), at(94, .1)], 9, col='#3a5a8a', taper=(0, 0))
        # a dent
        c.o.append(f'<path d="{d(curve(ell(*at(400, .25), 18, 11, 10, 9), True))}" fill="{st_lo}"/>')
    shape(c, body, st, [(shade, st_lo)], 13, extra=tex)
    # the harness: the cam band round it, and the shoulder strap off it,
    # across the tank and in over the shoulder, its quick-release buckle
    corded(c, [at(250, -1.15), at(256, 0), at(250, 1.2)], 22, '#2b2a33', edge=5)
    P = [(6, 800), (90, 690), (170, 600), (240, 540)]
    stroke(c, P, 56, taper=(0, 0))
    stroke(c, P, 40, col='#2b2a33', taper=(0, 0))
    stroke(c, [(x - 4, y - 14) for x, y in P[:3]], 6, col='#55535f', taper=(1, 1))
    stroke(c, [(x + 4, y + 14) for x, y in P[:3]], 6, col='#55535f', taper=(1, 1))
    x, y = 96, 684
    shape(c, [(x - 30, y - 6, 1), (x + 4, y - 34, 1), (x + 30, y + 2, 1), (x - 4, y + 30, 1)], '#e9b62a', [([(x + 4, y - 34), (x + 30, y + 2), (x + 8, y)], '#b08414')], 9)
    stroke(c, [(x - 10, y - 2), (x + 8, y - 18)], 6, col='#6a4e10', taper=(0, 0))
    # the valve: neck, block, hand wheel
    shape(c, [(60, 322, 1), (92, 322, 1), (94, 286, 1), (58, 286, 1)], STEEL, [([(78, 322), (94, 322), (94, 286), (80, 286)], STEEL_LO)], 9)
    shape(c, [(46, 300, 1), (110, 296, 1), (112, 256, 1), (44, 260, 1)], STEEL, [([(80, 300), (112, 296), (112, 256), (82, 258)], STEEL_LO)], 10)
    stroke(c, [(28, 278), (46, 278)], 12, taper=(0, 0))
    shape(c, ell(18, 278, 15, 24), '#1c1a20', [], 8)
    # the first stage: a fat chrome barrel on the valve, ports round it
    shape(c, [(104, 246, 1), (146, 240, 1), (156, 262), (146, 300, 1), (104, 302, 1)], STEEL_HI,
          [([(126, 244), (146, 240), (156, 262), (146, 300), (128, 300)], STEEL)], 10)
    for y0 in (258, 284):
        shape(c, ell(108, y0, 6, 6), STEEL_LO, [], 5)
    stroke(c, [(56, 270), (90, 266)], 6, col=STEEL_HI)
    # the second stage: a round black body, its yellow purge face, the
    # mouthpiece out to the right and the exhaust tee under it
    mx, my = 970, 726
    shape(c, [(mx - 30, my - 20, 1), (mx - 76, my - 16, 1), (mx - 78, my + 16, 1), (mx - 30, my + 20, 1)], '#3a3742', [], 9)
    stroke(c, [(mx - 70, my - 14), (mx - 72, my + 14)], 7, taper=(0, 0))
    shape(c, [(mx - 30, my + 26), (mx, my + 64, 1), (mx + 30, my + 26)], '#1c1a20', [], 8)
    shape(c, ell(mx, my, 46, 46), '#1c1a20', [], 11)
    shape(c, ell(mx - 4, my - 2, 32, 32), '#e9b62a', [([(mx - 4, my + 30), (mx + 28, my), (mx + 20, my + 24)], '#b08414')], 8)
    for k in (-12, 0, 12):
        stroke(c, [(mx - 4 + k, my - 18), (mx - 4 + k, my + 14)], 6, col='#8a6a12', taper=(0, 0))
    stroke(c, [(mx - 22, my - 16), (mx - 14, my - 24)], 6, col='#fff1b8', taper=(1, 1))
    if level >= 4:
        coat(c, [(14, 410), (30, 352), (74, 330), (124, 336), (150, 380)], 22, [(.2, 120, 22), (.62, 70, 17), (.9, 46, 14)], seed=3,
             drops=[(60, 720, 11)])
        coat(c, [(104, 244), (128, 236), (154, 246)], 10, [(.5, 30, 12)], seed=4)
        coat(c, [(934, 692), (970, 680), (1008, 692)], 10, [(.4, 40, 12)], seed=5)


def harpoon(c, level):
    """A whaler's harpoon over the left shoulder: the shaft out of the bust,
    the barbed iron up in the top-left corner, a coil of line lashed under it."""
    shaft = [(232, 860), (170, 540), (100, 190)]
    stroke(c, shaft, 34, taper=(0, 0))
    stroke(c, shaft, 20, col=WOOD, taper=(0, 0))
    stroke(c, [(200, 650), (166, 470), (134, 340)], 6, col=lighten(WOOD, .35), taper=(1, 1))
    # the iron: a socket, a long shank, a toggling head with one big barb
    sx, sy = 100, 190
    ux, uy = -.2, -1
    n = math.hypot(ux, uy)
    ux, uy = ux / n, uy / n
    nx, ny = -uy, ux

    def p(s, k):
        return (sx + (ux * s + nx * k) * 1.25, sy + (uy * s + ny * k) * 1.25)
    shape(c, [p(-20, -14), p(40, -9), p(40, 9), p(-20, 14)], STEEL_LO, [], 9)
    stroke(c, [p(36, 0), p(120, 0)], 16, taper=(0, 0))
    stroke(c, [p(36, 0), p(120, 0)], 7, col=STEEL, taper=(0, 0))
    head = [p(112, -12) + (1,), p(150, -16), p(214, 0) + (1,), p(150, 16), p(112, 12) + (1,), p(104, 30), p(92, 46) + (1,), p(120, 16),
            p(118, -8)]
    shape(c, head, STEEL, [([p(150, 0), p(214, 0), p(150, 16), p(112, 12), p(92, 46)], STEEL_LO)], 11)
    stroke(c, [p(128, -6), p(180, -2)], 6, col=STEEL_HI)
    # the line: lashed round the shaft, a coil hanging off it
    for k in range(3):
        a, b = p(-30 - k * 16, -20), p(-38 - k * 16, 20)
        corded(c, [a, b], 9, ROPE, edge=4)
    loops = [(-4, 356, 56, 88), (14, 376, 46, 70)]
    for x, y, rx, ry in loops:
        P = ell(x + 40, y, rx, ry, 12, 24)
        stroke(c, P, 40, closed=True)
        stroke(c, P, 24, col=ROPE, closed=True)
        # the lay of the rope, a few twists
        for t in np.linspace(0, 2 * math.pi, 9, endpoint=False):
            px, py = x + 40 + math.cos(t) * rx, y + math.sin(t) * ry
            stroke(c, [(px - 6, py - 6), (px + 6, py + 6)], 5, col='#b8a888', taper=(0, 0))
    corded(c, [p(-60, -12), (70, 270), (52, 288)], 10, ROPE, edge=5)
    corded(c, [(40, 460), (30, 520), (44, 570)], 10, ROPE, edge=5, taper=(0, 1))
    if level >= 4:
        coat(c, [p(150, -16), p(214, 0), p(150, 16)], 10, [(.5, 40, 13)], seed=5)
        coat(c, [(-20, 310), (20, 274), (80, 276), (104, 312)], 16, [(.35, 96, 17), (.8, 50, 13)], seed=6)


def anchor(c, level):
    """A rusted anchor standing behind the left shoulder: the ring and stock
    up in the corner, the arms and flukes by the shoulder, a short chain."""
    # drawn 24 in from the left edge
    c.o.append('<g transform="translate(24 0)">')

    rust = '#9c5634'

    def rusty(P, w=13, sh=None):
        shape(c, P, rust, [(sh, RUST_LO)] if sh else [], w)
    # the chain first, hanging from the ring behind the shank
    links = [(22, 88, 24, 15, 70), (10, 132, 13, 22, 0), (4, 178, 24, 15, 80), (0, 224, 13, 22, 0), (2, 268, 24, 15, 95)]
    for x, y, rx, ry, a in links:
        P = ell(x, y, rx, ry, a, 16)
        stroke(c, P, 18, closed=True)
        stroke(c, P, 8, col='#59606a', closed=True)
    # the shank, the crown, the arms with their flukes
    shape(c, [(56, 64, 1), (86, 66, 1), (128, 640, 1), (94, 646, 1)], rust, [([(76, 66), (86, 66), (128, 640), (112, 642)], RUST_LO)], 13)
    arms = [(-28, 520, 1), (-6, 560), (40, 640), (110, 676), (180, 632), (214, 560), (232, 512, 1), (196, 548), (164, 604), (112, 628),
            (54, 604), (16, 556)]
    rusty(arms, 13, [(110, 676), (180, 632), (214, 560), (232, 512), (196, 548), (164, 604), (112, 640)])
    for (tx, ty), (fx, fy), s in (((-28, 520), (-6, 600), -1), ((232, 512), (214, 592), 1)):
        # the flukes: spades on the arms' ends
        fl = [(tx, ty, 1), (tx + s * 30, ty + 40), (fx + s * 22, fy + 6), (fx - s * 10, fy - 26, 1), (tx - s * 6, ty + 24)]
        rusty(fl, 11)
    shape(c, ell(110, 650, 24, 20), rust, [], 11)
    # the stock: a bar through the shank under the ring, balled ends
    stock = [(-22, 150, 1), (152, 128, 1), (154, 152, 1), (-20, 174, 1)]
    rusty(stock, 12, [(-22, 164), (154, 142), (154, 152), (-20, 174)])
    for x, y in ((-26, 162), (158, 140)):
        shape(c, ell(x, y, 16, 18), rust, [], 10)
    # the ring
    P = ell(66, 40, 34, 30, 0, 18)
    stroke(c, P, 26, closed=True)
    stroke(c, P, 12, col=rust, closed=True)
    # a rim light down the lit side, so it holds on a dark ground
    for P in ([(66, 90), (84, 340), (100, 600)], [(-14, 540), (20, 600), (60, 640), (100, 660)], [(-12, 156), (60, 146), (140, 134)],
              [(-24, 528), (-16, 570)]):
        stroke(c, P, 8, col='#f0a066', taper=(1, 1))
    # rust streaks and pitting, in the rust's own light
    for P in ([(70, 200), (82, 320)], [(94, 380), (104, 480)], [(20, 140), (60, 136)], [(150, 610), (190, 570)], [(-4, 544), (26, 600)]):
        stroke(c, P, 7, col=RUST_HI)
    for x, y in ((82, 260), (96, 420), (108, 560), (60, 600)):
        c.o.append(f'<circle cx="{x}" cy="{y}" r="5" fill="{RUST_LO}"/>')
    if level >= 4:
        coat(c, [(-40, 150), (0, 140), (60, 132), (120, 126), (170, 130)], 14, [(.3, 70, 15), (.72, 110, 17)], seed=7)
        coat(c, [(36, 18), (66, 6), (98, 18)], 10, [(.4, 36, 12)], seed=8)
    c.o.append('</g>')


def net(c, level):
    """A bundled fishing net slung behind the left shoulder, bulging out past
    it, cork floats hanging down its edge, a small fish caught in the mesh."""
    tw, tw_lo, tw_hi = '#3f5a57', '#2a3d3b', '#9cc4bb'
    bag = [(170, 320), (120, 300), (54, 330), (6, 410), (-20, 520), (-14, 640), (20, 760), (90, 850), (180, 880), (240, 820), (220, 600)]

    def mesh():
        rr = random.Random(11)
        for k in range(-12, 16):
            x0 = -120 + k * 46
            stroke(c, [(x0, 280), (x0 + 180, 560 + rr.uniform(-8, 8)), (x0 + 360, 900)], 7, col=tw_hi, taper=(0, 0), rough=1.6)
            stroke(c, [(x0 + 380, 280), (x0 + 200, 560 + rr.uniform(-8, 8)), (x0 + 20, 900)], 7, col=tw_hi, taper=(0, 0), rough=1.6)
        # the folds of the bundle
        for P in ([(30, 420), (70, 560), (60, 700)], [(120, 360), (150, 520), (130, 760)]):
            c.o.append(f'<path d="{d(np.vstack([curve(P) + (-14, 0), (curve(P) + (14, 0))[::-1]]))}" fill="{INK}" opacity=".35"/>')
    shape(c, bag, tw, [([(200, 330), (240, 600), (230, 820), (170, 880), (150, 600)], tw_lo)], 13, extra=mesh)
    # the float line round its top and down the left, the corks on it
    corded(c, [(176, 316), (110, 296), (40, 334), (-2, 420), (-22, 530)], 9, ROPE, edge=5)
    for x, y, a in ((132, 300, -10), (60, 322, -30), (8, 392, -60), (-16, 486, -80)):
        shape(c, ell(x, y, 26, 17, a, 12), '#e8823a', [([(x, y + 4), (x + 30, y), (x + 20, y + 20), (x - 20, y + 20)], '#b85a1e')], 9)
        stroke(c, [(x - 10, y - 8), (x + 2, y - 10)], 6, col='#ffc08a')
    # a loose corner hanging down the edge, two floats on it
    corded(c, [(-14, 640), (-30, 700), (-24, 760)], 7, tw_hi, edge=4)
    for x, y in ((-26, 712), (-20, 776)):
        shape(c, ell(x, y, 15, 22), '#e8823a', [], 8)
    # the fish, caught head first, its tail out of the mesh
    fx, fy = 70, 560
    shape(c, [(fx - 60, fy + 10), (fx - 20, fy - 22), (fx + 40, fy - 18), (fx + 70, fy, 1), (fx + 40, fy + 22), (fx - 20, fy + 26)], '#c9d3dc',
          [([(fx - 60, fy + 12), (fx + 70, fy + 2), (fx + 40, fy + 26), (fx - 20, fy + 30)], '#8fa0ae')], 10)
    shape(c, [(fx + 62, fy, 1), (fx + 104, fy - 30, 1), (fx + 94, fy, 1), (fx + 106, fy + 30, 1)], '#c9d3dc', [], 10)
    shape(c, ell(fx - 34, fy - 2, 8, 8), '#f4f6f8', [], 6)
    c.o.append(f'<circle cx="{fx - 33}" cy="{fy - 2}" r="4" fill="{INK}"/>')
    for x0 in (fx - 10, fx + 30):
        stroke(c, [(x0 - 20, fy - 34), (x0 + 20, fy + 34)], 7, col=tw_hi, taper=(0, 0))
    if level >= 4:
        coat(c, [(-10, 430), (30, 350), (100, 310), (170, 318), (210, 360)], 22, [(.15, 140, 22), (.5, 90, 18), (.85, 60, 15)], seed=9)


def kraken_arm(c, level):
    """A giant tentacle curling up from behind the left shoulder, its tip
    coiled in the top-left corner; a smaller one rises right of the jaw."""
    col, lo, sk, sk_in = '#a3243a', '#6e1626', '#f0c0b0', '#c98a86'
    limb(c, [(190, 900), (110, 760), (40, 560), (30, 380), (80, 220), (170, 120), (150, 20), (60, -20), (20, 50), (70, 90), (100, 50)],
         124, 16, col, lo, suckers=(sk, sk_in), side=-1)
    # its friend, right of the jaw, out from behind the bust
    limb(c, [(850, 960), (930, 880), (990, 780), (1000, 690), (960, 640), (940, 690)], 70, 14, col, lo, ink_w=12, suckers=(sk, sk_in), side=-1)
    if level >= 4:
        coat(c, [(-10, 60), (20, -10), (80, -30), (150, -10), (190, 60)], 18, [(.2, 90, 17), (.75, 60, 15)], seed=10)
        coat(c, [(920, 690), (950, 640), (990, 640), (1016, 690)], 12, [(.6, 70, 15)], seed=11)


# ================================================================ 20-outfit
#
# Each one on F.B, a collar rising behind the head so the neck never shows
# a gap, and flat cloth over the patch (unscaled x 120..440, y 890..1000).

PATCH_BOX = [(118, 886), (440, 908), (436, 996), (114, 976)]


def bust(c, col, lo, extra=None, w=15):
    """F.B in a colour, its two sides in shade."""
    shape(c, F.B, col, [([(40, 1040), (64, 920), (96, 900), (110, 1040)], lo),
                        ([(760, 780), (920, 880), (930, 1040), (760, 1040), (800, 920)], lo)], w, extra=extra)


def rim(c, col, w=9):
    """A light edge just inside the bust's shoulders, so a dark outfit keeps
    its silhouette on a black ground."""
    stroke(c, [(74, 1040), (86, 930), (118, 860), (166, 812)], w, col=col, taper=(0, 1))
    stroke(c, [(800, 818), (862, 878), (890, 960), (900, 1040)], w, col=col, taper=(1, 0))


def oilskin(c, level):
    """feeders.py's yellow slicker: the high collar turned up with its dark
    corduroy lining showing, toggles down the storm flap, heavy taped seams
    and deep creases, so it holds on a lime ground too."""
    col = '#f2b91d'
    lo = '#b07a0e'
    cord = '#5a3a1c'

    def seams():
        # the storm flap down the right of the chest, clear of the patch
        c.o.append(f'<path d="{d(curve([(560, 900), (640, 896), (660, 1040), (580, 1040)], True))}" fill="{lighten(col, .12)}"/>')
        # shade under the collar, all round
        c.o.append(f'<path d="{d(curve([(100, 860), (300, 900), (540, 930), (760, 880), (880, 900), (880, 960), (540, 966), (300, 940), (100, 920)], True))}" '
                   f'fill="{lo}" opacity=".55"/>')
        # the taped shoulder seams
        for P in ([(70, 960), (120, 880), (190, 830)], [(870, 960), (830, 880), (780, 836)]):
            stroke(c, P, 16, col=lo, taper=(0, 0))
            stroke(c, P, 6, taper=(0, 0))
    bust(c, col, lo, seams)
    stroke(c, [(560, 904), (580, 1036)], 10)
    stroke(c, [(640, 900), (660, 1036)], 10)
    # the collar, turned up: its dark lining inside, the yellow outside
    shape(c, [(186, 760), (206, 670), (254, 630), (330, 700), (470, 780), (640, 786), (740, 742), (790, 800), (680, 846), (500, 852), (330, 820)], cord,
          [], 12)
    shape(c, [(160, 790), (190, 690), (250, 640), (300, 700), (330, 760), (470, 830), (640, 836), (740, 790), (760, 770), (800, 830), (700, 900), (540, 930),
              (340, 900)], col, [([(160, 800), (340, 860), (540, 890), (700, 860), (800, 820), (800, 850), (540, 950), (300, 900)], lo)], 14)
    # the collar's stitched edge
    stroke(c, [(196, 700), (250, 660), (300, 716), (330, 776), (470, 842), (640, 848), (740, 802)], 6, col=lo, taper=(1, 1))
    # toggles on rope loops across the flap
    for y in (952, 1010):
        corded(c, [(540, y - 2), (600, y + 4)], 7, '#1c1a20', edge=3)
        shape(c, [(586, y - 10, 1), (640, y - 4, 1), (638, y + 14, 1), (584, y + 8, 1)], '#2b2622', [], 8)
        stroke(c, [(594, y - 4), (626, y)], 5, col='#5a524a')
    # creases
    stroke(c, [(84, 900), (100, 960), (98, 1030)], 12)
    stroke(c, [(812, 900), (796, 960), (802, 1030)], 12)
    stroke(c, [(700, 940), (740, 1000)], 9)


def wetsuit(c, level):
    """Black neoprene with orange panels and a neck seal: the patch on the
    orange chest panel, the silver zip off-centre right."""
    blk, blk_lo, blk_hi = '#2a2f36', '#181b20', '#4a525c'
    org, org_lo = '#ff6a2a', '#c94a16'

    def panels():
        # the chest panel the patch sits on, from the left side to the zip
        c.o.append(f'<path d="{d(curve([(20, 870, 1), (110, 850), (300, 858), (480, 872), (520, 880, 1), (540, 1050, 1), (20, 1050, 1)], True))}" fill="{org}"/>')
        c.o.append(f'<path d="{d(curve([(20, 1000), (110, 1000), (110, 1050), (20, 1050)], True))}" fill="{org_lo}"/>')
        # the shoulder caps
        c.o.append(f'<path d="{d(curve([(760, 780), (880, 860), (930, 1050), (850, 1050), (790, 900), (720, 820)], True))}" fill="{org}"/>')
        c.o.append(f'<path d="{d(curve([(860, 880), (930, 1050), (880, 1050)], True))}" fill="{org_lo}"/>')
        # the panels' seams, flatlocked
        stroke(c, [(20, 870), (110, 850), (300, 858), (480, 872), (520, 880)], 12, taper=(0, 0))
        stroke(c, [(520, 880), (540, 1050)], 12, taper=(0, 0))
        stroke(c, [(720, 820), (790, 900), (850, 1050)], 12, taper=(0, 0))
        # a rim of light along the black, so it holds on a dark ground
        stroke(c, [(150, 800), (250, 748), (400, 740)], 10, col=blk_hi)
        stroke(c, [(640, 770), (760, 800)], 10, col=blk_hi)
    shape(c, F.B, blk, [([(560, 900), (760, 800), (790, 1050), (560, 1050)], blk_lo)], 15, extra=panels)
    # the zip: a silver track up the black, the pull at its head
    stroke(c, [(610, 1040), (600, 930), (590, 830)], 22, taper=(0, 0))
    stroke(c, [(610, 1040), (600, 930), (590, 830)], 10, col='#c9cfd4', taper=(0, 0))
    for y in range(850, 1040, 18):
        x = 590 + (y - 830) * .095
        stroke(c, [(x - 7, y), (x + 7, y)], 6, taper=(0, 0))
    shape(c, [(578, 840, 1), (604, 838, 1), (608, 880, 1), (582, 884, 1)], '#c9cfd4', [], 8)
    shape(c, [(586, 880, 1), (602, 880, 1), (612, 940, 1), (592, 944, 1)], '#1c1a20', [], 6)
    # the neck seal, a thick roll round the neck
    seal = [(170, 780), (196, 690), (254, 640), (340, 716), (470, 790), (640, 798), (740, 748), (800, 800), (790, 840), (680, 870), (500, 872),
            (330, 846)]
    shape(c, seal, blk, [([(170, 790), (330, 820), (500, 846), (680, 842), (800, 810), (790, 850), (680, 880), (500, 880), (300, 860)], blk_lo)], 14)
    stroke(c, [(200, 760), (330, 800), (500, 830), (680, 826), (780, 800)], 8, col=org)
    stroke(c, [(196, 700), (250, 660)], 8, col=blk_hi)
    rim(c, '#a3afbe', 10)
    stroke(c, [(744, 756), (796, 806)], 9, col='#a3afbe', taper=(1, 1))


def bib_overalls(c, level):
    """Brick-red rubber bib overalls over a grey waffle thermal: wide straps
    over the shoulders, a brass buckle on each."""
    grey, grey_lo = '#8b8f94', '#62666c'
    red, red_lo, red_hi = '#b8402a', '#7f2a1b', '#d86a50'

    def waffle():
        for x in range(40, 940, 22):
            for y in range(700, 1050, 22):
                c.o.append(f'<rect x="{x}" y="{y}" width="10" height="10" fill="{grey_lo}" opacity=".55"/>')
    bust(c, grey, grey_lo, waffle)
    # the thermal's crew neck, round the neck
    shape(c, [(176, 780), (200, 690), (254, 646), (340, 720), (470, 792), (640, 800), (740, 752), (790, 800), (690, 860), (500, 870), (320, 840)],
          grey, [([(176, 790), (330, 826), (500, 850), (690, 844), (790, 810), (690, 870), (500, 880), (320, 850)], grey_lo)], 13)
    stroke(c, [(196, 744), (330, 790), (500, 816), (680, 810), (770, 780)], 7, col=lighten(grey, .2))

    def bib_shade():
        c.o.append(f'<path d="{d(curve([(560, 890), (720, 880), (740, 1050), (580, 1050)], True))}" fill="{red_lo}"/>')
        stroke(c, [(110, 900), (450, 900), (600, 890)], 6, col=red_hi)
        # the pocket, right of the patch
        shape(c, [(470, 930, 1), (590, 924, 1), (596, 1010, 1), (476, 1016, 1)], red, [([(530, 926), (590, 924), (596, 1010), (536, 1014)], red_lo)], 9)
        stroke(c, [(472, 946), (590, 940)], 6, col=red_lo)
    shape(c, [(96, 870, 1), (420, 860), (720, 870, 1), (740, 1050, 1), (84, 1050, 1)], red, [], 14, extra=bib_shade)
    # the straps, up over the shoulders, behind the head
    for P in ([(120, 870), (170, 800), (230, 742)], [(690, 868), (720, 810), (760, 776)]):
        stroke(c, P, 64, taper=(0, 0))
        stroke(c, P, 44, col=red, taper=(0, 0))
        stroke(c, [(x - 10, y) for x, y in P], 8, col=red_hi, taper=(1, 1))
    for x, y in ((128, 856), (694, 856)):
        shape(c, [(x - 30, y - 22, 1), (x + 30, y - 24, 1), (x + 32, y + 22, 1), (x - 28, y + 24, 1)], '#d9a441',
              [([(x, y - 24), (x + 32, y - 24), (x + 32, y + 22), (x, y + 24)], '#a8761f')], 9)
        stroke(c, [(x - 14, y - 6), (x + 16, y - 8)], 9, taper=(0, 0))


def salt_hoodie(c, level):
    """A sun-faded maroon hoodie, the hood down in a roll behind the neck,
    salt crusted along the seams, frayed cords."""
    col, lo, hi = '#7d3340', '#561f2a', '#9a4a58'
    salt = '#e9e4d6'

    def crust():
        # the sun's fade on the shoulders, and tide lines of dried salt
        c.o.append(f'<path d="{d(curve([(140, 800), (250, 744), (330, 760), (220, 840), (120, 880)], True))}" fill="{hi}"/>')
        c.o.append(f'<path d="{d(curve([(700, 780), (800, 810), (880, 900), (820, 900), (740, 830)], True))}" fill="{hi}"/>')
        rr = random.Random(5)
        for x, y, q in ((96, 900, 46), (190, 826, 40), (760, 830, 44), (856, 920, 40), (640, 990, 34)):
            P = [(x + math.cos(t) * q * rr.uniform(.6, 1.2), y + math.sin(t) * q * .6 * rr.uniform(.6, 1.3)) for t in np.linspace(0, 6.28, 9, endpoint=False)]
            c.o.append(f'<path d="{d(curve(P, True))}" fill="{salt}" opacity=".45"/>')
            for _ in range(5):
                c.o.append(f'<circle cx="{x + rr.uniform(-q, q) * .7:.0f}" cy="{y + rr.uniform(-q, q) * .4:.0f}" r="{rr.uniform(3.5, 6):.1f}" fill="{salt}"/>')
    bust(c, col, lo, crust)
    # the hood, down: a thick roll from behind the head round the neck
    hood = [(150, 800), (150, 700), (200, 620), (270, 600), (330, 690), (470, 784), (640, 792), (740, 744), (810, 790), (790, 846), (680, 880),
            (500, 884), (320, 860), (200, 850)]
    shape(c, hood, col, [([(150, 800), (320, 836), (500, 862), (680, 858), (800, 818), (790, 856), (680, 890), (500, 894), (300, 870), (170, 860)], lo),
                         ([(170, 700), (210, 640), (260, 626), (240, 700), (200, 780)], lo)], 14)
    stroke(c, [(176, 790), (180, 700), (226, 640)], 8, col=hi)
    # salt dried in crusts on the hood's roll
    rr = random.Random(8)
    for x, y, q in ((230, 834, 26), (400, 866, 22), (590, 874, 24), (740, 846, 20), (176, 730, 18)):
        P = [(x + math.cos(t) * q * rr.uniform(.6, 1.3), y + math.sin(t) * q * .55 * rr.uniform(.6, 1.3)) for t in np.linspace(0, 6.28, 8, endpoint=False)]
        c.o.append(f'<path d="{d(curve(P, True))}" fill="{salt}" opacity=".6"/>')
        c.o.append(f'<circle cx="{x - q * .3:.0f}" cy="{y:.0f}" r="5" fill="{salt}"/>')
    # the cords, frayed at the ends
    for x0, l in ((520, 112), (610, 96)):
        P = [(x0, 880), (x0 + 6, 920), (x0 - 4, 880 + l)]
        corded(c, P, 10, '#d8cfc0', edge=4)
        x, y = P[-1]
        for dx in (-9, 0, 9):
            stroke(c, [(x, y), (x + dx, y + 20)], 6, col='#d8cfc0')
    for x, y in ((512, 884), (618, 884)):
        shape(c, ell(x, y, 12, 9), '#3a1820', [], 6)


def barnacle_denim(c, level):
    """A faded denim jacket that sank with its owner: a pointed collar,
    stitched seams, barnacles crusted on both shoulders, a sprig of weed."""
    col, lo, hi = '#47648f', '#2f4566', '#6f8db4'
    stitch = '#d9a441'

    def detail():
        c.o.append(f'<path d="{d(curve([(140, 800), (250, 744), (330, 760), (220, 836), (110, 880)], True))}" fill="{hi}"/>')
        # the yoke seams, in tan thread
        for P in ([(30, 880), (150, 820), (240, 800)], [(640, 830), (760, 840), (900, 900)]):
            stroke(c, P, 12, col=lo, taper=(0, 0))
            L = curve(P)
            for j in range(0, len(L) - 6, 10):
                stroke(c, [tuple(L[j]), tuple(L[j + 4])], 6, col=stitch, taper=(0, 0))
        # the right breast pocket, a flap
        shape(c, [(600, 910, 1), (740, 900, 1), (748, 1000, 1), (606, 1008, 1)], col, [([(680, 904), (740, 900), (748, 1000), (686, 1004)], lo)], 9)
        shape(c, [(594, 904, 1), (746, 894, 1), (744, 930), (674, 950, 1), (598, 936)], col, [], 9)
    bust(c, col, lo, detail)
    # the collar, pointed, folded down round the neck
    shape(c, [(170, 790), (196, 690), (254, 644), (340, 720), (470, 796), (560, 812), (500, 880, 1), (380, 860), (230, 850, 1)], col,
          [([(170, 800), (300, 840), (480, 870), (500, 880), (230, 850)], lo)], 13)
    shape(c, [(560, 812), (640, 806), (740, 756), (800, 810), (780, 850, 1), (680, 880), (600, 900, 1)], col,
          [([(600, 900), (680, 880), (780, 850), (800, 840), (700, 900)], lo)], 13)
    for P in ([(200, 760), (330, 818), (460, 850)], [(620, 870), (700, 850), (770, 820)]):
        L = curve(P)
        for j in range(0, len(L) - 6, 10):
            stroke(c, [tuple(L[j]), tuple(L[j + 4])], 6, col=stitch, taper=(0, 0))
    # barnacles on the shoulders, and the weed
    for x, y, q in ((70, 872, 22), (110, 836, 28), (156, 810, 20), (96, 900, 16), (140, 850, 14)):
        barnacle(c, x, y, q)
    for x, y, q in ((780, 812, 24), (828, 840, 30), (870, 880, 20), (800, 860, 15)):
        barnacle(c, x, y, q)
    for P in ([(846, 830), (880, 790), (900, 730), (884, 690)], [(870, 800), (920, 780), (940, 740)]):
        corded(c, P, 14, '#7a5a2a', edge=4, taper=(0, 1))
    for x, y in ((896, 742), (926, 764)):
        shape(c, ell(x, y, 11, 11), '#a07a3a', [], 6)


def glow_mesh(c, level):
    """A black mesh rash guard, its seams glowing magenta and cyan like a
    deep fish's photophore lines."""
    blk, blk_lo, mesh = '#1a1d24', '#101217', '#2e3340'
    mag, cy = '#ff3da0', '#4fe3ff'

    def grid():
        for k in range(-20, 30):
            x0 = -200 + k * 34
            stroke(c, [(x0, 700), (x0 + 360, 1060)], 6, col=mesh, taper=(0, 0), rough=0)
            stroke(c, [(x0 + 360, 700), (x0, 1060)], 6, col=mesh, taper=(0, 0), rough=0)
        # flat under the patch
        c.o.append(f'<path d="{d(curve(PATCH_BOX, True))}" fill="{blk}"/>')

    shape(c, F.B, blk, [], 15, extra=grid)

    def seam(P, col, w=10):
        L = curve(P)
        c.o.append(f'<path d="{d(L, False)}" fill="none" stroke="{col}" stroke-width="{w * 3.2:.0f}" stroke-linecap="round" opacity=".22"/>')
        c.o.append(f'<path d="{d(L, False)}" fill="none" stroke="{col}" stroke-width="{w * 1.9:.0f}" stroke-linecap="round" opacity=".35"/>')
        stroke(c, P, w, col=col, taper=(0, 0))
        stroke(c, P, w * .45, col='#ffffff', taper=(0, 0))

    # a pale piping along each shoulder: the silhouette on black
    rim(c, '#b8c2d4', 10)
    # the raglan seams down from the collar, a cyan line round the chest
    seam([(92, 1000), (150, 870), (250, 770)], mag)
    seam([(860, 1000), (800, 870), (720, 790)], mag)
    seam([(470, 1036), (520, 940), (600, 870), (720, 850), (830, 880)], cy)
    # the neck band
    shape(c, [(176, 780), (200, 690), (254, 646), (340, 720), (470, 792), (640, 800), (740, 752), (790, 800), (690, 860), (500, 870), (320, 840)],
          blk, [([(176, 790), (330, 826), (500, 850), (690, 844), (790, 810), (690, 870), (500, 880), (320, 850)], blk_lo)], 13)
    seam([(190, 770), (330, 816), (500, 842), (680, 836), (782, 806)], cy, 9)
    for x, y in ((300, 820), (560, 846)):
        c.o.append(f'<circle cx="{x}" cy="{y}" r="22" fill="{mag}" opacity=".3"/>')
        shape(c, ell(x, y, 10, 10), mag, [], 6)


def mark_v(c, level):
    """The standard diving dress's brass corselet: a breastplate over the
    canvas suit, the suit's rubber collar clamped round its rim by brails and
    wing-nuts, a maker's plate on the front, and the neck ring the helmet
    would screw onto."""
    brass, brass_lo, brass_hi = '#c98a4a', '#94602c', '#f0c98e'
    canvas, canvas_lo = '#c9b48a', '#9c8862'
    rubber, nut = '#2a2622', '#e9c27a'

    def folds():
        for P in ([(840, 900), (850, 960), (846, 1040)], [(880, 940), (884, 1040)], [(60, 960), (66, 1040)]):
            stroke(c, P, 9, col=canvas_lo)
    bust(c, canvas, canvas_lo, folds)
    # the rubber collar, then the plate on it
    shape(c, [(80, 1040, 1), (88, 920), (140, 822), (250, 762), (400, 750), (640, 774), (740, 806), (812, 900), (820, 1040, 1)], rubber, [], 12)
    plate = [(100, 1040, 1), (106, 924), (154, 836), (250, 782), (400, 770), (640, 792), (724, 822), (790, 906), (796, 1040, 1)]

    def shine():
        c.o.append(f'<path d="{d(curve([(600, 800), (724, 822), (790, 906), (796, 1040), (660, 1040), (690, 900)], True))}" fill="{brass_lo}"/>')
        stroke(c, [(130, 900), (180, 840), (260, 806)], 16, col=brass_hi)
        stroke(c, [(460, 960), (470, 1030)], 10, col=brass_hi)
    shape(c, plate, brass, [], 14, extra=shine)
    # the brails: brass strips clamping the rubber down the shoulders, bolted
    for P in ([(108, 1000), (112, 920), (152, 846), (236, 796)], [(660, 800), (726, 828), (786, 906), (792, 1000)]):
        stroke(c, P, 34, taper=(0, 0))
        stroke(c, P, 20, col=brass_hi, taper=(0, 0))
        L = curve(P)
        for j in range(4, len(L), max(1, len(L) // 4)):
            x, y = L[j]
            shape(c, ell(x, y, 7, 7), brass_lo, [], 5)
    # the wing-nuts, big, on the shoulders
    for x, y in ((186, 846), (754, 860)):
        shape(c, [(x - 36, y - 30, 1), (x - 10, y - 6), (x + 10, y - 6), (x + 36, y - 30, 1), (x + 26, y + 10), (x - 26, y + 10)], nut,
              [([(x, y - 6), (x + 36, y - 30), (x + 26, y + 10), (x, y + 10)], brass)], 9)
        shape(c, ell(x, y + 2, 14, 14), nut, [], 8)
        c.o.append(f'<circle cx="{x}" cy="{y + 2}" r="5" fill="{brass_lo}"/>')
    # the maker's plate, right of the patch
    shape(c, [(540, 920, 1), (680, 912, 1), (684, 976, 1), (544, 984, 1)], brass_hi, [([(612, 916), (680, 912), (684, 976), (616, 980)], brass)], 9)
    for x, y in ((556, 932), (668, 926), (558, 970), (670, 964)):
        c.o.append(f'<circle cx="{x}" cy="{y}" r="5" fill="{brass_lo}"/>')
    stroke(c, [(574, 950), (650, 945)], 7, col=brass_lo, taper=(0, 0))
    # the neck ring, a heavy brass collar the head sits in
    ring = [(170, 780), (196, 690), (256, 646), (340, 716), (470, 786), (640, 794), (740, 748), (796, 792), (770, 830), (680, 850), (500, 856),
            (320, 836)]
    shape(c, ring, brass, [([(170, 790), (320, 816), (500, 838), (680, 832), (796, 800), (770, 836), (680, 860), (500, 866), (300, 846)], brass_lo)], 14)
    stroke(c, [(196, 754), (330, 796), (500, 818), (680, 812), (770, 788)], 9, col=brass_hi)
    # the thread's ridges
    stroke(c, [(186, 740), (198, 690), (240, 656)], 7, col=brass_lo)


# ================================================================ 64-marks
#
# Over the head and the eyes, under the head's pour. Clear of the near
# socket (x 512..700, y 222..410), the stalk's root and the lips.

def barnacle(c, x, y, q):
    """One acorn barnacle, seen from above and a little to the side: a cone
    of plates, its dark opening with the beak's slit."""
    cream, cream_lo = '#e8e0cc', '#b8ad96'
    h = q * .7
    body = [(x - q, y + q * .25), (x - q * .5, y - h), (x + q * .5, y - h), (x + q, y + q * .25), (x + q * .5, y + q * .55), (x - q * .5, y + q * .55)]
    shape(c, body, cream, [([(x + q * .1, y - h), (x + q * .5, y - h), (x + q, y + q * .25), (x + q * .5, y + q * .6), (x + q * .2, y)], cream_lo)],
          max(6, q * .32))
    for dx in (-.5, .15):
        stroke(c, [(x + q * dx * .6, y - h * .8), (x + q * dx * 1.3, y + q * .4)], max(5, q * .16))
    shape(c, ell(x, y - h, q * .5, q * .26), '#3a3530', [], max(5, q * .2))
    stroke(c, [(x - q * .3, y - h), (x + q * .3, y - h)], max(5, q * .14), col='#8a8170', taper=(0, 0))


def barnacles(c, level):
    """A clump of acorn barnacles on the cheek, below and behind the near eye."""
    pts = [(404, 500, 58), (316, 470, 44), (470, 470, 34), (346, 570, 38), (446, 582, 28)]
    under_acid(c, level, lambda c: [barnacle(c, x, y, q) for x, y, q in sorted(pts, key=lambda p: p[1])])
    if level >= 3:
        coat(c, [(300, 410), (350, 396), (420, 420), (470, 440), (500, 494)], 14, [(.3, 60, 15), (.75, 40, 13)], seed=21)


HOOK, HOOK_LO, HOOK_HI = '#c9cfd4', '#7d858e', '#ffffff'


def hooked(c, level):
    """A steel J-hook through the lip at the back corner of the jaw, hung
    over it: the bend over the corner, the barbed point down into the cheek,
    the straight shank down and forward to its eye, and the snapped line,
    hi-vis orange, hanging from the eye onto the chest. Steel with rust spots, never gold;
    the eye is small and in line with the shank, so it never hangs like a
    hoop."""
    cx, cy, r = 430, 632, 44
    A = np.linspace(math.pi, 2 * math.pi, 16)
    bend = [(cx + r * math.cos(a), cy + r * math.sin(a)) for a in A]
    ex, ey = cx + r + 100, 778
    J = [(cx - r + 4, 692), (cx - r, 660)] + bend + [(cx + r + 8, 672), (ex - 18, ey - 14)]

    def draw(c):
        # the line first, so the eye sits on it: knotted at the eye, taut
        # under the jaw and out to the right
        corded(c, [(ex + 6, ey + 4), (620, 830), (650, 880), (632, 920), (672, 944)], 16, HIVIS, edge=7)
        # its snapped end, frayed
        stroke(c, [(672, 944), (700, 940)], 8, col=HIVIS, taper=(0, 1))
        stroke(c, [(672, 944), (694, 962)], 8, col=HIVIS, taper=(0, 1))
        stroke(c, J, 34, taper=(0, 0))
        stroke(c, J, 18, col=HOOK, taper=(0, 0))
        stroke(c, [(x + 3, y + 4) for x, y in bend[9:15]] + [(cx + r + 10, 676), (ex - 22, ey - 12)], 7, col=HOOK_LO, taper=(1, 1))
        # rust spots, and the glint
        for x, y, q in ((cx - r * .9, cy - 16, 8), (cx + r * .3, cy - r * .95, 7), (cx + r + 30, 716, 8)):
            c.o.append(f'<path d="{d(curve(ell(x, y, q, q * .7, 20, 7), True))}" fill="{RUST_HI}"/>')
        stroke(c, [(cx - r * .62, cy - r * .7), (cx - r * .05, cy - r * .98)], 7, col=HOOK_HI, taper=(1, 1))
        stroke(c, [(cx + r + 16, 694), (cx + r + 40, 730)], 6, col=HOOK_HI, taper=(1, 1))
        # the point, and its barb out
        x, y = cx - r + 4, 692
        shape(c, [(x - 13, y - 4, 1), (x + 12, y - 4, 1), (x + 2, y + 42, 1)], HOOK, [([(x + 1, y - 4), (x + 12, y - 4), (x + 2, y + 42)], HOOK_LO)], 9)
        shape(c, [(x - 10, y + 10, 1), (x - 36, y - 14, 1), (x - 12, y - 10, 1)], HOOK, [], 8)
        # blood where it went in at the corner
        c.o.append(f'<path d="{d(curve(ell(cx - r + 8, 652, 11, 8), True))}" fill="{BLOOD}"/>')
        # the eye: a small ring at the shank's end, along it
        P = ell(ex, ey, 17, 12, 38, 14)
        stroke(c, P, 26, closed=True)
        stroke(c, P, 10, col=HOOK, closed=True)
    under_acid(c, level, draw)
    if level >= 3:
        coat(c, [(cx - r, cy - 4), (cx, cy - r - 6), (cx + r, cy - 4)], 10, [(.2, 44, 12), (.8, 30, 11)], seed=22)


def stitches(c, level):
    """A gash over the crown, behind the spines' root, closed with black
    fishing line in a row of bold knotted stitches, the ends left long."""
    G = [(228, 470), (280, 410), (360, 352), (450, 318)]

    def draw(c):
        stroke(c, G, 46, col=WOUND)
        stroke(c, G, 28, col=SCAR)
        stroke(c, G, 10, col='#8a2c34')
        L = curve(G)
        T = np.gradient(L, axis=0)
        T /= np.maximum(1e-6, np.hypot(T[:, 0], T[:, 1]))[:, None]
        n = len(L)
        for j in np.linspace(6, n - 6, 5).astype(int):
            x, y = L[j]
            nx, ny = -T[j][1], T[j][0]
            a, b = (x - nx * 34 - T[j][0] * 8, y - ny * 34 - T[j][1] * 8), (x + nx * 34 + T[j][0] * 8, y + ny * 34 + T[j][1] * 8)
            stroke(c, [a, b], 15, taper=(0, 0))
            # the knot, its two ends sticking out
            kx, ky = b
            shape(c, ell(kx, ky, 10, 10), INK, [], 0)
            stroke(c, [(kx, ky), (kx + nx * 22 + T[j][0] * 14, ky + ny * 22 + T[j][1] * 14)], 9, taper=(0, 1))
            stroke(c, [(kx, ky), (kx + nx * 20 - T[j][0] * 14, ky + ny * 20 - T[j][1] * 14)], 9, taper=(0, 1))
    under_acid(c, level, draw)
    if level >= 3:
        coat(c, [(380, 330), (420, 312), (470, 310)], 12, [(.4, 70, 15)], seed=27)


def bite(c, level):
    """A shark's bite healed over above the gills: one jaw's open C of tooth
    punctures, spaced apart, each a dark wedge in its own rim of pink scar."""
    cx, cy, r = 180, 500, 150

    def draw(c):
        for j in range(6):
            a = -.95 + 1.9 * j / 5
            x, y = cx + r * math.cos(a), cy + r * math.sin(a)
            ux, uy = -math.cos(a), -math.sin(a)
            nx, ny = -uy, ux

            for k, col in ((2.0, SCAR), (1.2, '#2a0a10')):
                tri = [(x - ux * 15 * k + nx * 12 * k, y - uy * 15 * k + ny * 12 * k, 1), (x - ux * 15 * k - nx * 12 * k, y - uy * 15 * k - ny * 12 * k, 1),
                       (x + ux * 20 * k, y + uy * 20 * k, 1)]
                shape(c, tri, col, [], 7 if col == SCAR else 0)
    under_acid(c, level, draw)
    if level >= 3:
        coat(c, [(250, 360), (290, 352), (330, 366)], 10, [(.5, 70, 14)], seed=28)


def float_(c, x, y, tilt=10):
    """A stick float: a slim white body, its red tip up, a thin quill stem
    out of each end."""
    a = math.radians(tilt)
    ux, uy = math.sin(a), -math.cos(a)  # up the float
    nx, ny = -uy, ux

    def at(s, k):
        return (x + ux * s + nx * k, y + uy * s + ny * k)
    stroke(c, [at(-96, 0), at(-130, 0)], 14, taper=(0, 0))
    stroke(c, [at(-96, 0), at(-128, 0)], 6, col='#e9dcc0', taper=(0, 0))
    stroke(c, [at(80, 0), at(118, 0)], 14, taper=(0, 0))
    stroke(c, [at(80, 0), at(116, 0)], 6, col='#e9dcc0', taper=(0, 0))
    body = [at(-100, 0), at(-70, -13), at(10, -19), at(70, -11), at(92, 0), at(70, 11), at(10, 19), at(-70, 13)]

    def tip():
        top = [at(20, -40), at(20, 40), at(120, 40), at(120, -40)]
        c.o.append(f'<path d="{d(curve(top, True))}" fill="#e2302b"/>')
        side = [at(-110, 4), at(120, 4), at(120, 40), at(-110, 40)]
        c.o.append(f'<path d="{d(curve(side, True))}" fill="#000" opacity=".16"/>')
    shape(c, body, '#f6f1e4', [], 9, extra=tip)
    stroke(c, [at(60, -6), at(30, -10)], 5, col='#ffb0a0', taper=(1, 1))
    return at(118, 0)


def tangle(c, level):
    """Hi-vis orange monofilament wound round the underside of the jaw, on
    the head's lower edge, below every mouth's lip and far from the eyes,
    crossing itself where it slipped, and trailing off to a stick float hung
    on the collar."""
    S1 = [(470, 790), (580, 818), (690, 810), (790, 756), (866, 676)]
    S2 = [(520, 830), (620, 806), (720, 790), (820, 744), (880, 690)]
    trail = [(700, 812), (730, 852), (800, 866), (856, 820), (892, 752)]

    def draw(c):
        for P in (S2, S1):
            corded(c, P, 16, HIVIS, edge=7)
        top = float_(c, 900, 862, 8)
        corded(c, trail[:-1] + [top], 12, HIVIS, edge=6)
    under_acid(c, level, draw)
    if level >= 3:
        coat(c, [(600, 806), (660, 812), (720, 800)], 10, [(.5, 40, 12)], seed=23)


def lamprey(c, level):
    """A lamprey latched on the cheek: its round sucker disc ringed with
    teeth pressed to the skin, an eye and a row of gill holes, and a short
    body ending in a free tail fin."""
    col, lo, hi = '#7a6a58', '#4a3d32', '#a08c74'

    def draw(c):
        # the tail fin first, a fan off the body's end
        shape(c, [(318, 528), (250, 520, 1), (272, 572), (262, 626, 1), (330, 566)], hi, [([(300, 560), (272, 572), (262, 626), (330, 566)], col)], 10)
        for P in ([(312, 548), (262, 532)], [(316, 556), (270, 600)]):
            stroke(c, P, 5, col=lo, taper=(1, 1))
        L, W, N = limb(c, [(440, 444), (398, 462), (358, 496), (330, 540)], 66, 34, col, lo, 12)
        n = len(L)
        rr = random.Random(3)
        for i in range(n // 2, n - 4, max(1, n // 8)):
            x, y = L[i] + N[i] * W[i, 0] * rr.uniform(.05, .45)
            c.o.append(f'<path d="{d(curve(ell(x, y, 8, 6, rr.uniform(0, 180), 7), True))}" fill="{hi}"/>')
        # the eye, behind the disc
        k = max(1, n // 8)
        x, y = L[k] + N[k] * W[k, 0] * .3
        shape(c, ell(x, y, 13, 13), '#f0e2b0', [], 7)
        c.o.append(f'<circle cx="{x + 2:.1f}" cy="{y:.1f}" r="6.5" fill="{INK}"/>')
        # seven gill holes in a row behind the eye
        for g in range(7):
            i = int(n * .28) + g * max(1, n // 14)
            gx, gy = L[i] - N[i] * W[i, 0] * .15
            shape(c, ell(gx, gy, 7.5, 7.5), '#d8c8a8', [], 5)
            c.o.append(f'<circle cx="{gx:.1f}" cy="{gy:.1f}" r="3.6" fill="#1c1612"/>')
        # the disc, pressed on the cheek: a ring of teeth round its dark mouth
        dx, dy = 456, 432
        shape(c, ell(dx, dy, 46, 54, 16), '#c98a7a', [([(dx, dy - 54), (dx + 46, dy), (dx, dy + 54), (dx + 16, dy)], '#a06a5e')], 12)
        shape(c, ell(dx, dy, 20, 26, 16), '#2a0e10', [], 0)
        for t in np.linspace(0, 2 * math.pi, 12, endpoint=False):
            tx, ty = dx + math.cos(t) * 32, dy + math.sin(t) * 40
            shape(c, ell(tx, ty, 6, 6), '#f4ead0', [], 0)
    under_acid(c, level, draw)
    if level >= 3:
        coat(c, [(330, 484), (380, 446), (430, 426)], 10, [(.4, 50, 13)], seed=24)


def coral_growth(c, level):
    """Branching coral grown out of the back of the head: a crusted foot on
    the skin and its branches breaking the head's outline, out into the
    water."""
    coral, coral_lo, tip = '#ff6f61', '#c94a40', '#ffb3a7'
    branches = [([(232, 430), (170, 400), (110, 360), (70, 290)], 40, 18),
                ([(150, 388), (110, 420), (60, 430)], 24, 14),
                ([(110, 360), (120, 290), (150, 236)], 24, 14),
                ([(70, 290), (30, 250)], 18, 12),
                ([(70, 290), (60, 214)], 16, 11),
                ([(240, 480), (170, 500), (110, 540), (80, 600)], 32, 15),
                ([(110, 540), (50, 540)], 18, 12),
                ([(170, 500), (150, 450)], 16, 11)]

    def draw(c):
        for P, w0, w1 in branches:
            limb(c, P, w0, w1, coral, coral_lo, 11)
        rr = random.Random(7)
        for P, w0, w1 in branches:
            x, y = P[-1]
            shape(c, ell(x, y, w1 * .8, w1 * .8), tip, [], 7)
            L = curve(P)
            for j in range(4, len(L) - 4, 9):
                px, py = L[j]
                c.o.append(f'<circle cx="{px + rr.uniform(-4, 4):.0f}" cy="{py + rr.uniform(-4, 4):.0f}" r="4" fill="{coral_lo}"/>')
        # the foot, crusted on the back of the head
        shape(c, [(204, 404), (236, 412), (250, 450), (246, 500), (220, 512), (196, 460)], coral_lo, [], 10)
        for x, y in ((222, 436), (230, 474), (214, 494)):
            c.o.append(f'<circle cx="{x}" cy="{y}" r="6" fill="{coral_lo}"/>')
    under_acid(c, level, draw)
    if level >= 3:
        for x, y, s in ((70, 290, 25), (150, 236, 26), (60, 430, 27)):
            coat(c, [(x - 18, y + 4), (x, y - 14), (x + 18, y + 4)], 8, [(.5, 40, 12)], seed=s)


def pearl(c, x, y, q):
    """A nacre pearl grown from the skin: a cup of shade under it, a pink and
    cyan sheen, a white light."""
    c.o.append(f'<path d="{d(curve(ell(x + q * .15, y + q * .55, q * 1.15, q * .6), True))}" fill="{INK}" opacity=".4"/>')

    def sheen():
        # pink over the lower right, a cyan rim at the lower left, the light high
        c.o.append(f'<path d="{d(curve([(x - q * .9, y + q * .1), (x + q * .1, y - q * .1), (x + q * .7, y - q * .6), (x + q * 1.2, y - q * .2), (x + q * 1.2, y + q * 1.2), (x - q, y + q * 1.2)], True))}" fill="#f2b4cc"/>')
        c.o.append(f'<path d="{d(curve([(x - q * 1.1, y - q * .2), (x - q * .7, y + q * .5), (x - q * .1, y + q * .9), (x - q * .2, y + q * 1.2), (x - q * 1.2, y + q * 1.2)], True))}" fill="#9fe3f7"/>')
    shape(c, ell(x, y, q, q, 0, 12), '#f4eee6', [], max(6, q * .3), extra=sheen)
    c.o.append(f'<circle cx="{x - q * .38:.1f}" cy="{y - q * .38:.1f}" r="{max(3.5, q * .22):.1f}" fill="#ffffff"/>')


PEARLS = [(300, 566, 40), (366, 606, 30), (254, 624, 26), (326, 650, 20), (388, 546, 21), (240, 548, 17), (290, 694, 15), (412, 618, 14),
          (346, 520, 12)]


def pearl_crust(c, level):
    """Pearls grown out of the skin over the gills and the lower cheek, big
    and small, crowded like a crust."""
    def draw(c):
        for p in sorted(PEARLS, key=lambda p: p[2]):
            pearl(c, *p)
    under_acid(c, level, draw)
    if level >= 3:
        coat(c, [(266, 534), (300, 524), (334, 534)], 8, [(.5, 50, 12)], seed=25)
        coat(c, [(342, 584), (366, 574), (390, 584)], 8, [(.5, 40, 12)], seed=26)


# ================================================================ the slots

SLOTS = {
    'gear': {'scuba-tank': scuba_tank, 'harpoon': harpoon, 'anchor': anchor, 'net': net, 'kraken-arm': kraken_arm},
    'outfit': {'oilskin': oilskin, 'wetsuit': wetsuit, 'bib-overalls': bib_overalls, 'salt-hoodie': salt_hoodie,
               'barnacle-denim': barnacle_denim, 'glow-mesh': glow_mesh, 'mark-v': mark_v},
    'marks': {'barnacles': barnacles, 'hooked': hooked, 'stitches': stitches, 'bite': bite, 'tangle': tangle, 'lamprey': lamprey,
              'coral-growth': coral_growth, 'pearl-crust': pearl_crust},
}
LEVELS = {'gear': (0, 4), 'outfit': (0,), 'marks': (0, 2, 3)}

# for the crew's toml: weights, and the gates of the grails
WEIGHTS = {
    'gear': {'none': 40, 'scuba-tank': 16, 'net': 14, 'harpoon': 12, 'anchor': 12, 'kraken-arm': 4},
    'outfit': {'oilskin': 16, 'wetsuit': 14, 'bib-overalls': 14, 'salt-hoodie': 13, 'barnacle-denim': 12, 'glow-mesh': 5, 'mark-v': 4},
    'marks': {'none': 50, 'barnacles': 16, 'hooked': 14, 'bite': 12, 'stitches': 12, 'tangle': 10, 'lamprey': 8, 'coral-growth': 5,
              'pearl-crust': 4},
}
NEEDS = {'kraken-arm': {'tier': 2}, 'glow-mesh': {'level': 2}, 'mark-v': {'tier': 2}, 'coral-growth': {'level': 2},
         'pearl-crust': {'tier': 2}}

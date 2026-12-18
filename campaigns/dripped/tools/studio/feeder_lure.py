"""The light and the water: what hangs at the stalk's end (66-lure), what
sits on the crown (70-headwear) and the water round the fish (76-murk), in
feeder_rig's brush.

Lures and hats are drawn in feeders.py's unscaled frame; murk in the final
frame (fit = 1), so its particles can be placed against the edges, the near
eye and the word's patch. Each option draws its body the same way at every
level, then the acid that lands on it: the glows keep their own colour up
to Dripping, turn acid at Soaked and at Molten burn acid with a halo and a
drop falling; a lure with no light keeps its colours and takes goo; a hat
covers the crown's acid where it sits, so it carries the pour that lands on
it, more at each level.
"""
import math
import random

import feeder_rig as F  # first: it puts tools/ on the path
import ink
from ink import ACID, GLOSS, INK, curve, d, ell, lighten, shape, stroke

ACID_GLOW = '#d3fd5b'  # a light that has turned: feeders.py's acid glow
AMBER = '#ffb547'
WARM = '#fff2c8'
CYAN = '#5ee6ff'
GLINT_C, GLINT_M = '#4fe3ff', '#ff3da0'
IRON = '#3a3d45'
STEEL = '#c9cfd4'
GOLD, GOLD_LO = '#d9a441', '#a87a22'
BONE, BONE_LO = '#ece4cf', '#c9bd9c'
GLASS = '#dff4ff'


# ---------------------------------------------------------------- helpers

def rot(P, cx, cy, a):
    """Local points (x, y[, corner]) turned by a degrees and set at (cx, cy)."""
    ca, sa = math.cos(math.radians(a)), math.sin(math.radians(a))
    return [(cx + p[0] * ca - p[1] * sa, cy + p[0] * sa + p[1] * ca) + tuple(p[2:]) for p in P]


def sq(x, y, rx, ry, a=0, p=4.0, n=24):
    """A rounded rectangle (a superellipse), turned by a degrees."""
    P = []
    for k in range(n):
        t = 2 * math.pi * k / n
        c_, s_ = math.cos(t), math.sin(t)
        P.append((rx * math.copysign(abs(c_) ** (2 / p), c_), ry * math.copysign(abs(s_) ** (2 / p), s_)))
    return rot(P, x, y, a)


def star4(c, x, y, q, col, w=6):
    """A four-point glint, inked."""
    k = q * .28
    shape(c, [(x, y - q, 1), (x + k, y - k), (x + q, y, 1), (x + k, y + k), (x, y + q, 1), (x - k, y + k), (x - q, y, 1), (x - k, y - k)], col, [], w)


def tube(c, pts, w, col, taper=(0, 0), rim=None):
    """A tube: an ink stroke with its colour inside."""
    stroke(c, pts, w + (rim or max(10, w * .5)), taper=taper)
    stroke(c, pts, w, taper=taper, col=col)


def ring(c, x, y, r, w=7):
    c.o.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{r:.0f}" fill="none" stroke="{INK}" stroke-width="{w}"/>')


def rimmed(c, draw, r=7, col=INK):
    """draw() with a rim of col r wide round its whole silhouette, so a
    creature holds on a background of its own colour."""
    f = c.id('rim')
    c.defs.append(f'<filter id="{f}" filterUnits="userSpaceOnUse" x="-1000" y="-1000" width="3000" height="3000">'
                  f'<feMorphology in="SourceAlpha" operator="dilate" radius="{r}" result="d"/><feFlood flood-color="{col}"/>'
                  '<feComposite in2="d" operator="in"/><feMerge><feMergeNode/><feMergeNode in="SourceGraphic"/></feMerge></filter>')
    c.o.append(f'<g filter="url(#{f})">')
    draw()
    c.o.append('</g>')


# ---------------------------------------------------------------- 66-lure
#
# Every lure hangs on a short leader from the stalk's end (896, 170), grown
# 1.7x and set right of the far eye. It draws its body the same way, in its
# own colours, at every level (the brush's wobble comes from c.r, so nothing
# level-dependent draws before the body but halos): only its light and its
# halo turn acid. Then the acid: a cap on its top edge, drips, a drop falling.

# (thick, drips, the drop's fall below the foot), in the lure's own frame:
# the drips run down its sides, so the middle, what tells one from
# another, stays clean
LURE_GOO = {1: (6, [(.5, 14, 9)], 36),
            2: (8, [(.12, 26, 10), (.88, 20, 9)], 44),
            3: (9, [(.1, 34, 10), (.9, 26, 10)], 52),
            4: (11, [(.08, 46, 11), (.92, 36, 10)], 62)}
HANG = (896, 170)  # the stalk's end
SCALE = 1.7        # lures are drawn at feeders.py's size, then grown about HANG...
SHIFT = (34, 12)   # ...and hung a little lower and to the right, on a leader, clear of the far eye


def at(x, y):
    """Where a point of a lure's own frame lands once grown."""
    return round(HANG[0] + SHIFT[0] + (x - HANG[0]) * SCALE), round(HANG[1] + SHIFT[1] + (y - HANG[1]) * SCALE)


def grow(c, draw, level=0):
    # the leader from the stalk's end to the lure's own hanger
    x1, y1 = HANG[0] + SHIFT[0], HANG[1] + SHIFT[1]
    stroke(c, [HANG, ((HANG[0] + x1) / 2 + 4, (HANG[1] + y1) / 2 - 2), (x1, y1 + 4)], 9, taper=(0, 0))
    c.o.append(f'<g transform="translate({x1} {y1}) scale({SCALE}) translate({-HANG[0]} {-HANG[1]})">')
    draw()
    c.o.append('</g>')
    if level == 1:
        hit(c)


def hit(c):
    """Splashed: one fat drop of acid falls off the lure and lands on the
    top of the snout, just under the far eye, well clear of the mouth."""
    ink.drop(c, 834, 314, 14)
    old = c.r
    for q, col in ((34, INK), (28, ACID)):
        c.r = random.Random(66)
        ink.splat(c, 800, 380, q, col, run=None)
    c.r = old
    stroke(c, [(796, 384), (800, 404), (796, 420)], 20, taper=(0, 0))
    stroke(c, [(796, 384), (800, 404), (796, 420)], 11, taper=(0, 0), col=ACID)
    c.o.append(f'<circle cx="796" cy="424" r="11" fill="{ACID}" stroke="{INK}" stroke-width="6"/>')
    stroke(c, [(782, 368), (800, 362)], 7, col=GLOSS)


def lure_goo(c, level, top, foot, seed):
    if level < 1:
        return
    thick, drips, fall = LURE_GOO[level]
    F.coat(c, top, thick, drips, seed=seed * 10 + level, w=7)
    if level > 1:  # at Splashed the drop is the one that lands (hit)
        x, y = foot
        ink.drop(c, x + 2, y + fall, 5 + 1.1 * level)


def glow_of(col, level):
    """A light's own glow, acid from Soaked: only the light turns, never the body."""
    return col if level < 3 else ACID_GLOW


def lure_halo(c, x, y, col, level):
    """The light round a lure: a radial falloff, brightest against the body
    and gone at its edge, in a light tint of the lure's own light (None: no
    light of its own); from Splashed acid glows at its rim, more each level,
    till at Soaked the rim is all acid. The page stacks layers with plain
    alpha, so a glow is light colour fading out, never a dark disc."""
    R = {0: 92, 1: 93, 2: 94, 3: 95, 4: 96}[level]
    stops = []
    if col:
        own = .74 if level < 3 else .7
        stops += [(0, col, .95), (own, col, .8)]
        if level == 0:
            stops += [(.87, col, .38), (1, col, 0)]
    if level >= 1:
        a = {1: .42, 2: .55, 3: .7, 4: .8}[level]
        if not col:
            stops += [(0, ACID_GLOW, a), (.7, ACID_GLOW, a)]
        stops += [(.8, ACID_GLOW, a * .8), (.91, ACID_GLOW, a * .35), (1, ACID_GLOW, 0)]
    if not stops:
        return
    g = c.id('glow')
    c.defs.append(f'<radialGradient id="{g}" cx="{x}" cy="{y}" r="{R}" gradientUnits="userSpaceOnUse">'
                  + ''.join(f'<stop offset="{o}" stop-color="{k}" stop-opacity="{v:.2f}"/>' for o, k, v in stops) + '</radialGradient>')
    c.o.append(f'<circle cx="{x}" cy="{y}" r="{R}" fill="url(#{g})"/>')


def lure_bulb(c, level):
    """The angler's own esca: a teardrop of amber light on a narrow neck,
    three filaments trailing from it."""
    lure_halo(c, *at(896, 226), '#ffe0a0', level)

    def body():
        for P in ([(882, 266), (874, 292), (882, 314)], [(896, 270), (898, 306)], [(910, 266), (920, 290), (914, 310)]):
            stroke(c, P, 10, taper=(0, 1))
            stroke(c, P, 4.5, taper=(0, 1), col=AMBER)
        shape(c, [(888, 172), (904, 172), (912, 190), (936, 216), (940, 244), (922, 266), (896, 272), (870, 266), (852, 244), (856, 216), (880, 190)], AMBER,
              [([(920, 200), (950, 230), (930, 280), (890, 282), (926, 248)], '#d98a24')], 10)
        g = glow_of('#fff0c0', level)
        c.o.append(f'<circle cx="893" cy="236" r="17" fill="{g}"/>')
        c.o.append(f'<circle cx="889" cy="232" r="7" fill="#fff"/>')
        stroke(c, [(866, 222), (866, 246)], 7, col='#fff')
        lure_goo(c, level, [(866, 204), (880, 186), (896, 176), (912, 186), (926, 204)], (896, 274), 1)
    grow(c, body, level)


def lure_lantern(c, level):
    """A storm lantern: a dark cap and foot, a wire cage, a flame in amber glass."""
    f = glow_of(AMBER, level)
    lure_halo(c, *at(896, 232), '#ffe0a0', level)

    def body():
        stroke(c, [(864, 214), (866, 188), (896, 168), (926, 188), (928, 214)], 10, taper=(0, 0))
        shape(c, [(870, 204), (922, 204), (938, 234), (926, 264), (866, 264), (854, 234)], '#ffe2a8',
              [([(912, 200), (944, 200), (944, 270), (906, 270), (922, 234)], '#f2c27a')], 10)
        shape(c, [(896, 210, 1), (911, 234), (907, 254), (885, 254), (881, 234)], f, [([(898, 210), (916, 234), (906, 256), (898, 256)], lighten(f, -.18))], 6)
        c.o.append(f'<path d="{d(curve(ell(895, 241, 5, 9), True))}" fill="#fff8e4"/>')
        for x, b in ((872, -5), (920, 5)):
            stroke(c, [(x, 206), (x + b, 234), (x, 262)], 7, taper=(0, 0))
        shape(c, [(856, 210, 1), (936, 210, 1), (920, 190), (896, 180), (872, 190)], IRON, [([(900, 182), (940, 214), (910, 214)], lighten(IRON, -.3))], 10)
        shape(c, [(850, 262, 1), (942, 262, 1), (934, 286, 1), (858, 286, 1)], IRON, [([(900, 262), (942, 262), (934, 288), (900, 288)], lighten(IRON, -.3))], 10)
        lure_goo(c, level, [(858, 208), (876, 190), (896, 180), (916, 190), (934, 208)], (896, 288), 2)
    grow(c, body, level)


def treble(c, x, y, L=26):
    """A treble hook hanging from (x, y): its shank, two points showing."""
    for w, col in ((12, INK), (5, STEEL)):
        stroke(c, [(x, y), (x, y + L)], w, taper=(0, 0), col=col)
        for s in (-1, 1):
            stroke(c, [(x, y + L - 6), (x + s * 3, y + L + 7), (x + s * 12, y + L + 7), (x + s * 15, y + L - 5)], w, taper=(0, 0), col=col)


def lure_crankbait(c, level):
    """A red and white plug with a clear diving lip and two treble hooks: the
    angler fishing with a fishing lure."""
    lure_halo(c, *at(896, 214), None, level)
    cx, cy, a, k = 885, 212, 28, .64

    def R_(P):
        return rot([(p[0] * k, p[1] * k) + tuple(p[2:]) for p in P], cx, cy, a)
    body_ = [(60, -2), (48, -20), (18, -28), (-20, -24), (-52, -14), (-68, -4, 1), (-68, 6, 1), (-52, 14), (-20, 22), (18, 26), (48, 20), (60, 6)]

    def body():
        for lx, ly in ((22, 20), (-34, 14)):
            x, y = R_([(lx, ly)])[0]
            treble(c, x, y, 20)
        shape(c, R_([(46, 4), (80, 14), (90, 28), (80, 37), (52, 22)]), '#d9ecf2', [(R_([(66, 18), (90, 28), (80, 37), (58, 24)]), '#a9c8d2')], 7)
        shape(c, R_(body_), '#f4efe2',
              [(R_([(70, -40), (70, 4), (40, 6), (10, 8), (-24, 6), (-72, 4), (-72, -40)]), '#e2462b'),
               (R_([(70, -40), (70, -22), (30, -24), (0, -25), (-70, -14), (-72, -40)]), '#a92f1a')], 8)
        stroke(c, R_([(28, -22), (24, 0), (28, 20)]), 5)
        ex, ey = R_([(42, -6)])[0]
        shape(c, ell(ex, ey, 8, 8), '#ffcf3a', [], 5)
        c.o.append(f'<circle cx="{ex + 1.5:.0f}" cy="{ey:.0f}" r="4" fill="{INK}"/>')
        tx, ty = R_([(10, -30)])[0]
        stroke(c, [(896, 170), (tx, ty - 4)], 6, taper=(0, 0))
        ring(c, tx, ty - 2, 5, 5)
        top = R_([(-56, -14), (-26, -26), (0, -30), (30, -28), (52, -20)])
        lure_goo(c, level, top, (892, 232), 3)
    grow(c, body, level)


def lure_starfish(c, level):
    """An orange starfish clinging to the stalk's end by one arm."""
    lure_halo(c, *at(896, 222), '#ffd6b8', level)
    cx, cy, R, r_ = 896, 222, 50, 20

    def body():
        P = []
        for k in range(5):
            a = -90 + 72 * k + (6 if k else 0)
            for da, m in ((-12, .64), (0, 1), (12, .64)):
                t = math.radians(a + da)
                P.append((cx + math.cos(t) * R * m, cy + math.sin(t) * R * m))
            t = math.radians(a + 36)
            P.append((cx + math.cos(t) * r_, cy + math.sin(t) * r_))
        sh = [(cx + 4, cy - 6), (cx + 70, cy - 10), (cx + 60, cy + 70), (cx - 30, cy + 74), (cx + 10, cy + 20)]
        shape(c, P, '#ff7a3a', [(sh, '#d65a22')], 9)
        for k in range(5):
            a = math.radians(-90 + 72 * k + (6 if k else 0))
            for m, q in ((.36, 5), (.62, 4)):
                x, y = cx + math.cos(a) * R * m, cy + math.sin(a) * R * m
                c.o.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{q}" fill="#ffb07a"/>')
        c.o.append(f'<circle cx="{cx}" cy="{cy}" r="7" fill="#ffd0b0"/>')
        lure_goo(c, level, [(856, 212), (874, 202), (896, 198), (918, 202), (936, 210)], (874, 266), 4)
    grow(c, body, level)


def lure_light_bulb(c, level):
    """A household light bulb, hung by its screw base: a round globe of warm
    glass, a coiled filament."""
    lure_halo(c, *at(896, 256), '#fff6dc', level)

    def body():
        shape(c, [(882, 204), (910, 204), (914, 216), (936, 232), (946, 258), (936, 286), (896, 302), (856, 286), (846, 258), (856, 232), (878, 216)], WARM,
              [([(912, 230), (950, 250), (940, 300), (896, 312), (930, 276)], '#ead9a8')], 10)
        for p in ([(888, 208), (886, 232), (884, 250)], [(904, 208), (906, 232), (908, 250)]):
            stroke(c, p, 5, taper=(0, 0))
        fil = [(880, 252), (886, 263), (891, 245), (896, 263), (901, 245), (906, 263), (912, 252)]
        g = glow_of('#ff9a2e', level)
        c.o.append(f'<path d="{d(curve(ell(896, 254, 22, 14), True))}" fill="{g}" opacity=".45"/>')
        stroke(c, fil, 8, taper=(0, 0))
        stroke(c, fil, 3.5, taper=(0, 0), col=g)
        stroke(c, [(860, 252), (864, 274)], 7, col='#fff')
        shape(c, [(876, 172, 1), (916, 172, 1), (914, 206, 1), (878, 206, 1)], '#b8bcc2', [([(900, 170), (918, 170), (916, 210), (900, 210)], '#8d9298')], 9)
        for y in (182, 194):
            stroke(c, [(878, y + 4), (914, y - 4)], 5, taper=(0, 0))
        lure_goo(c, level, [(870, 178), (884, 172), (896, 170), (908, 172), (922, 178)], (896, 304), 5)
    grow(c, body, level)


def lure_skull_lamp(c, level):
    """A small skull, a cyan light burning in its sockets."""
    g = glow_of(CYAN, level)
    lure_halo(c, *at(896, 222), '#bdf6ff', level)

    def body():
        ring(c, 896, 172, 6, 7)
        shape(c, [(874, 238, 1), (918, 238, 1), (916, 262), (896, 270), (876, 262)], BONE, [([(900, 236), (920, 236), (918, 264), (900, 270)], BONE_LO)], 9)
        for x in (885, 896, 907):
            stroke(c, [(x, 248), (x, 264)], 5, taper=(0, 0))
        shape(c, [(854, 212), (860, 188), (880, 176), (896, 174), (912, 176), (932, 188), (938, 212), (932, 234), (918, 246), (874, 246), (860, 234)], BONE,
              [([(910, 176), (946, 196), (940, 240), (914, 250), (926, 214)], BONE_LO)], 10)
        for x in (879, 913):
            shape(c, ell(x, 216, 13, 14), g, [], 8)
            c.o.append(f'<circle cx="{x}" cy="216" r="5.5" fill="#fff" opacity=".9"/>')
        shape(c, [(896, 229, 1), (903, 240, 1), (889, 240, 1)], INK, [], 4)
        lure_goo(c, level, [(858, 204), (872, 186), (896, 176), (920, 186), (934, 204)], (896, 270), 6)
    grow(c, body, level)


def lure_disco_ball(c, level):
    """A mirror ball on a short chain, its tiles plain, throwing big cyan and
    magenta glints."""
    cx, cy, R = 896, 224, 42
    lure_halo(c, *at(cx, cy), '#f0faff', level)

    def tiles():
        c.o.append(f'<circle cx="{cx}" cy="{cy}" r="{R}" fill="#2a3038"/>')
        lat = [-90, -50, -18, 18, 50, 90]
        lon = [-90, -52, -18, 18, 52, 90]
        for i in range(len(lat) - 1):
            for j in range(len(lon) - 1):
                pts = []
                for la, lo in ((lat[i], lon[j]), (lat[i], lon[j + 1]), (lat[i + 1], lon[j + 1]), (lat[i + 1], lon[j])):
                    t, u = math.radians(la), math.radians(lo)
                    pts.append((cx + R * math.cos(t) * math.sin(u), cy + R * math.sin(t)))
                ox, oy = sum(p[0] for p in pts) / 4, sum(p[1] for p in pts) / 4
                lit = -((ox - cx) + (oy - cy)) / (2 * R)
                col = '#ffffff' if lit > .25 else '#cfdbe4' if lit > -.05 else '#8d9aa6' if (i + j) % 2 else '#6f7c88'
                if (i, j) in ((1, 3), (3, 1)):
                    col = '#bfefff'
                pts = [(ox + (x - ox) * .74, oy + (y - oy) * .74) for x, y in pts]
                c.o.append(f'<path d="{d(pts)}" fill="{col}"/>')

    def body():
        stroke(c, [(896, 168), (896, 184)], 7, taper=(0, 0))
        shape(c, ell(cx, cy, R, R, 0, 24), '#d9e3ea', [], 9, extra=tiles)
        shape(c, [(887, 178, 1), (905, 178, 1), (907, 187, 1), (885, 187, 1)], '#7d8a96', [], 6)
        for x, y, q, col in ((848, 190, 22, GLINT_C), (928, 200, 16, GLINT_M), (930, 270, 13, GLINT_C), (852, 262, 14, GLINT_M)):
            star4(c, x, y, q, col, 5)
        lure_goo(c, level, [(858, 204), (872, 190), (896, 182), (920, 190), (934, 204)], (896, 268), 7)
    grow(c, body, level)


def lure_black_pearl(c, level):
    """A black pearl set in an open scallop shell, the fan standing up
    behind it, the pearl's sheen violet, a hard rim of light round it."""
    cx, cy = 896, 238
    lure_halo(c, *at(cx, 228), '#e2d4ff', level)
    shell, shell_lo, rib, nacre = '#f6e6ee', '#d9b3c6', '#c98fae', '#d8ccf6'

    def body():
        # the fan, standing up behind: ribs radiating from the hinge
        hx, hy, R = 896, 272, 84
        fan = [(hx, hy, 1)]
        for k in range(9):
            t = math.radians(-90 - 40 + 10 * k)
            m = R if k % 2 == 0 else R - 7
            fan.append((hx + m * math.cos(t), hy + m * math.sin(t)))
        fan.append((hx, hy, 1))

        def ribs():
            for k in range(1, 8):
                t = math.radians(-90 - 40 + 10 * k)
                stroke(c, [(hx, hy), (hx + (R - 6) * math.cos(t), hy + (R - 6) * math.sin(t))], 4, col=rib, taper=(1, 0))
        shape(c, fan[1:-1] + [(hx + 14, hy), (hx - 14, hy)], shell,
              [([(hx + 30, hy - 100), (hx + 80, hy - 100), (hx + 80, hy + 10), (hx + 14, hy)], shell_lo)], 9, extra=ribs)
        # the nacre inside the lower valve, the pearl on it
        shape(c, ell(cx, 262, 42, 12), nacre, [], 6)
        shape(c, ell(cx, cy, 32, 32, 0, 20), '#2c2542',
              [([(cx + 6, cy - 34), (cx + 40, cy - 10), (cx + 30, cy + 34), (cx - 6, cy + 36), (cx + 22, cy + 4)], '#7a6cf0'),
               ([(cx + 20, cy - 10), (cx + 40, cy + 6), (cx + 20, cy + 36), (cx + 2, cy + 36), (cx + 26, cy + 14)], '#b9b0ff')], 8)
        rim = [(cx + 26 * math.cos(math.radians(a)), cy + 26 * math.sin(math.radians(a))) for a in range(-40, 131, 10)]
        stroke(c, rim, 6, col='#efe8ff', taper=(1, 1))
        c.o.append(f'<path d="{d(curve(ell(cx - 12, cy - 12, 12, 8, -38), True))}" fill="#fff"/>')
        c.o.append(f'<circle cx="{cx - 18}" cy="{cy + 6}" r="3.5" fill="#fff"/>')
        # the lower valve, a ribbed cup in front
        cup = [(cx - 50, 252, 1), (cx + 50, 252, 1), (cx + 38, 272), (cx + 16, 284), (cx - 16, 284), (cx - 38, 272)]

        def cup_ribs():
            for k in range(-3, 4):
                stroke(c, [(cx + k * 13, 254), (cx + k * 8, 282)], 4, col=rib, taper=(0, 1))
        shape(c, cup, shell, [([(cx + 10, 250), (cx + 60, 250), (cx + 40, 290), (cx + 10, 290)], shell_lo)], 8, extra=cup_ribs)
        lure_goo(c, level, [(842, 190), (866, 182), (896, 178), (926, 182), (950, 190)], (896, 286), 8)
        ring(c, 896, 182, 6, 6)
        stroke(c, [(896, 170), (896, 176)], 6, taper=(0, 0))
    grow(c, body, level)


# ---------------------------------------------------------------- 70-headwear
#
# On the crown (x ~200-560, y ~20-340), off the near eye (its socket starts
# at (520, 262), (580, 222)) and off the stalk's arc, over its root. Each
# hat's acid: a cap on its own top, drips by level, none over the near eye.

def hat_coat(c, level, spec, seed):
    """spec: {'top': [...], 'lv': {level: (thick, drips)}, 'more': [(top, {level: (thick, drips)})]}"""
    if level < 1:
        return
    thick, drips = spec['lv'][level]
    thick = min(thick, {1: 12, 2: 14, 3: 15, 4: 16}[level])  # a skin of goo: the hat keeps its colours
    top = spec['top']
    if level == 1:
        n = len(top)
        top = top[n // 4: n - n // 4] if n >= 4 else top
    F.coat(c, top, thick, drips, seed=seed * 10 + level)
    for top2, lv in spec.get('more', ()):
        if level in lv:
            th, dr = lv[level]
            F.coat(c, top2, min(th, 10), dr, seed=seed * 10 + level + 5)
    if level >= 3:
        x0, y0 = top[len(top) // 3]
        x1, y1 = top[len(top) // 3 + 1]
        stroke(c, [(x0 + 4, y0 + 8), (x1, y1 + 8)], 10 if level == 3 else 12, col=GLOSS)


def scaled(x, y, k):
    """Draw a hat grown by k about (x, y), where it sits on the crown."""
    def wrap(fn):
        def hat(c, level):
            c.o.append(f'<g transform="translate({x} {y}) scale({k}) translate({-x} {-y})">')
            fn(c, level)
            c.o.append('</g>')
        hat.__doc__ = fn.__doc__
        return hat
    return wrap


def mask_skirt():
    return sq(408, 176, 102, 56, -16)


@scaled(400, 236, 1.28)
def hat_diving_mask(c, level):
    """A scuba mask pushed up on the crown, its strap round the back, a
    snorkel up beside it."""
    org = '#ff6a2a'
    # the strap round the back of the head
    tube(c, [(320, 204), (276, 238), (236, 296), (212, 372)], 22, '#2a2a2e', rim=12)
    # the snorkel, clipped to the strap
    tube(c, [(256, 352), (238, 330), (230, 250), (224, 140), (226, 60), (240, 30), (268, 20)], 20, '#ffcf3a', rim=12)
    stroke(c, [(240, 340), (230, 280), (226, 180), (226, 90)], 6, col='#fff3b0', taper=(1, 1))
    shape(c, [(256, 12, 1), (284, 10, 1), (286, 32, 1), (258, 34, 1)], org, [], 9)
    shape(c, sq(228, 230, 18, 10, 2), '#2a2a2e', [], 8)
    shape(c, sq(262, 356, 18, 12, 30), '#2a2a2e', [], 8)
    # the mask
    shape(c, mask_skirt(), org, [(sq(420, 196, 102, 40, -16), lighten(org, -.22))], 13)
    shape(c, sq(408, 174, 84, 40, -16), '#2a2a2e', [], 10)
    shape(c, sq(408, 174, 72, 30, -16), '#8fd3e8', [(rot([(0, -40), (80, -40), (80, 40), (20, 40)], 408, 174, -16), '#6cbfd8')], 8)
    for p, w in (([(-48, -14), (-22, -24)], 9), ([(-40, 6), (2, -18)], 7)):
        stroke(c, rot(p, 408, 174, -16), w, col=GLASS)
    hat_coat(c, level, HAT_ACID['diving-mask'], 1)


def claw(c, x, y, a, s=1.0, col='#d9452f', lo='#962c1d'):
    """A crab's pincer, open, pointing a degrees."""
    palm = [(-24, -20), (8, -24), (30, -12), (30, 12), (8, 24), (-24, 20), (-34, 0)]
    up = [(20, -20), (58, -32), (70, -22), (46, -6)]
    dn = [(24, 6), (58, 0), (66, 10), (32, 20)]
    for P in (up, dn):
        shape(c, rot([(px * s, py * s) for px, py in P], x, y, a), col, [], 9)
    shape(c, rot([(px * s, py * s) for px, py in palm], x, y, a), col, [(rot([(px * s, py * s) for px, py in [(-40, 4), (40, 4), (40, 30), (-40, 30)]], x, y, a), lo)], 11)


@scaled(408, 214, 1.25)
def hat_crab(c, level):
    """A live crab on the crown, claws up, eyes on stalks."""
    red, lo = '#d9452f', '#962c1d'

    def crab():
        # legs gripping the crown
        for P in ([(338, 192), (300, 196), (280, 236)], [(344, 202), (314, 222), (302, 258)], [(356, 208), (336, 236), (330, 270)],
                  [(468, 192), (502, 190), (520, 212)], [(460, 202), (488, 212), (498, 236)]):
            tube(c, P, 12, red, rim=10)
        # arms up to the claws
        for P in ([(346, 166), (316, 132), (310, 96)], [(470, 164), (500, 128), (506, 96)]):
            tube(c, P, 16, red, rim=12)
        claw(c, 306, 78, -100, 1.0)
        claw(c, 512, 76, -76, 1.0)
        # eyes on stalks
        for x0, x1 in ((392, 384), (426, 432)):
            stroke(c, [(x0, 140), (x1, 100)], 15, taper=(0, 0))
            stroke(c, [(x0, 140), (x1, 100)], 6, taper=(0, 0), col=red)
            shape(c, ell(x1, 94, 11, 11), INK, [], 0)
            c.o.append(f'<circle cx="{x1 - 3}" cy="91" r="4" fill="#fff"/>')
        shape(c, [(320, 186), (340, 146), (400, 128), (460, 136), (494, 168), (482, 200), (400, 214), (334, 208)], red,
              [([(316, 190), (400, 196), (500, 176), (500, 220), (320, 220)], lo)], 13)
        for x, y in ((372, 158), (420, 150), (450, 166)):
            c.o.append(f'<circle cx="{x}" cy="{y}" r="6" fill="#f07a5a"/>')
        stroke(c, [(388, 178), (404, 184), (420, 178)], 7)
    rimmed(c, crab)
    hat_coat(c, level, HAT_ACID['crab'], 2)


# the whelk, along its axis from the spire's tip, tipped back over the
# spines, to the body whorl that covers the crown: sutures at SUTURES, the
# spire's half-width at each, and the body whorl a round bulge
WHELK_TIP = (104, -42)
WHELK_U = (.8, .6)  # the axis
SUTURES = ((0, 0), (76, 24), (140, 48), (210, 76))
BODY = (318, 172, 148)  # the body whorl: its middle along the axis, its half-length and half-width


def whelk_pt(t, h):
    ux, uy = WHELK_U
    return WHELK_TIP[0] + ux * t - uy * h, WHELK_TIP[1] + uy * t + ux * h


def whelk():
    side = []
    for (t0, w0), (t1, w1) in zip(SUTURES, SUTURES[1:]):
        for k in range(4):
            f = k / 4
            side.append((t0 + (t1 - t0) * f, w0 + (w1 - w0) * f + (7 * math.sin(math.pi * f) * (1 + t0 / 120) if t0 else 0)))
    tb, rt, rh = BODY
    a0 = math.acos(max(-1, min(1, (tb - SUTURES[-1][0]) / rt)))
    for k in range(17):
        a = a0 + (math.pi - a0) * k / 16
        side.append((tb - rt * math.cos(a), rh * math.sin(a)))
    top = [whelk_pt(t, h) for t, h in side]
    bot = [whelk_pt(t, -h) for t, h in side]
    return top + bot[::-1]


SLANT = -.45  # the sutures wind down the whelk at a slant: t moves with h


def hat_hermit_shell(c, level):
    """A hermit crab's whelk worn as a helmet, its sharp spire tipped back
    over the spines, its sutures winding round it; the crab looks out of
    the flared pink mouth at the front: orange eye stalks, one big claw,
    two banded legs."""
    cream, tan, tan_lo, pink, deep = '#e8dcc4', '#b98a5a', '#8e6640', '#f2a7a0', '#5a2a2e'
    org, org_lo = '#f07a2a', '#b8521a'

    def spiral(t, h0, h1, step=8):
        return [whelk_pt(t + SLANT * h - abs(h) ** 2 / 900, h) for h in range(h0, h1 + 1, step)]

    def marks():
        stroke(c, [whelk_pt(452 - abs(v) ** 2 / 400, v) for v in range(-160, 161, 12)], 50, col=tan_lo, taper=(0, 0))
        # a tan band below each suture, then the suture, winding at a slant
        for t, w in SUTURES[1:]:
            stroke(c, spiral(t + 16, -w - 30, w + 30), 14 + w * .12, col=tan, taper=(0, 0))
            stroke(c, spiral(t, -w - 30, w + 30), 8, taper=(0, 0))
        for t, wid in ((280, 22), (366, 20)):
            stroke(c, spiral(t + 20, -170, 170, 10), wid, col=tan, taper=(0, 0))
            stroke(c, spiral(t, -170, 170, 10), 8, taper=(0, 0))
    shape(c, whelk(), cream, [], 14, extra=marks)
    for t, h in ((150, 30), (262, 96), (236, 118)):
        x, y = whelk_pt(t, h)
        stroke(c, [(x, y), (x + 18, y - 10)], 8, col='#fffaf0')
    # the mouth: a flared pink lip opening to the front, dark inside
    lip = [(380, 292), (420, 262), (468, 250), (504, 262), (512, 296), (496, 330), (456, 346), (404, 334)]
    shape(c, lip, pink, [([(380, 320), (516, 306), (516, 360), (380, 360)], '#d9837c')], 12)
    shape(c, ell(452, 298, 38, 26, -20, 16), deep, [], 0)
    stroke(c, [(420, 270), (462, 258), (498, 268)], 7, col='#ffd2cc')
    # the crab: banded legs, a big claw, eyes on stalks
    for P in ([(418, 322), (400, 348), (406, 376)], [(476, 322), (492, 346), (496, 374)]):
        tube(c, P, 12, cream, rim=10)
        L_ = curve(P)
        for q in (.45, .85):
            x, y = L_[int(q * (len(L_) - 1))]
            c.o.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="6.5" fill="{org}"/>')
    claw(c, 448, 334, 84, .72, col=org, lo=org_lo)
    for x0, y0, x1, y1 in ((436, 296, 418, 232), (464, 292, 470, 226)):
        stroke(c, [(x0, y0), (x1, y1)], 19, taper=(0, 0))
        stroke(c, [(x0, y0), (x1, y1)], 9, taper=(0, 0), col=org)
        shape(c, ell(x1, y1 - 9, 13, 13), INK, [], 0)
        c.o.append(f'<circle cx="{x1 - 4}" cy="{y1 - 13}" r="5" fill="#fff"/>')
    hat_coat(c, level, HAT_ACID['hermit-shell'], 3)


OCTO = [  # tentacles, from the mantle out, (points, curls up?)
    [(338, 142), (296, 112), (266, 72), (256, 40), (276, 26), (290, 40)],
    [(350, 166), (300, 186), (262, 226), (236, 280), (244, 318), (266, 314)],
    [(364, 172), (334, 214), (306, 262), (306, 300), (326, 304)],
    [(388, 176), (380, 220), (390, 252), (414, 258), (418, 240)],
    [(420, 176), (444, 210), (474, 222), (500, 212), (500, 194)],
    [(446, 166), (490, 170), (528, 168), (546, 150), (536, 134)],
    [(462, 124), (500, 100), (518, 64), (506, 42), (490, 50)],
]


@scaled(400, 176, 1.2)
def hat_octopus(c, level):
    """A small orange octopus sprawled over the crown, arms curled over the spines."""
    org, lo, suck = '#ff7a3a', '#d65a22', '#ffd0b0'

    def octopus():
        for P in OCTO:
            stroke(c, P, 34, taper=(0, 1))
            stroke(c, P, 22, taper=(0, 1), col=org)
        for P in OCTO:
            L = curve(P)
            n = len(L)
            for k in range(n // 7, n - n // 5, max(1, n // 6)):
                x, y = L[k]
                x2, y2 = L[min(n - 1, k + 1)]
                tx, ty = x2 - x, y2 - y
                m = math.hypot(tx, ty) or 1
                q = 5.5 * (1 - k / n) + 2.5
                c.o.append(f'<circle cx="{x - ty / m * 5:.1f}" cy="{y + tx / m * 5:.1f}" r="{q:.1f}" fill="{suck}"/>')
        shape(c, [(344, 152), (330, 100), (348, 56), (400, 36), (452, 52), (472, 100), (458, 152), (430, 176), (372, 176)], org,
              [([(430, 40), (480, 80), (470, 170), (420, 180), (450, 110)], lo)], 13)
        for x, y, q in ((380, 72, 7), (404, 58, 5), (428, 80, 6)):
            c.o.append(f'<circle cx="{x}" cy="{y}" r="{q}" fill="{lighten(org, .3)}"/>')
        for x in (378, 430):
            shape(c, ell(x, 138, 15, 13), '#fff3e0', [], 8)
            stroke(c, [(x - 9, 140), (x + 9, 140)], 8, taper=(0, 0))
    rimmed(c, octopus)
    hat_coat(c, level, HAT_ACID['octopus'], 4)


WELD = (384, 124, -18, .72)  # the visor's centre, tilt and foreshortening, flipped up
HINGE = (470, 242)           # the ratchet knob at the temple it swings on


def weld(P, dx=0, dy=0):
    x, y, a, k = WELD
    return rot([(px, py * k) + tuple(p[2:]) for p in P for px, py in [p[:2]]], x + dx, y + dy, a)


@scaled(400, 250, 1.06)
def hat_welder_mask(c, level):
    """A welder's shield flipped up off the face on its headband: the steel
    shield tipped back over the crown, its square window of dark glass that
    only reflects, the ratchet knob at the temple, a scorch on the steel."""
    st, st_lo, st_hi = '#a3acb6', '#6b747e', '#dde3e9'
    x, y, a, k = WELD
    # the headband round the crown
    band = [(236, 320), (338, 272), (440, 248), (532, 238)]
    tube(c, band, 20, '#4a4f57', rim=12)
    stroke(c, [(p[0], p[1] - 5) for p in band[:3]], 5, col='#8a929c')
    # the arm from the knob up to the shield's side
    ax, ay = weld([(150, 40)])[0]
    tube(c, [HINGE, ((HINGE[0] + ax) / 2 + 12, (HINGE[1] + ay) / 2), (ax, ay)], 22, st_lo, rim=12)
    shield = [(-170, -120), (-60, -134), (60, -134), (170, -120, 1), (172, -20), (134, 76), (60, 140), (0, 168, 1), (-60, 140), (-134, 76), (-172, -20)]

    def inside():
        c.o.append(f'<path d="{d(weld([(0, -134), (0, -60)]), False)}" fill="none" stroke="{st_hi}" stroke-width="10"/>')
        for px, py, rx, ry, o in ((80, 100, 60, 26, .55), (-60, 116, 40, 16, .45), (140, 40, 22, 40, .4)):
            sx, sy = weld([(px, py)])[0]
            c.o.append(f'<path d="{d(curve(ell(sx, sy, rx, ry * k, a + 6), True))}" fill="#3a2a1e" opacity="{o}"/>')
        for px in (40, 76, 104):
            stroke(c, weld([(px, 140), (px - 8, 70)]), 6, col='#2a1f18', taper=(0, 1))
    shape(c, weld(shield), st,
          [(weld([(-220, 60), (220, 60), (220, 200), (-220, 200)]), st_lo),
           (weld([(-220, -200), (220, -200), (220, -100), (-220, -100)]), st_hi)], 14, extra=inside)
    # the window: a raised square frame, dark glass, an amber glint
    shape(c, weld([(-92, -46, 1), (92, -46, 1), (92, 54, 1), (-92, 54, 1)]), '#3c4048', [], 11)
    shape(c, weld([(-70, -26, 1), (70, -26, 1), (70, 34, 1), (-70, 34, 1)]), '#0f1a14', [], 7)
    stroke(c, weld([(-52, -12), (-16, -12)]), 7, col=AMBER, taper=(1, 1))
    gx, gy = weld([(2, -12)])[0]
    c.o.append(f'<circle cx="{gx:.0f}" cy="{gy:.0f}" r="4" fill="{AMBER}"/>')
    # the ratchet knob, ridged
    hx, hy = HINGE
    for t in range(0, 360, 30):
        q = math.radians(t)
        stroke(c, [(hx + 18 * math.cos(q), hy + 18 * math.sin(q)), (hx + 29 * math.cos(q), hy + 29 * math.sin(q))], 11, taper=(0, 0))
    shape(c, ell(hx, hy, 24, 24), '#4a4f57', [([(hx, hy), (hx + 40, hy), (hx + 40, hy + 40), (hx, hy + 40)], '#33373d')], 9)
    shape(c, ell(hx - 3, hy - 3, 9, 9), '#8a929c', [], 5)
    hat_coat(c, level, HAT_ACID['welder-mask'], 5)


def hat_sea_urchin(c, level):
    """A round purple-black urchin perched on the back of the crown, its
    spines hot magenta, a rim of light on its shell."""
    cx, cy, r = 322, 190, 48
    body, spine, tip = '#2a1a3a', '#e0369a', '#ff8fd0'
    for k in range(24):
        a = 2 * math.pi * k / 24 + .1
        down = math.sin(a) > .5 and math.cos(a) > -.3
        L = 40 if down else 70 - 12 * (k % 2)
        p0 = (cx + math.cos(a) * r * .8, cy + math.sin(a) * r * .8)
        p1 = (cx + math.cos(a) * (r + L), cy + math.sin(a) * (r + L))
        pm = ((p0[0] + p1[0]) / 2, (p0[1] + p1[1]) / 2)
        stroke(c, [p0, pm, p1], 15, taper=(0, 1))
        stroke(c, [p0, pm, p1], 8, taper=(0, 1), col=spine)
        q0 = (cx + math.cos(a) * (r + L * .6), cy + math.sin(a) * (r + L * .6))
        stroke(c, [q0, ((q0[0] + p1[0]) / 2, (q0[1] + p1[1]) / 2), p1], 4, taper=(0, 1), col=tip)
    shape(c, ell(cx, cy, r, r * .92, 0, 16), body,
          [([(cx - 40, cy - 10), (cx - 20, cy - 40), (cx + 10, cy - 44), (cx - 14, cy - 20), (cx - 30, cy + 8)], '#4a3066')], 12)
    for a, m in ((.4, .5), (1.6, .55), (2.6, .45), (3.7, .6), (4.8, .5), (5.6, .3)):
        c.o.append(f'<circle cx="{cx + math.cos(a) * r * m:.0f}" cy="{cy + math.sin(a) * r * m:.0f}" r="5.5" fill="#8a4ab0"/>')
    rim = [(cx + math.cos(math.radians(t)) * r * .8, cy + math.sin(math.radians(t)) * r * .74) for t in range(160, 281, 20)]
    stroke(c, rim, 8, col='#ffb3e0', taper=(1, 1))
    hat_coat(c, level, HAT_ACID['sea-urchin'], 6)


LIGHT_AT = (316, 288, 1.36)  # where the rock's foot lands on the crown's back, and the lighthouse's size


def hat_lighthouse(c, level):
    """A striped lighthouse on the back of the crown, its lamp lit, a soft
    cone of warm light fanning out over the water at the left."""
    bx, by, k = LIGHT_AT
    lx, ly = bx + (415 - 420) * k, by + (11 - 200) * k
    # the cone: soft, gone well before the frame's edge
    g, f = c.id('cone'), c.id('soft')
    L = 300
    c.defs.append(f'<radialGradient id="{g}" cx="{lx:.0f}" cy="{ly:.0f}" r="{L}" gradientUnits="userSpaceOnUse">'
                  '<stop offset="0" stop-color="#fff3b8" stop-opacity=".85"/><stop offset=".45" stop-color="#fff3b8" stop-opacity=".4"/>'
                  '<stop offset="1" stop-color="#fff3b8" stop-opacity="0"/></radialGradient>'
                  f'<filter id="{f}" x="-1000" y="-1000" width="3000" height="3000" filterUnits="userSpaceOnUse"><feGaussianBlur stdDeviation="10"/></filter>')
    cone = [(lx, ly - 10)] + [(lx + L * math.cos(math.radians(t)), ly + L * math.sin(math.radians(t))) for t in range(168, 207, 4)] + [(lx, ly + 10)]
    c.o.append(f'<path d="{d(cone)}" fill="url(#{g})" filter="url(#{f})"/>')
    c.o.append(f'<g transform="translate({bx} {by}) scale({k}) translate(-420 -200)">')
    F.halo(c, 415, 11, '#fff3b8', (54, 36))
    # the rock it stands on
    shape(c, [(326, 244), (338, 208), (376, 186), (440, 176), (500, 178), (528, 196), (514, 216), (420, 222)], '#6b655c',
          [([(330, 230), (420, 214), (520, 206), (520, 230), (330, 250)], '#4b463f')], 12)
    red, bone = '#d9452f', '#eef3e2'
    tower = [(384, 192, 1), (456, 192, 1), (444, 40, 1), (396, 40, 1)]

    def bands():
        for y0, y1 in ((192, 160), (128, 96), (64, 40)):
            c.o.append(f'<rect x="370" y="{y1}" width="100" height="{y0 - y1 + 2}" fill="{red}"/>')
        c.o.append(f'<path d="M430 40L444 40L460 200L440 200Z" fill="{INK}" opacity=".16"/>')
    shape(c, tower, bone, [], 11, extra=bands)
    shape(c, [(410, 192, 1), (410, 170), (420, 162), (430, 170), (430, 192, 1)], '#2a2a2e', [], 6)
    # the lamp room, lit: white-hot lamp in amber glass, rays out of it
    for t in range(0, 360, 45):
        q = math.radians(t)
        stroke(c, [(415 + 34 * math.cos(q), 11 + 30 * math.sin(q)), (415 + 52 * math.cos(q), 11 + 46 * math.sin(q))], 7, col='#ffcf3a', taper=(0, 1))
    shape(c, [(388, 32, 1), (442, 32, 1), (442, -10, 1), (388, -10, 1)], '#ffd970',
          [([(426, 32), (442, 32), (442, -10), (426, -10)], '#f0a830')], 10)
    c.o.append(f'<circle cx="413" cy="11" r="11" fill="#fffbe8"/>')
    stroke(c, [(400, -8), (400, 30)], 5, taper=(0, 0))
    stroke(c, [(430, -8), (430, 30)], 5, taper=(0, 0))
    shape(c, [(378, 30, 1), (452, 30, 1), (452, 46, 1), (378, 46, 1)], '#2a2a2e', [], 8)
    shape(c, [(384, -4, 1), (446, -4, 1), (415, -40, 1)], red, [([(415, -40), (446, -4), (420, -4)], '#962c1d')], 9)
    shape(c, ell(415, -46, 7, 7), '#2a2a2e', [], 5)
    hat_coat(c, level, HAT_ACID['lighthouse'], 7)
    c.o.append('</g>')


DOME = (575, 405, 455, 455, 2.8)  # the glass: centre, radii and squareness, round the stalk and the lure
RING_Y = 806


def dome_pt(t, k=1.0):
    """The glass's outline at t degrees, k of the way out."""
    cx, cy, rx, ry, p = DOME
    c_, s_ = math.cos(math.radians(t)), math.sin(math.radians(t))
    return cx + rx * k * math.copysign(abs(c_) ** (2 / p), c_), cy + ry * k * math.copysign(abs(s_) ** (2 / p), s_)


def dome_y(x):
    cx, cy, rx, ry, p = DOME
    return cy - ry * max(0, 1 - abs((x - cx) / rx) ** p) ** (1 / p)


def ring_ends():
    cx, cy, rx, ry, p = DOME
    w = rx * max(0, 1 - abs((RING_Y - cy) / ry) ** p) ** (1 / p)
    return cx - w - 6, cx + w + 6


RING = (*ring_ends(), 40, 40)  # the brass ring's ends, its sag and depth


def ring_top():
    x0, x1, sag, _ = RING
    mx, w = (x0 + x1) / 2, (x1 - x0) / 2
    return [(mx + w * math.cos(math.radians(a)), RING_Y + sag * math.sin(math.radians(a))) for a in range(180, -1, -6)]


def hat_glass_dome(c, level):
    """A clear diving dome over the whole head, the stalk and the lure: a
    cyan tint and a thick rim, a curved band of reflection, on a bolted
    brass neck ring at the shoulders."""
    # everything of the glass stops at the ring's front edge
    k = c.id('dome')
    T = ring_top()
    c.defs.append(f'<clipPath id="{k}"><path d="{d(T + [(1200, T[-1][1]), (1200, -300), (-200, -300), (-200, T[0][1])])}"/></clipPath>')
    glass = d([dome_pt(t) for t in range(0, 360, 2)])
    g = c.id('glass')
    c.defs.append(f'<clipPath id="{g}"><path d="{glass}"/></clipPath>')
    c.o.append(f'<g clip-path="url(#{k})">')
    # frost, so the water behind cannot flood the glass
    c.o.append(f'<path d="{glass}" fill="#ffffff" opacity=".16"/>')
    c.o.append(f'<path d="{glass}" fill="#bfefff" opacity=".08"/>')
    # the acid that has run in: a pool from the bottom, a meniscus, a gloss
    if level:
        Y = POOL[level]
        c.o.append(f'<g clip-path="url(#{g})">')
        c.o.append(f'<rect x="0" y="{Y}" width="1100" height="900" fill="{ACID}" opacity=".42"/>')
        xl, xr = dome_x(Y)
        mid, w = (xl + xr) / 2, (xr - xl) / 2
        men = [(x, Y - 12 * abs((x - mid) / w) ** 4) for x in [xl + (xr - xl) * i / 40 for i in range(41)]]
        c.o.append(f'<path d="{d(men, False)}" fill="none" stroke="{INK}" stroke-width="9" opacity=".55"/>')
        c.o.append(f'<path d="{d(men, False)}" fill="none" stroke="{ACID}" stroke-width="6"/>')
        gl = [(xl + 30, Y + 22), (xl + 22, Y + 70), (xl + 26, Y + 120)]
        c.o.append(f'<path d="{d(curve(gl), False)}" fill="none" stroke="#fff" stroke-width="10" stroke-linecap="round" opacity=".55"/>')
        c.o.append('</g>')
    c.o.append(f'<path d="{glass}" fill="none" stroke="{INK}" stroke-width="16" opacity=".8"/>')
    c.o.append(f'<path d="{glass}" fill="none" stroke="#ffffff" stroke-width="7"/>')
    c.o.append('</g>')
    # the reflection: a broad curved band at the upper left, a short one at the right
    for a0, a1, kk, w, o in ((192, 250, .88, 34, .55), (200, 238, .8, 12, .4), (296, 318, .9, 18, .6)):
        P = [dome_pt(t, kk) for t in range(a0, a1 + 1, 4)]
        c.o.append(f'<path d="{d(curve(P), False)}" fill="none" stroke="#fff" stroke-width="{w}" stroke-linecap="round" opacity="{o}"/>')
    for t, kk, q in ((200, .94, 10), (285, .95, 8)):
        x, y = dome_pt(t, kk)
        c.o.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{q}" fill="#fff"/>')
    # the brass ring, its front half, bolted
    br, br_lo, br_hi = '#c98a4a', '#94602c', '#f0c98e'
    x0, x1, sag, dep = RING
    mx, w = (x0 + x1) / 2, (x1 - x0) / 2
    bot = [(x, y + dep) for x, y in T[::-1]]
    shape(c, [(T[0][0], T[0][1], 1)] + T[1:-1] + [(T[-1][0], T[-1][1], 1), (bot[0][0], bot[0][1], 1)] + bot[1:-1] + [(bot[-1][0], bot[-1][1], 1)],
          br, [([(x0, RING_Y + 24), (mx, RING_Y + sag + 24), (x1, RING_Y + 24), (x1, RING_Y + 120), (x0, RING_Y + 120)], br_lo)], 14)
    stroke(c, [(mx + w * .92 * math.cos(math.radians(a)), RING_Y + 10 + sag * math.sin(math.radians(a))) for a in range(164, 16, -12)], 8, col=br_hi)
    for a in (160, 130, 104, 76, 50, 20):
        x, y = mx + w * math.cos(math.radians(a)), RING_Y + dep * .5 + sag * math.sin(math.radians(a))
        shape(c, ell(x, y, 11, 10), '#e9c27a', [], 7)
        c.o.append(f'<circle cx="{x - 3:.0f}" cy="{y - 3:.0f}" r="3.5" fill="#fff6dc"/>')
    # the pour that landed on it: a cap on the glass, runs down its outside
    if level:
        cap, runs = DOME_RUNS[level]
        t0, t1, w = cap
        P = [dome_pt(t, 1.012) for t in range(t0, t1 + 1, 3)]
        stroke(c, P, w + 8, taper=(1, 1))
        stroke(c, P, w, taper=(1, 1), col=ACID)
        for t0, t1, w in runs:
            st = 3 if t1 > t0 else -3
            P = [dome_pt(t, 1.012) for t in range(t0, t1 + st, st)]
            stroke(c, P, w + 8, taper=(0, 1))
            stroke(c, P, w, taper=(0, 1), col=ACID)
            x, y = P[-1]
            ink.drop(c, x, y + 16, w * .75)


def dome_x(y):
    cx, cy, rx, ry, p = DOME
    w = rx * max(0, 1 - abs((y - cy) / ry) ** p) ** (1 / p)
    return cx - w, cx + w


# the glass fills with acid from the bottom: the pool's top by level
POOL = {1: 756, 2: 720, 3: 684, 4: 640}   # up to the chin, never over the face
# the acid on the glass, outside it: a cap over the top (degrees round the
# outline, 270 the top) and runs down the walls, (from, to, width)
DOME_RUNS = {1: ((256, 284, 12), [(284, 312, 10)]),
             2: ((246, 294, 14), [(252, 218, 11), (292, 328, 11)]),
             3: ((234, 306, 16), [(240, 196, 12), (262, 238, 10), (302, 342, 12)]),
             4: ((222, 318, 18), [(230, 180, 13), (252, 214, 11), (306, 356, 13), (318, 338, 10)])}


# where the acid lands on each hat: its top edge, left to right, and by level
# (thick, [(t along the top, length, width)]); 'more' adds a second coat.
# No drip runs over the near eye (x 540-680).
HAT_ACID = {
    'diving-mask': dict(top=rot([(-98, -36), (-60, -54), (0, -58), (60, -54), (98, -36)], 408, 176, -16),
                        lv={1: (14, [(.5, 30, 14)]), 2: (18, [(.2, 60, 16), (.62, 40, 14)]),
                            3: (24, [(.14, 110, 20), (.48, 70, 17), (.8, 46, 15)]), 4: (30, [(.12, 160, 23), (.44, 110, 20), (.78, 64, 17)])},
                        more=[([(214, 46), (228, 26), (252, 14), (284, 8)], {3: (10, [(.2, 40, 12)]), 4: (14, [(.15, 70, 14), (.8, 30, 11)])})]),
    # a cap of drip on the shell only: the claws, the eyes and the body stay whole
    'crab': dict(top=[(330, 166), (350, 142), (400, 128), (456, 136), (482, 158)],
                 lv={1: (9, [(.5, 12, 10)]), 2: (11, [(.3, 18, 11), (.72, 14, 10)]),
                     3: (12, [(.2, 24, 12), (.55, 18, 11), (.85, 14, 10)]), 4: (14, [(.16, 30, 13), (.5, 22, 12), (.84, 18, 11)])}),
    'hermit-shell': dict(top=[(104, -42), (160, -10), (220, 20), (290, -4), (370, -6), (444, 20), (500, 76)],
                         lv={1: (12, [(.5, 26, 13)]), 2: (14, [(.3, 44, 15), (.7, 34, 14)]),
                             3: (15, [(.14, 70, 17), (.48, 54, 16), (.8, 40, 14)]), 4: (16, [(.1, 100, 19), (.42, 76, 17), (.76, 60, 16)])}),
    'octopus': dict(top=[(340, 96), (356, 58), (400, 40), (448, 56), (462, 96)],
                    lv={1: (9, [(.5, 14, 10)]), 2: (11, [(.3, 20, 11), (.72, 16, 10)]),
                        3: (12, [(.18, 26, 12), (.5, 20, 11), (.84, 18, 10)]), 4: (14, [(.14, 32, 13), (.5, 24, 12), (.86, 22, 11)])}),
    'welder-mask': dict(top=weld([(-170, -116), (-90, -130), (0, -134), (90, -130), (170, -116)]),
                        lv={1: (12, [(.55, 28, 13)]), 2: (16, [(.3, 56, 15), (.7, 40, 14)]),
                            3: (22, [(.12, 96, 19), (.42, 64, 16), (.74, 50, 15)]), 4: (28, [(.08, 150, 23), (.4, 100, 19), (.7, 80, 17)])}),
    'sea-urchin': dict(top=[(280, 176), (296, 152), (322, 144), (348, 152), (364, 176)],
                       lv={1: (10, [(.5, 24, 12)]), 2: (14, [(.3, 44, 14), (.75, 30, 12)]),
                           3: (18, [(.2, 76, 17), (.62, 54, 15)]), 4: (24, [(.15, 110, 20), (.55, 80, 17), (.9, 50, 13)])}),
    'lighthouse': dict(top=[(382, -2), (400, -20), (415, -40), (430, -20), (448, -2)],
                       lv={1: (10, [(.5, 20, 11)]), 2: (12, [(.1, 40, 12), (.9, 30, 11)]),
                           3: (14, [(.08, 60, 13), (.92, 50, 12)]), 4: (16, [(.06, 90, 15), (.94, 76, 14)])},
                       more=[([(378, 30), (415, 28), (452, 30)], {2: (8, [(.2, 40, 12)]), 3: (10, [(.15, 80, 14), (.85, 50, 12)]),
                                                                  4: (12, [(.12, 130, 16), (.5, 60, 13), (.88, 100, 15)])})]),
}


# ---------------------------------------------------------------- 76-murk
#
# In the final frame (fit = 1), behind the whole fish (slot 03): only the
# water round it shows, so every particle is placed off the fish's
# silhouette (head, crest, stalk, lure, shoulders), where it can be seen,
# and 10 off the edges. Gear may still stand over some of it.

LURE_AT = F.final(*at(896, 232))  # the grown lure's middle, in the final frame
HEAD_F = [F.final(*p[:2]) for p in F.HEAD]
CREST_F = [F.final(*p) for p in ((182, 360), (180, 110), (250, 40), (400, 14), (530, 44), (566, 210))]
BUST_F = [F.final(*p[:2]) for p in F.B[:-1]] + [(F.final(915, 1000)[0], 1000), (F.final(40, 1000)[0], 1000)]
STALK_F = [F.final(*p) for p in curve(F.STALK)[::4]]


def _inside(x, y, poly):
    n, out = len(poly), False
    for i in range(n):
        (x0, y0), (x1, y1) = poly[i], poly[(i + 1) % n]
        if (y0 > y) != (y1 > y) and x < x0 + (y - y0) * (x1 - x0) / (y1 - y0):
            out = not out
    return out


def _edge_dist(x, y, P):
    best = 1e9
    for (x0, y0), (x1, y1) in zip(P, P[1:] + P[:1]):
        dx, dy = x1 - x0, y1 - y0
        t = max(0, min(1, ((x - x0) * dx + (y - y0) * dy) / (dx * dx + dy * dy or 1)))
        best = min(best, math.hypot(x - x0 - t * dx, y - y0 - t * dy))
    return best


def _free(x, y, q, clear=0):
    """Off the edges and off the fish by clear, so a particle placed here shows."""
    if not (10 + q <= x <= 990 - q and 10 + q <= y <= 986 - q):
        return False
    for P in (HEAD_F, CREST_F, BUST_F):
        if _inside(x, y, P) or (clear and _edge_dist(x, y, P) < q + clear):
            return False
    if (x - LURE_AT[0]) ** 2 + (y - LURE_AT[1]) ** 2 < (92 + q * .5 + clear) ** 2:
        return False
    return all((x - a) ** 2 + (y - b) ** 2 > (16 + q * .5 + clear) ** 2 for a, b in STALK_F)


def scatter(seed, n, where, rmin, rmax, gap=14, halo=1.0, clear=0):
    """n particles (x, y, r): where(rnd) proposes, the fish and the edges
    refuse; halo is how far a particle's glow reaches, in radii."""
    rr = random.Random(seed)
    out, tries = [], 0
    while len(out) < n and tries < 40000:
        tries += 1
        x, y = where(rr)
        q = rr.uniform(rmin, rmax)
        if not (10 + q * halo <= x <= 990 - q * halo and 10 + q * halo <= y <= 986 - q * halo) or not _free(x, y, q * halo, clear):
            continue
        if any((x - a) ** 2 + (y - b) ** 2 < (q + s + gap) ** 2 for a, b, s in out):
            continue
        out.append((x, y, q))
    return out


def ANYWHERE(r):
    return r.uniform(10, 990), r.uniform(10, 990)


def bubble(c, x, y, q):
    """An air bubble: a clear ring of ink, a pale inside and its gloss."""
    shape(c, ell(x, y, q, q, 0, 14), GLASS, [([(x + q * .2, y + q * .9), (x + q, y), (x + q * .6, y + q * .9)], '#a9d6e8')], max(7, q * .3))
    c.o.append(f'<path d="{d(curve(ell(x - q * .32, y - q * .34, q * .28, q * .19, -40), True))}" fill="#fff"/>')


# two columns rising, each bubble bigger than the one below: one up the
# right of the jaw, one up through the stalk's arch to the top
BUBBLE_COLS = [[(944, 742, 16), (926, 668, 22), (950, 580, 28), (930, 480, 36)],
               [(706, 284, 16), (684, 222, 22), (712, 120, 30), (680, 44, 26)],
               [(96, 520, 18), (120, 430, 24), (90, 330, 30), (118, 220, 36), (92, 100, 40)]]


def murk_bubbles(c, level):
    """A few big bubbles rising in two columns."""
    for col in BUBBLE_COLS:
        for x, y, q in col:
            if _free(x, y, q, 8):
                bubble(c, x, y, q)


def murk_marine_snow(c, level):
    """The deep's own weather: pale flakes falling, each trailing a short
    streak, all drifting the same way."""
    pts = scatter(31, 24, ANYWHERE, 8, 15, gap=44, halo=3.6, clear=12)
    rr = random.Random(5)
    for x, y, q in pts:
        L = q * 3.6
        w = q * .55
        c.o.append(f'<path d="{d([(x + w, y - w * .3), (x + L * .45 + 2, y - L), (x + L * .45 - 2, y - L), (x - w, y + w * .3)])}" fill="#eef3e2" opacity=".6"/>')
        P = [(x + math.cos(t) * q * rr.uniform(.75, 1.2), y + math.sin(t) * q * rr.uniform(.7, 1.1)) for t in [i * 1.05 for i in range(6)]]
        shape(c, P, '#eef3e2', [], max(5, q * .5))


PLANKTON = ('#9fe4ef', '#a9ecd2', '#f2b0d6')  # cyan, sea-green, pink


def murk_plankton(c, level):
    """Tinted specks of light drifting, thickest at the top right, each in
    its own faint glow."""
    pts = scatter(23, 22, lambda r: (r.uniform(480, 990), r.uniform(10, 560)), 6, 10, gap=22, halo=2.6, clear=12)
    pts += scatter(29, 15, ANYWHERE, 5.5, 9, gap=36, halo=2.6, clear=12)
    for i, (x, y, q) in enumerate(pts):
        col = PLANKTON[i % 3]
        g = c.id('pk')
        c.defs.append(f'<radialGradient id="{g}"><stop offset="0" stop-color="{col}" stop-opacity=".55"/><stop offset="1" stop-color="{col}" stop-opacity="0"/></radialGradient>')
        c.o.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{q * 2.6:.0f}" fill="url(#{g})"/>')
        c.o.append(f'<circle cx="{x:.1f}" cy="{y:.1f}" r="{q:.1f}" fill="{col}"/>')


def fish(c, x, y, L, a, body='#53697a', back='#33444f'):
    """A small fish in silhouette, L long, heading a degrees."""
    P = [(L * .5, 0), (L * .3, -L * .19), (-L * .1, -L * .22), (-L * .36, -L * .08), (-L * .52, -L * .24, 1), (-L * .58, 0), (-L * .52, L * .24, 1),
         (-L * .36, L * .08), (-L * .1, L * .2), (L * .3, L * .16)]
    shape(c, rot(P, x, y, a), body, [(rot([(L, -L), (L, -L * .04), (-L, -L * .02), (-L, -L)], x, y, a), back)], 7)
    ex, ey = rot([(L * .3, -L * .04)], x, y, a)[0]
    c.o.append(f'<circle cx="{ex:.1f}" cy="{ey:.1f}" r="{L * .07:.1f}" fill="#dfe8ee"/>')
    c.o.append(f'<circle cx="{ex + 1:.1f}" cy="{ey:.1f}" r="{L * .035:.1f}" fill="{INK}"/>')


# the school's place in the empty water above the crest and the stalk
SCHOOL = [(330, 66, 112, -4), (500, 46, 104, -6), (560, 104, 118, 3), (720, 54, 124, -2), (880, 82, 112, 4)]


def murk_fish_school(c, level):
    """A few fish in dark silhouette, crossing the top in one direction."""
    for x, y, L, a in SCHOOL:
        if _free(x, y, L * .3, 6):
            fish(c, x, y, L, a)


def murk_bloom(c, level):
    """The abyss lit up: magenta and cyan sparks in the water round it."""
    pts = scatter(47, 40, ANYWHERE, 5, 12, gap=22, halo=3.1, clear=12)
    cols = ('#e0479a', '#47c9e6')
    rr = random.Random(9)
    for i, (x, y, q) in enumerate(pts):
        col = cols[i % 2]
        g = c.id('bl')
        c.defs.append(f'<radialGradient id="{g}"><stop offset="0" stop-color="{col}" stop-opacity=".5"/><stop offset="1" stop-color="{col}" stop-opacity="0"/></radialGradient>')
        c.o.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{q * 3:.0f}" fill="url(#{g})"/>')
    for i, (x, y, q) in enumerate(pts):
        col = cols[i % 2]
        if rr.random() < .35:
            star4(c, x, y, q * 1.6, col, 5)
        else:
            c.o.append(f'<circle cx="{x:.0f}" cy="{y:.0f}" r="{q * .8:.1f}" fill="{col}"/>')
            c.o.append(f'<circle cx="{x - q * .15:.0f}" cy="{y - q * .15:.0f}" r="{max(2.2, q * .3):.1f}" fill="{lighten(col, .45)}"/>')


SONAR = (275, 352)  # the ping's source: behind the crown's back, in the final frame
SONAR_R = ((250, .6), (340, .45), (430, .32), (520, .2))  # radius, strength: fading outward


def murk_sonar(c, level):
    """A ping going out from behind the head: thin rings, fading as they
    spread, seen only in the water round the fish, never over the stalk
    or the lure."""
    k = c.id('sonar')
    stalk = d(STALK_F, False)
    c.defs.append(f'<mask id="{k}" maskUnits="userSpaceOnUse" x="0" y="0" width="1000" height="1000">'
                  '<rect x="14" y="14" width="972" height="970" fill="#fff"/>'
                  f'<circle cx="{LURE_AT[0]}" cy="{LURE_AT[1]}" r="122" fill="#000"/>'
                  f'<path d="{stalk}" fill="none" stroke="#000" stroke-width="70" stroke-linecap="round"/></mask>')
    c.o.append(f'<g mask="url(#{k})">')
    x, y = SONAR
    for r, o in SONAR_R:
        c.o.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="{INK}" stroke-width="11" opacity="{o * .4:.2f}"/>')
        c.o.append(f'<circle cx="{x}" cy="{y}" r="{r}" fill="none" stroke="{CYAN}" stroke-width="6" opacity="{o:.2f}"/>')
    c.o.append('</g>')


SLOTS = {
    'lure': {
        'bulb': lure_bulb,
        'lantern': lure_lantern,
        'crankbait': lure_crankbait,
        'starfish': lure_starfish,
        'light-bulb': lure_light_bulb,
        'skull-lamp': lure_skull_lamp,
        'disco-ball': lure_disco_ball,
        'black-pearl': lure_black_pearl,
    },
    'headwear': {
        'diving-mask': hat_diving_mask,
        'crab': hat_crab,
        'hermit-shell': hat_hermit_shell,
        'octopus': hat_octopus,
        'welder-mask': hat_welder_mask,
        'sea-urchin': hat_sea_urchin,
        'lighthouse': hat_lighthouse,
        'glass-dome': hat_glass_dome,
    },
    'murk': {
        'bubbles': murk_bubbles,
        'marine-snow': murk_marine_snow,
        'plankton': murk_plankton,
        'fish-school': murk_fish_school,
        'bloom': murk_bloom,
        'sonar': murk_sonar,
    },
}

LEVELS = {'lure': (0, 1, 2, 3, 4), 'headwear': (0, 1, 2, 3, 4), 'murk': (0,)}

# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow", "vtracer"]
# ///
"""Composes the splash's members, one whole figure per crew and level, from the layers,
and traces GAUDY's picture into the vector his melt runs on.

    uv run tools/splash.py [folder] [crew ...]
    uv run tools/splash.py painter

The splash shows one member of each crew, not a sale's, so it is art of its
own: splash/<crew>-<level>.webp, transparent, every layer of one fixed choice
at that level, an option's @level file from its level on, and no patch. It
reads the layers of the folder given (art/ by default), for every crew in
PICK or only those named, and keeps nothing else. Run it again whenever the
art changes.

`painter` traces his picture (brand/splash/painter.png) into splash/painter.svg,
which the campaign's splash shows in its place: crisp at any size, and the
same paint the page's simulated goo is inked in. Run it again if his picture
changes, and check the sources in web/src/campaign/melt.js still sit on his
drips' tips.
"""
import os
import re
import sys
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.join(HERE, '..')
FOLDER = sys.argv[1] if len(sys.argv) > 1 else 'art'
OUT = os.path.join(ROOT, 'splash')
PAINTER = os.path.join(ROOT, '..', '..', 'brand', 'splash', 'painter.png')
LEVELS = 5
# One member per crew, by slot; a slot left out is drawn empty. A picked slot
# or option the folder lacks stops the run.
PICK = {
    # Sepp: skin, outfit and its collar, a throw of acid, a chew, side-eye,
    # a flurry of snow, his felt hat
    'ibex': {'back': '0', 'outfit': 'jumper-teal', 'splat': 'spray', 'neck': '0', 'collar': 'jumper-teal',
             'chew': 'straw', 'head': '0', 'eyes': 'side-eye', 'snow': 'flurry', 'headwear': 'felt'},
    # Nix: skin, a wetsuit, a throw of acid, fangs, a stare, her bulb, the crab on her head
    'anglerfish': {'back': '0', 'outfit': 'wetsuit', 'splat': 'spray', 'head': '0', 'mouth': 'fangs',
                   'eyes': 'stare', 'lure': 'bulb', 'headwear': 'crab'},
}


def at(slot_dir, option, level):
    """The option's file for a level: its @k for the highest k up to the level, else its plain file."""
    best = None
    for name in os.listdir(slot_dir):
        m = re.fullmatch(re.escape(option) + r'(?:@(\d))?\.webp', name)
        if m and int(m[1] or 0) <= level and (best is None or int(m[1] or 0) > best[0]):
            best = (int(m[1] or 0), name)
    return best and os.path.join(slot_dir, best[1])


def compose(crew, pick):
    src = os.path.join(ROOT, FOLDER, crew)
    slots = sorted(d for d in os.listdir(src) if re.fullmatch(r'\d+-\w+', d))
    # a folder half rendered would give a headless member: refuse it
    missing = set(pick) - {d.split('-', 1)[1] for d in slots}
    if missing:
        sys.exit(f'{FOLDER}/{crew} has no slot {", ".join(sorted(missing))}')
    for level in range(LEVELS):
        canvas = None
        for d in slots:
            option = pick.get(d.split('-', 1)[1])
            path = option and at(os.path.join(src, d), option, level)
            if not path:
                # a slot that starts later (the splat) is empty before its level
                if option and not any(n.startswith(option) for n in os.listdir(os.path.join(src, d))):
                    sys.exit(f'{FOLDER}/{crew}/{d} has no option {option}')
                continue
            layer = Image.open(path).convert('RGBA')
            canvas = canvas or Image.new('RGBA', layer.size)
            canvas.alpha_composite(layer)
        canvas.save(os.path.join(OUT, f'{crew}-{level}.webp'), quality=90, method=6)
        print(f'splash/{crew}-{level}.webp {canvas.size[0]}x{canvas.size[1]}')


def painter():
    import vtracer
    trace = vtracer.Config.poster()
    trace.color_precision, trace.filter_speckle, trace.layer_difference = 6, 4, 16
    trace.mode, trace.path_precision = 'spline', 1
    out = os.path.join(OUT, 'painter.svg')
    vtracer.convert_file(PAINTER, out, trace)
    with open(out) as f:
        svg = f.read()
    # in his picture's pixels, scaling to the box it is shown in
    svg = svg.replace('width="1536" height="864"', 'viewBox="0 0 1536 864"', 1)
    with open(out, 'w') as f:
        f.write(svg)
    print(f'splash/painter.svg {len(svg) // 1024} KB, {svg.count("<path")} paths')


os.makedirs(OUT, exist_ok=True)
if sys.argv[1:2] == ['painter']:
    painter()
else:
    for crew in sys.argv[2:] or PICK:
        compose(crew, PICK[crew])

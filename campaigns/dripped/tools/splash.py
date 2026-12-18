# /// script
# requires-python = ">=3.11"
# dependencies = ["pillow"]
# ///
"""Composes the splash's ibex, one whole figure per level, from the layers.

    uv run tools/splash.py [art-next]

The splash shows one member, not a sale's, so it is art of its own:
splash/ibex-<level>.webp, transparent, every layer of one fixed choice at
that level, an option's @level file from its level on. It reads the layers
of the folder given (art/ by default) and keeps nothing else.
"""
import os
import re
import sys
from PIL import Image

HERE = os.path.dirname(os.path.abspath(__file__))
ROOT = os.path.join(HERE, '..')
SRC = os.path.join(ROOT, sys.argv[1] if len(sys.argv) > 1 else 'art', 'ibex')
OUT = os.path.join(ROOT, 'splash')
LEVELS = 5
# one ibex: skin, outfit and its collar, a throw of acid, a chew, eyes, a hat
PICK = {'back': '0', 'outfit': 'jumper-teal', 'splat': 'spray', 'neck': '0', 'collar': 'jumper-teal',
        'chew': 'straw', 'head': '0', 'eyes': 'deadpan', 'headwear': 'felt'}

def at(slot_dir, option, level):
    """The option's file for a level: its @k for the highest k up to the level, else its plain file."""
    best = None
    for name in os.listdir(slot_dir):
        m = re.fullmatch(re.escape(option) + r'(?:@(\d))?\.webp', name)
        if m and int(m[1] or 0) <= level and (best is None or int(m[1] or 0) > best[0]):
            best = (int(m[1] or 0), name)
    return best and os.path.join(slot_dir, best[1])

os.makedirs(OUT, exist_ok=True)
slots = sorted(d for d in os.listdir(SRC) if re.fullmatch(r'\d+-\w+', d))
for level in range(LEVELS):
    canvas = None
    for d in slots:
        option = PICK.get(d.split('-', 1)[1])
        path = option and at(os.path.join(SRC, d), option, level)
        if not path:
            continue
        layer = Image.open(path).convert('RGBA')
        canvas = canvas or Image.new('RGBA', layer.size)
        canvas.alpha_composite(layer)
    canvas.save(os.path.join(OUT, f'ibex-{level}.webp'), quality=90, method=6)
    print(f'splash/ibex-{level}.webp')

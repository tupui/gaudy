# /// script
# requires-python = ">=3.11"
# ///
"""Lays the layers build_layers.py cut out into art/, by crew and slot.

    uv run tools/lay_out.py

The first art has three acid states; the campaign has five levels. Acid 0
is Clean (level 0), acid 1 is Splashed to Soaked (from level 1), and the
melted skin 5 is Molten, which art.toml sets as the skin from level 4. The
splat shows from level 1. The Ledge Saints (s-*) stay in layers/ for later.
"""
import os
import re
import shutil

HERE = os.path.dirname(os.path.abspath(__file__))
LAYERS = os.path.join(HERE, '..', 'layers')
ART = os.path.join(HERE, '..', 'art')
CREWS = {'h': 'ibex', 'f': 'anglerfish'}
SLOTS = {'back': '10-back', 'wear': '20-outfit', 'splat': '30-splat', 'neck': '40-neck',
         'collar': '50-collar', 'head': '60-head', 'hat': '70-headwear'}
SKIN = lambda n: 'melted' if n == '5' else n

def place(name):
    """The art/ path of a layer, or None for one that is not laid out."""
    crew, rest = name.split('-', 1)
    if crew not in CREWS:
        return None
    if m := re.fullmatch(r'(back|neck)(\d)', rest):
        slot, option = m[1], SKIN(m[2])
    elif m := re.fullmatch(r'head(\d)-(\d)', rest):
        slot, option = 'head', SKIN(m[1]) + ('@1' if m[2] == '1' else '')
    elif m := re.fullmatch(r'(wear|collar|hat)-(\w+)', rest):
        slot, option = m[1], m[2]
    elif rest == 'splat':
        slot, option = 'splat', 'splat'
    else:
        raise SystemExit(f'no slot for {name}')
    return os.path.join(CREWS[crew], SLOTS[slot], option + '.webp')

for crew in CREWS.values():
    shutil.rmtree(os.path.join(ART, crew), ignore_errors=True)
count = 0
for file in sorted(os.listdir(LAYERS)):
    if not file.endswith('.webp') or not (to := place(file[:-5])):
        continue
    os.makedirs(os.path.dirname(os.path.join(ART, to)), exist_ok=True)
    shutil.copyfile(os.path.join(LAYERS, file), os.path.join(ART, to))
    count += 1
print(count, 'layers into art/')

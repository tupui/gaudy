"""Chews by level from the real art/ibex layers: one row per chew, a column per level.

    uv run --with pillow python tools/studio/chews_sheet.py art/ibex tools/studio/sheets/ibex-chews.png
"""
import os, sys, tomllib
from PIL import Image, ImageDraw, ImageFont
R = sys.argv[1]; OUT = sys.argv[2]
cfg = tomllib.load(open(os.path.join(R, 'art.toml'), 'rb'))
BG = cfg['background']
def bg(level, i):
    keys = sorted(int(k) for k in BG)
    k = max(x for x in keys if x <= level)
    return BG[str(k)][i % len(BG[str(k)])]
def layer(slot, stem, level):
    for lv in range(level, -1, -1):
        p = os.path.join(R, slot, f'{stem}@{lv}.webp' if lv else f'{stem}.webp')
        if os.path.exists(p): return Image.open(p).convert('RGBA')
    return None
S, PAD, LAB = 240, 8, 22
chews = ['edelweiss', 'gentian', 'alpenrose', 'arnica', 'pasqueflower', 'pine', 'barley', 'straw']
outfits = ['jumper', 'hoodie-olive', 'rope', 'puffer-orange', 'jumper-teal', 'puffer-plum', 'hoodie', 'rope']
LV = ['Clean', 'Splashed', 'Dripping', 'Soaked', 'Molten']
W = 5 * (S + PAD) + PAD; H = len(chews) * (S + LAB + PAD) + PAD + 40
sheet = Image.new('RGB', (W, H), '#1b1d1a'); d = ImageDraw.Draw(sheet)
try: f = ImageFont.truetype('/System/Library/Fonts/Menlo.ttc', 15)
except Exception: f = None
d.text((PAD, 12), 'IBEX · CHEWS BY LEVEL · gripped at the lips', fill='#c6ff1a', font=f)
for r, ch in enumerate(chews):
    skin = r % 5; out = outfits[r]
    for lv in range(5):
        im = Image.new('RGBA', (900, 900), bg(lv, r + lv))
        for slot, stem in [('10-back', skin), ('20-outfit', out), ('30-splat', 'spray'), ('40-neck', skin), ('50-collar', out),
                           ('55-chew', ch), ('60-head', skin), ('62-eyes', ['scowl', 'side-eye', 'one-brow', 'wink', 'wide-awake'][r % 5])]:
            if slot == '30-splat' and lv == 0: continue
            L = layer(slot, str(stem), lv)
            if L: im.alpha_composite(L)
        x = PAD + lv * (S + PAD); y = 40 + r * (S + LAB + PAD)
        sheet.paste(im.convert('RGB').resize((S, S), Image.LANCZOS), (x, y))
        d.text((x, y + S + 3), f'{ch} / {LV[lv]}', fill='#d8dde6', font=f)
sheet.save(OUT); print(OUT, sheet.size)

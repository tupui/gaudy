# /// script
# requires-python = ">=3.11"
# dependencies = ["numpy", "pillow", "playwright"]
# ///
"""Renders the studio's crews into art/, in the layout the build reads.

    uv run tools/studio/render.py              # every layer of both crews
    uv run tools/studio/render.py ibex         # one crew, its folder cleaned first
    uv run tools/studio/render.py ibex 60-head # only what matches

Each layer is drawn on a 1000-unit frame and rasterised by Chrome straight at
SIZE px, then saved as lossless WebP: no resampling, no lossy fringe on the
alpha. art.toml comes from tools/studio/<crew>.toml.
"""
import io
import os
import shutil
import sys

from PIL import Image
from playwright.sync_api import sync_playwright

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, HERE)
import angler  # noqa: E402
import ibex  # noqa: E402
import last_hut  # noqa: E402

SIZE = 900
ART = os.path.normpath(os.path.join(HERE, '..', '..', 'art'))
CREWS = {'ibex': last_hut, 'anglerfish': angler}


def main(filters):
    jobs = []
    for crew, mod in CREWS.items():
        if filters and filters[0] in CREWS and crew != filters[0]:
            continue
        rest = [f for f in filters if f not in CREWS]
        root = os.path.join(ART, crew)
        if not rest:  # a whole crew: start it clean
            shutil.rmtree(root, ignore_errors=True)
        os.makedirs(root, exist_ok=True)
        shutil.copyfile(os.path.join(HERE, crew + '.toml'), os.path.join(root, 'art.toml'))
        for slot, stem, doc in mod.layers():
            if rest and not any(f in f'{slot}/{stem}' for f in rest):
                continue
            jobs.append((os.path.join(root, slot, stem + '.webp'), doc.svg(SIZE)))
    with sync_playwright() as p:
        b = p.chromium.launch(channel=os.environ.get('BROWSER_CHANNEL', 'chrome'))
        pg = b.new_page(viewport={'width': SIZE, 'height': SIZE})
        for out, svg in jobs:
            pg.set_content('<style>html,body{margin:0;background:transparent}svg{display:block}</style>' + svg)
            im = Image.open(io.BytesIO(pg.screenshot(omit_background=True))).convert('RGBA')
            os.makedirs(os.path.dirname(out), exist_ok=True)
            im.save(out, lossless=True, quality=100, method=int(os.environ.get("WEBP_METHOD", "6")))
        b.close()
    total = sum(os.path.getsize(os.path.join(d, f)) for d, _, fs in os.walk(ART) for f in fs if f.endswith('.webp'))
    print(len(jobs), 'layers;', total // 1024, 'KB in art/')


if __name__ == '__main__':
    main(sys.argv[1:])

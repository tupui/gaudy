# The studio: what draws the NFT art

The scripts here draw `art/`, in the layout the build reads:
`<crew>/NN-slot/<option>[@level].webp` plus `<crew>/art.toml`. Every layer is
900 px, lossless WebP and transparent. `sheets/` holds contact sheets drawn
through the page's own `token.js` with the patch font; it is not part of
the art, nor committed.

Any change to `art/` changes its manifest's hash, which the NFT contract
freezes at its first mint. It reaches the running contract by an upgrade in
place (`RUNBOOK.md`, An upgrade while the campaign runs).

## Rebuild and check

```bash
cd campaigns/dripped
uv run tools/studio/render.py           # both crews, each cleaned first: not while another session works on one
uv run tools/studio/render.py ibex      # one crew, its folder cleaned first
uv run tools/studio/check.py            # pixel checks, then the contact sheets, both crews
uv run tools/studio/check.py ibex --no-sheets   # one crew
uv run --with pillow python tools/studio/chews_sheet.py art/ibex tools/studio/sheets/ibex-chews.png
```

`chews_sheet.py` draws every chew from the real layers. `flair_proof.py`
draws the eyes and horns straight from code, without rendering.

`check.py` fails on any layer with alpha in the 4 px band at the top, left or
right edge, alpha on the bottom edge outside `20-outfit`, a layer of another
size, and on any slot above the patch's `order` covering the patch box, which
must also sit on opaque cloth on every outfit.

## The ibex (Last Hut)

Drawn by `last_hut.py` on `hut_rig.py`, with `tools/hut.py` and
`tools/ink.py`'s brush. What holds:

- **Whole.** The figure is scaled to 0.87 about the bottom centre and the far
  horn curls lower, so no layer reaches the top, left or right edge.
- **Crisp.** Each layer is drawn on the 1000-unit frame and rasterised by
  Chrome straight at 900 px, then saved lossless: no resampling and no lossy
  fringe on the alpha.
- **Seams.** The upper layer always carries the ink at a seam. The chew sits
  under the head so the lips grip the stem; collars wrap the neck and stop
  above the patch.
- **Traits, each a slot of its own,** so every option fits every skin:
  - `62-eyes`: side-eye, one-brow, scowl, snow-glare, wide-awake, old-timer,
    wink, and frostbit, from Soaked. No eye is a round eye cut by a flat lid
    (`PLAN.md`'s IP note on BAYC's bored eye). Lids and brows are a
    translucent dark over any fur. From Soaked the near eye glows,
    at Molten both.
  - `65-horn`: tally, brass-rings, trail-blaze, cowbell, sling,
    prayer-flags, gilded; two horns in five are bare.
  - `55-chew`: straw, barley, pine, arnica, gentian, alpenrose,
    pasqueflower, and the edelweiss, for a legendary word. Burnt at Molten.
  - `15-gear`: ice-axe, rope-coil, skis, over the right shoulder.
  - `63-scars`: stitched, plaster, brow-cut, claw, split-lip, nosebleed.
  - `66-snow`: snowcap, flurry, blizzard.
  - Scars and snow sit above the head but have a version per level, masked
    by that level's pour (`grit.under_acid`), so the goo runs over the
    blood and the snow. For one mask to fit every skin, the crown and chin
    pour alike on all skins; only the horn's drips vary.
- **Outfits**: jumper, jumper-teal, puffer-orange,
  puffer-plum, rope, hoodie, hoodie-olive. None is lime: the acid would
  vanish on it.
- **The acid** is poured the way `hut.py` poured it (`ink.goo`: a thick cap,
  long drips with a shaded side and a gloss streak, drops in the air;
  `ink.splat` star bursts with runs): a gob on the horn at Splashed, the horn
  running at Dripping, crown and horn soaked at Soaked, and at Molten the
  ibex has turned fully green, goo off the chin and ears.
- **Backgrounds**: the hut's dry colours at Clean; lime, orange, bone and
  black from Splashed; a green Molten never on lime.

## The anglerfish (Bottom Feeders)

Drawn by `angler.py`, with `anglerfish.toml`: its notes are in
[README-anglerfish.md](README-anglerfish.md).

## Proof

- `check.py ibex`: 223 layers, every one 900 px, with none in the 4 px band
  at the top, left or right. Only `20-outfit` meets the bottom, and nothing
  above the patch covers it.
- `art/` is this set: the build's `folder.rs` validates it and hashes its
  manifest, and the page, the server and the splash draw from it.
- No file name or source holds a word in `campaigns/deny.txt`.
- Every ibex layer (223) is a 900 × 900 RGBA WebP holding one `VP8L` chunk:
  lossless, nothing lossy.
- The odds in `PLAN.md` were checked with up to 200,000 draws through
  `Crew::draw`; the sheets deal slots by hand and say nothing of rarity.

## What is left, and what to know

- **IP.** A fully green melting Molten echoes MAYC, as `PLAN.md` warns. The
  owner chose it. No eye is half-lidded. A trademark
  search on the trait names is still to do.
- **Rarity** is set in `ibex.toml` and `anglerfish.toml`, which `render.py`
  copies over each crew's `art.toml`: change them there, never in `art/`
  alone. `none` is a weight beside the options, and `needs` gates a piece by
  level or tier. What makes a piece rare, and the odds, are in `PLAN.md` (Luck).

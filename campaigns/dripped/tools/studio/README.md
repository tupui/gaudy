# The studio: what draws the NFT art

The scripts here draw `art/`, in the layout the build reads:
`<crew>/NN-slot/<option>[@level].webp` plus `<crew>/art.toml`. Every layer is
900 px, lossless WebP and transparent. `sheets/` holds contact sheets drawn
through the page's own `token.js` with the patch font; it is not part of
the art, nor committed.

Any change to `art/` changes its manifest's hash, which the NFT contract
freezes at its first mint: it then needs a fresh contract
(`bun scripts/campaign-deploy.ts testnet`).

## Rebuild and check

```bash
cd campaigns/dripped
uv run tools/studio/render.py           # both crews, each cleaned first: not while another session works on one
uv run tools/studio/render.py ibex      # one crew, its folder cleaned first
uv run tools/studio/check.py            # pixel checks, then the contact sheets, both crews
uv run tools/studio/check.py ibex --no-sheets   # one crew
uv run --with pillow python tools/studio/chews_sheet.py art/ibex tools/studio/sheets/ibex-chews.png
```

`chew_proof.py` is the chew artist's own proof, with outfits and faces
since dropped; `chews_sheet.py` replaces it, drawn from the real layers.

`check.py` fails on any layer with alpha in the 4 px band at the top, left or
right edge, alpha on the bottom edge outside `20-outfit`, a layer of another
size, and on any slot above the patch's `order` covering the patch box, which
must also sit on opaque cloth on every outfit.

## The ibex (Last Hut)

The owner's verdict on the first redraw was that the original `hut.py`
ibexes were cooler: their fit, detail and expressions. So the ibex is now
the original drawing (`tools/hut.py`, `tools/ink.py`, ported in
`tools/studio/hut_rig.py`), with the same brush, long deadpan head, fur
hatching, freckled muzzle and wrapped collars. What changed:

- **Whole.** The figure is scaled to 0.87 about the bottom centre and the far
  horn curls lower, so no layer reaches the top, left or right edge.
- **Crisp.** Each layer is drawn on the 1000-unit frame and rasterised by
  Chrome straight at 900 px, then saved lossless: no resampling and no lossy
  fringe on the alpha.
- **Seams.** The upper layer always carries the ink at a seam. The chew sits
  under the head so the lips grip the stem; collars wrap the neck and stop
  above the patch.
- **New traits, each a slot of its own,** so every option fits every skin:
  - `62-eyes`: side-eye, one-brow, scowl, snow-glare, wide-awake, old-timer,
    wink, and frostbit, rare. No eye is a round eye cut by a flat lid
    (`PLAN.md`'s IP note on BAYC's bored eye). Lids and brows are a
    translucent dark over any fur. From Soaked the near eye glows,
    at Molten both.
  - `65-horn`: tally, brass-rings, trail-blaze, cowbell, sling,
    prayer-flags, gilded; two horns in five are bare.
  - `55-chew`: straw, barley, pine, arnica, gentian, alpenrose,
    pasqueflower, and the edelweiss, rare. Burnt at Molten.
  - `15-gear`: ice-axe, rope-coil, skis, over the right shoulder.
  - `63-scars`: stitched, plaster, brow-cut, claw, split-lip, nosebleed.
  - `66-snow`: snowcap, flurry, blizzard.
  - Scars and snow sit above the head but have a version per level, masked
    by that level's pour (`grit.under_acid`), so the goo runs over the
    blood and the snow. For one mask to fit every skin, the crown and chin
    pour alike on all skins; only the horn's drips vary.
- **Outfits** from the original sheet: jumper, jumper-teal, puffer-orange,
  puffer-plum, rope, hoodie, hoodie-olive. The lime puffer is out: the acid
  vanished on it.
- **The acid** is poured the way `hut.py` poured it (`ink.goo`: a thick cap,
  long drips with a shaded side and a gloss streak, drops in the air;
  `ink.splat` star bursts with runs): a gob on the horn at Splashed, the horn
  running at Dripping, crown and horn soaked at Soaked, and at Molten the
  ibex has turned fully green, goo off the chin and ears.
- **Backgrounds**: the hut's dry colours at Clean; lime, orange, bone and
  black from Splashed; a green Molten never on lime.

## The anglerfish (Bottom Feeders)

Redrawn in `tools/studio/angler.py` on `pen.py` before the owner's verdict on
the ibex. Its own session now owns `art/anglerfish/`, `angler.py` and
`anglerfish.toml`, and writes this section.

## Reviews

Three passes per round: an illustrator (line, form, seams), an art director
(traits, fit, the patch, IP) and a degen collector (the 240 px grid, the
wallet thumbnail, what reads as premium).

- **Rounds 1 and 2** (subagents, on the first redraw): whole figures,
  crisp edges and the patch passed. All three asked for stronger faces and
  bolder acid.
- **The owner** overruled the redraw: the original Last Hut ibex was cooler
  in its fit, detail and expressions. Eye variants were too alike, and horns
  needed decorating. The edelweiss should be rare and the chew must meet the
  mouth cleanly. The soak needed the original thick goo, a fully green Molten
  and punchy backgrounds. "This can go harder": scars, ropes, ice axes, snow,
  blood.
- **Two artist subagents** drew the eyes and horn decorations (`flair.py`)
  and the chews (`chew.py`). Both stopped on a usage limit after their work
  was saved; it was reviewed and kept.
- **Round 3** (explicit passes; subagents are out until the usage limit
  resets on Dec 21): three separate reads of the final sheets.
  - Illustrator (all five level sheets, faces at 900 px): the seams hold in
    every sampled combination. Two defects were found and fixed. At Molten
    the lime goo vanished on lime fur, so the fur is now a deeper toxic green
    (`hut_rig.MOLTEN #6fa524`). Scars and snow were drawn over the goo; they
    are now masked under each level's pour. The cost: crown drips are the
    same on every skin, so Molten ibexes pour alike, and only the horn's
    drips tell them apart.
  - Art director (the three 600 px cards): each eye reads differently, the
    chew sits in the lips, gear stays behind the shoulder, and snow and
    collars leave the patch clear (checked by pixel). The headlamp's beam and
    the goggles sit over the goo, as headwear should.
  - Collector (the 120 px wallet grid): Soaked and Molten sell; Molten on
    orange and black is the strongest tile. Clean, Splashed and Dripping are
    hard to tell apart at 120 px except by background: the horn gob and the
    thin crown band need a closer look. Would ship; a bolder Splashed gob is
    the first thing to try if the owner wants the early levels to read.
- **Round 4, the lids** (the owner: find more unique lids that are still
  cool). The old deadpan and side-eye both had a flat lid across the eye,
  which reads as BAYC's bored eye. Seven candidates were drawn on real
  ibexes and laid out at 120 px beside the other eyes
  (`sheets/ibex-eyes-tried.png`). Frostbit replaces deadpan, and side-eye
  keeps its name and glance under a new hooded lid
  (`sheets/ibex-eyes.png`). The rejects: a crescent smug squint (looked
  queasy), a flat lower lid (the same flat cut turned upside down, read as an
  eye-roll), eye-black stripes (read as a moustache), a goggle tan (read as
  ghost glasses) and a liner wing (too thin to see).
  - Illustrator: frostbit's rime rides the lid on every skin, with a
    jagged edge and fat icicles in front of the pupil. From Soaked its
    icicles freeze acid green, and the white rime still reads over the goo.
    At 120 px the icicles go but the white lid carries it. Side-eye's lid
    breaks at a corner and cuts down across the glance under a dark hood. The
    corner shows from about 300 px; at 120 px it reads as a heavy slanted
    hood.
  - Art director: no eye left is a round eye cut flat. Side-eye's slant
    runs the other way from scowl's, so it reads sly, not angry. Two more
    lids came close and were opened: old-timer's came down to the middle of
    the eye, so now only its outer corners droop, under the white brows; and
    one-brow's screwed-down far eye had an almost flat top, so it is now an
    arched squint. Snow-glare's slits are arched squints, with both lids
    closing.
  - Collector: frostbit is the eye you notice in a wallet grid: a white lid
    at 120 px, of the mountain, worth its 6 in 100. Side-eye is a solid
    common, not a showpiece.
  - The contact sheets deal every slot to every card, so they show far more
    scars, gear and snow than a mint will (see What is left).

## Proof

- `check.py ibex`: 223 layers, every one 900 px, with none in the 4 px band
  at the top, left or right. Only `20-outfit` meets the bottom, and nothing
  above the patch covers it.
- The build's `folder.rs` reads the set (`art` copied into a scratch
  repository as `art/`): it validates and hashes the manifest.
- No file name or source holds a word in `campaigns/deny.txt`.
- `art/` is byte-identical to before this work.
- Round 4 rendered only `62-eyes`. The eyes it did not change came out
  byte-identical, so the shared eyeball code (`flair._iris`) draws as before.
- Every ibex layer (223) is a 900 × 900 RGBA WebP holding one `VP8L` chunk:
  lossless, nothing lossy.
- Not exercised: real draws through `Crew::draw` with the new weights (the
  sheets deal slots by hand), and the page itself running on `art`.

## What is left

- **Replacing `art/`** needs a fresh testnet NFT contract, since the manifest
  hash changes. Copy without `sheets/` and this README.
- **IP.** A fully green melting Molten echoes MAYC, as `PLAN.md` warns. The
  owner chose it. No eye is half-lidded any more (Round 4). Sepp on the
  campaign's splash is drawn from `art/`, not from this set, so he keeps the
  old look until `art/` is replaced and `tools/splash.py` is run again.
  A trademark search on the trait names is still to do.
- **The page** needs no change: `token.js` takes the patch's place and
  every slot from the manifest, so the new slots and the patch's new place
  (`at=[740,956,-3]`) come with the art.
- **Rarity** is set by the `none` and weight tables in `ibex.toml`, where
  `none` is a weight beside the options. As set: a chew 83%, a horn
  decoration 60%, headwear 50%, gear 44%, scars 40%, snow 31%. About three
  in four ibexes carry at least one of gear, scars or snow. Tune it once a
  mint's worth of draws can be sampled.

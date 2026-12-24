# Bottom Feeders: the anglerfish redraw

The anglerfish crew (`anglerfish/`), redrawn from the original `tools/feeders.py`
the owner liked, to the ibex's bar, and critiqued three times. It is drawn by `tools/studio/angler.py` on `feeder_rig.py` and three trait modules
(`feeder_face.py`, `feeder_kit.py`, `feeder_lure.py`), with `anglerfish.toml`.
Render it alone:

    uv run tools/studio/render.py anglerfish     # cleans and renders art/anglerfish only
    uv run tools/studio/check.py anglerfish

Proofs straight from code, without rendering: `uv run tools/studio/feeder_proof.py out.png <slot> [option]`,
`skins`, `all`, `--check <slot>`.

## Critique, round 1 (the first full render)

Three critics, read only: a degen collector, an illustrator, the character
designer. They agreed on most of it:

1. **Molten is one flat lime blob.** The body was painted the acid's own lime, so the
   drips read only by their outlines and the five skins became one. The ibex keeps a
   mid-green body under lime drips. (All three.)
2. **Eye traits vanish from Soaked on**: every near eye became the same black socket
   with a lime ring. (All three.)
3. **Every mouth is the same gape**: fangs, snaggle, clamped, knocked-out, gulp read as
   one snarl at 120 px. (All three.)
4. **`squint` (and `side-eye`) drawn with a flat upper lid across the eye: the bored
   half-lid.** The one real Ape flag. (All three.)
5. **The eyes sit in a thick dark ring and read as goggles or monocles**, `milky` most of all.
6. **Lures too small**, and at Soaked and Molten every lure turned into the same
   lime ring. `black-pearl` read as a cartoon bomb, `disco-ball` as a grey dot.
7. **Murk drawn over the faces**: plankton rings read as a rash, and look like the photophore mark.
8. **Splashed barely touched**: Clean and Splashed differed only by background.
9. **Dripping too close to Soaked**, and the Soaked cap merges with a lime background.
10. **Background clashes**: the midnight skin and dark outfits on the navy background,
    yellow oilskin on lime.
11. **Options that misread**: scuba-tank as a fire extinguisher, hooked and lamprey as
    brown worms, tackle-snag's bead as an earring drop, barreleye as a grey rivet, the
    welder-mask as a bowler hat, the diving-mask too small, the sea-urchin lost in the
    spines, the glass-dome a hairline with a tint seam, the hard-hat too small on the
    pale skin, sonar as cables, tangle and stitches too thin at 120 px, bite as a rash.
12. **The finish is below the ibex**: no form shading on the head, flat teeth.
13. **The splash sheet (`bare`) swaps traits between frames**; the ibex's keeps one draw.

Liked by all: crab, octopus, barnacle-denim, kraken-arm, lighthouse, throat-glow,
catch, coral-growth, the lantern and skull lures, Clean and Splashed overall.

What round 1 changed:

- **Rig (`feeder_rig.py`).**
  - Molten is now the ibex's toxic green (`hut_rig.MOLTEN`) tinted 20 % toward the skin, under lime drips, with the skin's pattern kept on it.
  - Molten has fewer, fatter crown and jaw runs.
  - Splashed has a real puddle with four runs, a falling drop and a bubble.
  - The socket rings are thinner.
  - A rim light on the head's back and crown.
- **Murk** is now slot 03, behind the fish (the ibex's snow stays in front, but snow is sparse; plankton and bubbles over a face read as a rash).
- **Backgrounds.**
  - Clean: the lilac (next to BAYC's purple) became straw `#d9c45e`.
  - Splashed on: the navy that swallowed the midnight skin and the dark outfits became hot pink `#ff4f9a`.
  - Soaked on: no lime, since the cap melts into it. Navy comes back at Soaked and Molten, where the fish is lit or green.
- **Face (`feeder_face.py`).**
  - No eye has a flat upper lid any more: `squint` is a lower lid rising as a crescent, `side-eye` has no lid, just the pupils pinned in the back corner under a cocked brow.
  - The eyes are 1.2–1.3× bigger, with thin ink edges, and carry their character outside the disc too (brows, creases).
  - Each eye keeps its own shape lit at Soaked and Molten: the white and iris glow acid, nothing turns into a black socket.
  - `milky` is a cloud, not a lens; `barreleye` is a tall green glass dome with a tube eye.
  - Mouths now have their own silhouettes: `clamped` shut between fleshy lips, `gulp` and `throat-glow` with the jaw dropped, `snaggle` gapped with a jutting tusk, `knocked-out` with the front gap and a tumbling tooth.
  - Teeth got a shade side and a gum root, and Molten's mouth ropes are down to three short ones.
- **Kit (`feeder_kit.py`).**
  - `scuba-tank` is steel, with a band, a regulator and hose to a second stage by the jaw, and a harness.
  - `hooked` is a steel J with a barb and a taut line; `lamprey` sits on the cheek with its toothed sucker disc and gill holes.
  - `bite` is now a ring of punctures; `tangle` and `stitches` are bold enough for 120 px.
  - From Soaked the marks stay whole in their own colours, with goo over them.
  - The oilskin has a darker shade and seams so it holds on lime, and the dark outfits have a light edge.
- **Lure (`feeder_lure.py`).**
  - The lures are 1.7× bigger, clear of the far eye.
  - Each lure keeps its body's colour at every level; only its light turns acid. `bulb` (a teardrop) and `light-bulb` (a globe on a screw base) differ in shape.
  - `black-pearl` has gold claws and a violet sheen; `disco-ball` has tiles and glints.
  - The hats keep their colours under the drips. The `glass-dome` tint is clipped to the dome, with a thicker rim, cyan tint, reflections and a brass ring.
  - `welder-mask` is a big flipped-up steel visor; `diving-mask`, `hard-hat` and `sea-urchin` are bigger or brighter.
  - Murk is placed only around the fish: plankton as pale specks, sonar as rings from the corner, bloom fuller.

Declined in round 1, and why:

- **No skin × background or outfit × background exclusions.** The draw (`crates/nft/folder.rs`) has per-level colour lists and nothing that excludes a pair. Fixed in paint instead: the rim light, the palette, and a darker shade on the oilskin.
- **The 8 % shrink for a less crowded top.** FIT stays .9, close to the ibex's .87, because the patch's place on the cloth depends on it. The crowded top is eased instead by moving the murk behind and keeping the lure clear of the far eye.
- **The `bare` sheet's swap** came from `check.py` (shared), not the art. Its member was dealt from option lists that grow when level-gated options open at Dripping. The ibex session fixed it: the sheet now lays one draw through all five levels.

## Critique, round 2 (after round 1's fixes)

Two critics read the sheets cold (a collector and an illustrator who had not seen
round 1); the designer checked its own round-1 list (7 fixed, 4 partly fixed).
What they caught:

1. **`tangle` read as an eyepatch strap**: a white line across one eye with a bobber
   off it (two critics, independently). The banned list's cue, which round 1 missed.
2. **`squint` still a half-shut eye**: the lower lid was a near-straight chord across
   60 % of the eye. (All three.)
3. **Molten olive and drab**, the five skins merging, and Soaked to Molten only a
   recolour. The ibex adds curtains of drips at Molten.
4. **Eyes at Soaked and Molten lost their focal point**, and the rule was not the same
   for every eye.
5. **The lure glow a dark coin** on black and navy: a mid colour at low opacity.
6. **Headwear creatures buried by the acid** (the crab as claw twigs, the octopus a blob).
7. **`welder-mask` a toaster or VR visor**, its slit glowing a green only acid may have.
8. **The straw Clean background swallowed the yellow oilskin** (and sat near BAYC's yellow).
9. **The navy skin on the navy background** at Soaked; the orange octopus and red crab on orange.
10. **Lines through the mouth read as cracks** (hook line, regulator hose, tackle zigzag); `bite` read as extra eyes; murk crowds the outline; `sonar` invisible at 120 px; `milky` still a monocle; `barreleye` a jar; `throat-glow` louder than the lure.
11. **`hard-hat` filler**, off-theme for the deep (the collector).

What round 2 changed:

- **Rig.**
  - Molten: each skin turns a green of its own family (retuned in round 3), under the ibex's heavier curtain again.
  - The splats are inked, so they hold on lime.
  - Clean keeps five backgrounds, the straw dropped; Soaked has no navy.
- **`hard-hat` became `hermit-shell`**: a whelk worn as a helmet, its crab's eyes and claw peeking out (the designer's call).
- **Face.**
  - `squint` became a one-eyed wince: the near eye squeezed shut in a ^ crease with crow's feet, the far eye wide open. No lid crosses an open eye anywhere in the set.
  - One rule for the eyes: a dark pupil at every level, Soaked tints the white, Molten lights the iris, and each option keeps its own shape and colours as rims.
  - `milky` a cloudy film with no glint; `barreleye` a clear dome with an amber tube; `stare` alarmed brows.
  - `fangs` long glassy needles in an underbite; `snaggle` yellowed with a tusk over the lip; `clamped` with fangs crossing outside the lips.
  - `tackle-snag` a crankbait hung on a tooth; `catch` a barred mackerel; `throat-glow` quieter, behind full teeth.
  - Dripping drools off the teeth.
- **Kit.**
  - `tangle` wraps the chin in hi-vis orange line to a bobber on the collar, nowhere near the eyes.
  - `hooked`'s line is the same orange.
  - `bite` an open crescent of punctures; the regulator hose clear of the mouth.
  - `coral-growth` breaks the head's outline.
  - Fewer, bigger barnacles.
- **Lure.**
  - The glows are a light tint fading out, so they read as light on black and navy.
  - The crab and octopus keep their bodies whole to Molten under a cap of drips, and are inked so they hold on orange.
  - `welder-mask` a flipped-up shield with a dark glass, no glow.
  - The dome is smaller and holds the whole lure.
  - Each murk option is its own shape: bubble columns, streaked snow, tinted plankton, big fish, a bold sonar.
  - The lighthouse is lit on any background.
  - At Splashed a fat drop from the lure lands on the face.

## Critique, round 3 (the last, after round 2's fixes)

Two more cold critics (a collector and an illustrator) and the designer checking round 2
(everything fixed but `barreleye`). Each finding marked must or polish. The musts:

1. **The `tangle` bobber read as a Poké Ball**: red over white, a dark band round its
   middle (two critics). Nintendo's, not ours to echo.
2. **`throat-glow` read as a diamond grill**: the cyan behind the teeth iced them. On the
   BAYC list.
3. **`snaggle`'s yellowed tusk read as a gold tooth**, near BAYC's gold grill.
4. **`barreleye` still a stub or a thimble**, and at Molten a slab with no gaze (all three).
5. **The glass dome under acid**: acid inside a sealed dome, the dome flooded on lime, a
   lure on its wall.
6. **The lighthouse beam and the sonar read as glitches**: a hard wedge cut at the frame's
   edge, rings like stray cables.
7. **Teal still teal at Molten**, rust and ghost too close to the goo's own lightness.
8. **The faces still one startled look at 120 px**: most eyes a big round lidless disc.
9. **The Splashed drop landed on the same cheek spot on every fish**, over the catch and the tusk.

Polish they raised and the last pass took: `bite` as a worm, the harpoon's rope a
scribble, `lamprey` a hose, the anchor lost on black, `hermit-shell` a striped ball,
`black-pearl` still a bomb, the ghost's pink veins through its Molten green, the navy
skin's back lost on black. The designer renamed `squint` to `wince`, which is what it
now is.

Declined in round 3, and why:

- **Scale the head up 8–10 %** (the illustrator): the patch sits on the cloth at FIT .9,
  as in round 1.
- **A meaner crab** (the illustrator): every collector and the designer picked the
  smiling crab as a chase trait.
- **Renaming `bulb` to `esca`** (the collector): `bulb` is plain and passes; a name for
  the owner if wanted.
- **Marks under the acid at Molten** (the illustrator): round 1 asked for the marks to stay
  whole, with goo of their own over them; the critics disagree, so it stays.
- **The lighthouse at 1.5×** (the lure illustrator): at 1.5× the acid on its top leaves
  the frame, so it stays at 1.36×, inside the edge band.
- **`barreleye` under headwear**: its dome rises into the hat's zone, and the hat draws
  over its edge. The draw cannot exclude a pair, and barreleye is a legendary-only grail (about 1 eye in 20),
  so the pair is rare.

What round 3 changed:

- **Rig.**
  - Every Molten green sits in the ibex Molten's value band, well darker than the goo: plum to grass, teal to sea green, rust to olive moss, ghost to sage, midnight to kelp.
  - The ghost's veins turn dark green at Molten.
  - The rim light runs down the back of the head, so the navy skin holds on black.
  - The head's lid ellipse lost its ink ring (the shut eye of `wince` showed it).
- **Face.**
  - `throat-glow` a small cyan orb deep in a black gullet that lights no tooth.
  - `snaggle`'s tusk ivory, no yellow or gold anywhere.
  - `squint` renamed `wince`.
  - `barreleye` the real animal: a clear dome on the forehead with two amber tube eyes and a small forward eye under it.
  - Each eye has its own brow or lower lid (a glare, lids pushed up under the side-eye, an old sagging brow for milky, a hard slanted brow for slit), and never an upper lid.
  - `fangs` with two long canines over the lip; `knocked-out` with a crooked jaw and a black gap.
- **Kit.**
  - The bobber is a stick float, with no band and no button.
  - The tangle runs under the jaw.
  - `bite` is separate punctures; the harpoon's rope is two thick bands.
  - `lamprey` is short, with its disc and a tail fin; the anchor has a rim light.
- **Lure.**
  - `glass-dome` a fishbowl that fills with acid from the bottom, level by level, frosted, with every drip on the outside and every lure inside. The pool rises only to the chin: filled to the brow at Molten it washed the face into a green fish on lime.
  - The lighthouse 1.36× with a soft cone of light that fades before the edge.
  - `sonar` thin rings round the back of the crown, masked off the stalk and the lure.
  - The Splashed drop lands on the top of the snout, clear of the mouth.
  - `hermit-shell` a slanted spiral whelk with a flared pink lip and an orange crab.
  - `black-pearl` set in an open scallop.

Round 3's fixes were checked by me in the proofs and on the sheets at 240 and 120 px,
not put to the three critics a fourth time.

## The crew

Slots, in drawing order (`angler.py` `SLOT_NO`), and their options; the rare ones gated in
`anglerfish.toml` by level (L3 Soaked on, L4 Molten) or tier (T1 cool, T2 legendary):

- `03-murk` (behind the fish): bubbles, marine-snow, plankton, fish-school, bloom (L3), sonar (L3 and T1), or none.
- `05-gear`: scuba-tank, net, harpoon, anchor, kraken-arm (T2), or none.
- `10-back`, `60-head`: the skin (plum, teal, rust, ghost, midnight), each with its own crest, pattern and Molten green.
- `20-outfit`: oilskin, wetsuit, bib-overalls, salt-hoodie, barnacle-denim, glow-mesh (L3), mark-v (T2). The patch sits on it at [300, 946].
- `30-splat`: the acid's splashes from Splashed on: spray, flick, spatter, sinker.
- `61-mouth`: fangs, snaggle, clamped, gulp, catch, knocked-out, throat-glow (L3), tackle-snag (T2).
- `62-eyes`: stare, side-eye, slit, milky, odd-eyes, wince, photophore (L3), barreleye (T2).
- `64-marks`: barnacles, hooked, bite, stitches, tangle, lamprey, coral-growth (L3), pearl-crust (T2), or none.
- `66-lure`: bulb, lantern, crankbait, starfish, light-bulb, skull-lamp, disco-ball (L4), black-pearl (T2).
- `70-headwear`: diving-mask, crab, hermit-shell, octopus, welder-mask, sea-urchin, lighthouse (L4), glass-dome (T2), or none.

The acid, cumulative (`feeder_rig._acid` and each slot's own @level files):

- Clean: none.
- Splashed: a puddle on the crown with four runs, a drop from the lure onto the snout, splats.
- Dripping: the crown coated, the crest running, drool off the teeth.
- Soaked: a heavy cap over the head, the gills filled, the eyes lit.
- Molten: the fish turned a green of its own, the ibex's curtain over it, goo off the jaw.

## IP calls for the owner

Every option name passes `campaigns/deny.txt`. What the critics still put to you:

- **Molten**: a green, dripping animal echoes MAYC. It is defended by Gaudy's own goo
  shapes, the five per-skin greens and the eyes kept whole; the ibex takes the same risk.
- **Clean backgrounds**: amber, sea glass and fog sit near BAYC's Orange, Aquamarine and
  Gray. The ibex shares the palette. Sampling BAYC's hexes and shifting ours is cheap (medium).
- **The bare crest**: on plum and rust, the spiky dorsal crest could read as a mohawk,
  near BAYC's Short Mohawk and Faux Hawk (low to medium). It is an anglerfish's spines. A
  webbed fin, like the ghost's, would remove it.
- **`stare`**: a big round eye near BAYC's Wide Eyed, moved off by its glare brows (low).
- **`wince`**: one eye shut; BAYC's Closed shuts both (low).
- **`hooked`, `tackle-snag`**: tackle at the jaw, where an earring would sit; both are
  clearly hook and line (low).
- **`catch`**: something in the mouth, as BAYC's Pizza and Dagger; the ibex's `chew` takes
  the same risk (low).
- **Names**: "Bottom Feeders" and "The Reef" are not cleared; "Fishbowl Heads" is avoided
  by `glass-dome`. The BAYC and MAYC trait lists the designer checked came from a
  third-party mirror and a sample, not the full on-chain metadata; rerun against it before launch.
- **The tangle bobber** was redrawn because it read as a Poké Ball; nothing of Nintendo's is left.

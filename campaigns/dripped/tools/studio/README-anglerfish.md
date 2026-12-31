# Bottom Feeders: the anglerfish

The anglerfish crew (`anglerfish/`) is drawn by `tools/studio/angler.py` on `feeder_rig.py` and three trait modules
(`feeder_face.py`, `feeder_kit.py`, `feeder_lure.py`), with `anglerfish.toml`.
Render it alone:

    uv run tools/studio/render.py anglerfish     # cleans and renders art/anglerfish only
    uv run tools/studio/check.py anglerfish

Proofs straight from code, without rendering: `uv run tools/studio/feeder_proof.py out.png <slot> [option]`,
`skins`, `all`, `--check <slot>`.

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

Every option name passes `campaigns/deny.txt`. What stays open:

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

# Grinding in the browser

The page grinds in Web Workers. Each runs its own instance of the browser
module (`crates/web`). The host sends no COOP/COEP headers, so there is no
`SharedArrayBuffer`: the page compiles the module once and posts it to every
worker (`web/src/grind/pool.js`). A worker yields to its event loop about
every 20 ms, so a message lands at once, and reports what it tried and found
every 250 ms (`web/src/grind/protocol.js`).

There are `min(cores − 1, 8)` workers, and at most 4 on phones. A desktop with
WebGPU adds one for the [GPU](#the-gpu). Workers keep running in a hidden tab,
where the browser and the OS slow them down, while the page's own timers may
wait a minute. If a worker's module stops, as when its random generator is
broken, the page says so and asks for a reload.

## The module

The module has 32-bit field limbs and SIMD128 (`.cargo/config.toml`).
WebAssembly has no 64×64→128 multiply and no SHA-256 instructions. So the `G`
kernel forms its products two lanes at a time (`crates/fast/src/quad.rs`), and
the `C` kernel hashes four salts at once (`crates/vanity/src/contract/lanes.rs`).
SIMD128 is in Chrome since 91, in Firefox since 89 and in Safari since 16.4.

Some choices look like slips, and were measured:

- **No link-time optimisation** (`[profile.web]`). With it, `C` is 10% slower
  in V8 and 46% in JavaScriptCore.
- **`mul` and `low32` stay out of line, and their limbs written out.** Inlined
  everywhere, `G` is 15% slower in V8 and 35% in JavaScriptCore. In loops, the
  limbs stay in memory.
- **Four salts at once, not eight.** Eight gained V8 1 to 6%, and lost
  JavaScriptCore a third. x86 was not measured.

`make wasm-check` checks the kernels inside the module, in V8 and
JavaScriptCore. Every hit of a few hunts is derived again the slow way. Their
number must match the odds, since a filter that loses keys only looks fast.
It also checks that the module takes its randomness from
`crypto.getRandomValues` alone, and stops when that is broken.

## Speed

On an 8-core Apple M1, in November 2026, with every word list on, in millions
of keys per second. Other programs were running, so take them as ranges.

| | CPU and GPU | CPU alone | GPU alone | `C` |
|---|---:|---:|---:|---:|
| Chromium, headless, 7 workers | 229 | 93–115 | 99–125 | 60 |
| Safari 27.2, 7 workers | 187–210 | 102–119 | 103–112 | 58–60 |
| One thread of V8 | | 26.7 | | 13.3 |
| One thread of JavaScriptCore | | 30.5 | | 13.2 |

No phone has been measured. `make bench-web` serves the bench on every
interface, so a phone on the same network can run it at
`http://<mac>:8643/bench/?auto`. `?sustain=300` measures `G` for five minutes,
as phones slow down once warm. Measure with the page in front: macOS gives a
hidden page slower cores. Results are appended to `target/bench-web.jsonl`.

## The GPU

On a desktop with WebGPU, one more worker grinds `G` on the GPU
(`web/src/grind/gpu.js`). It runs the CPU kernel's batch in WGSL (`shader.js`),
256 pairs around each of up to 2,048 centers. WGSL only multiplies 32 bits to
32, so a field element is 20 limbs of 13 bits.

It only gets public data, and answers with positions and the `y` found there.
The module makes and checks each key (`crates/fast/src/gpu.rs`,
[security.md](security.md#the-browser-module)).

It can only add to the workers, and they grind without it:

- Phones and tablets never use theirs, for heat and battery. An iPad, which
  calls itself a Mac, counts as a tablet.
- Software GPUs, and GPUs slower than 10 M keys a second in their first 3
  seconds, are left out.
- **The probe.** A GPU can calculate wrongly and still look fast, since wrong
  finds are dropped. Before it grinds, it has to answer a test job exactly as
  the module's own kernel does: 131,072 keys, with a start, an end and the
  words to look for. One record missing, wrong, extra or repeated fails it.
- It tests a hunt on characters 1 to 7 and on the last four. A hunt that fixes
  under 10 bits there, such as `MOON????` at the end, would pass more keys than
  a job can report. The other workers hunt it alone, though its expected time
  still counts the GPU's keys, and `?grind=gpu` does not hunt it at all. A
  hunt that fixes under 10 bits in all is dense, and loses some of its matches.
- Every step has a time limit. A lost or stalled GPU is opened and probed
  again, at most 3 times. Any other error, a wrong answer above all, is final
  until the page is reloaded.
- Jobs are sized to take 7 to 16 ms, so that the page draws in between.

`?grind=cpu` leaves the GPU alone, and `?grind=gpu` runs it by itself.
`<html data-gpu>` says `on` or `off`, and the console says why it is off.

**Safari.** Field elements are WGSL structs. Safari 27 turns an array built
from its values into Metal that its own compiler rejects. Try any change to
the shader in the real Safari too: neither Chromium nor the tests show this.

## Browsers

What was run, on one Mac:

| | Grinding | Testnet sales |
|---|---|---|
| Chromium with the GPU, behind flags | the source, and the built site with its CSP | yes, found by the GPU alone, at either end |
| Chromium without a GPU | the source, and the built site with its CSP | yes, `G` and `C`, at either end |
| Safari 27.2 | the source, with and without the GPU | no |
| Chrome 156, without flags | an earlier release, on gaudy.dev, with the GPU | no |
| A phone, emulated in Chromium | the built site with its CSP, without its GPU | no |
| A real iPhone, iPad or Android phone, and Firefox | not run | no |

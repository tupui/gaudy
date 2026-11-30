# Grinding in the browser

The page grinds in Web Workers. Each worker runs its own instance of the browser module (`crates/web`, compiled to `wasm32-unknown-unknown`). The host sends no COOP/COEP headers, so there is no `SharedArrayBuffer`. The page fetches and compiles the module once and posts the compiled `WebAssembly.Module` to every worker (`web/src/grind/pool.js`). A worker yields to its event loop about every 20 ms, so a `stop` lands at once, and it reports what it tried every 250 ms (`web/src/grind/protocol.js`).

The pool has `min(cores − 1, 8)` workers, and at most 4 on phones. A desktop with WebGPU adds one for the [GPU](#the-gpu). Workers keep running in a hidden tab, and the browser and the OS throttle them as they see fit. Randomness comes from `crypto.getRandomValues` (getrandom's `wasm_js` backend), never from a seeded generator.

## The bench

`make bench-web` builds the module four ways: 64- or 32-bit field limbs, each with or without SIMD128, with the bench's exports (the `bench` feature, left out of the shipped module). It then serves the bench on every interface, so a phone on the same network can open `http://<mac>:8643/bench/?auto`. `?sustain=300` measures the fast kernel for five minutes instead. Each run posts its results to `target/bench-web.jsonl`.

The index modes are:
- `none`, the pure kernel;
- `words`, the legendary, cool and deny lists;
- `full`, every list, the plain one too: what the page grinds with.

The kernels have changed since (see [The kernels since](#the-kernels-since)), and this table has not been run again. It still compares the builds. Apple M1 (4 performance and 4 efficiency cores), 7 workers, 2026-11-26, millions of keys per second. These runs predate the final lists: `full` was the cool list plus 7,220 random strings of 5–8 letters standing in for the plain list, a little pessimistic since random strings share fewer prefixes than words.

| Build | Kernel | Index | Chromium 156 | Safari |
|---|---|---|---:|---:|
| field64 | fast `G` | full | 9.7 | 8.9 |
| field32 | fast `G` | full | 18.8 | 15.6 |
| field32+simd | fast `G` | full | **19.4** | **16.9** |
| field32+simd | ref `G` | none | 6.7 | 6.9 |
| field32+simd | salt `C` | none | 22.6 | 25.1 |
| field32+simd | salt `C` | full (suffix words on) | 7.1 | 7.4 |

Scaling of field32+simd fast `G` full: 4.1, 8.1, 14.2 and 19.6 M/s on 1, 2, 4 and 7 workers in Chromium, and 3.9, 7.7, 12.6 and 16.9 in Safari. One worker reaches about a third of a native core (12.1 M/s).

Other measurements:
- Sizes after `wasm-opt -O3`, with those stand-in lists: field32+simd is 195 KB, 89 KB gzipped; field64 is 112 KB gzipped.
- A worker is ready in 27–90 ms, and the full index takes 23–42 ms more to build.
- Memory is 2.8 MB per worker with the full `G` index, and 3.8 MB for `C`.

## Reading

- WebAssembly has no 64×64→128 multiply. The 64-bit limbs pay for an emulated product, and the 32-bit limbs are twice as fast. Since the four-lane kernels, SIMD128 forms the 32-bit products two lanes at a time (`crates/fast/src/quad.rs`), which doubles `G` again; without SIMD128 the lanes are plain arrays and `G` runs as before.
- The page ships field32+simd only. Every current browser has SIMD128: Chrome 91, Firefox 89, Safari 16.4.
- SHA-256 has no hardware instructions in the browser, while the native salt kernel uses the M1's. In WebAssembly it runs four salts at once, one per SIMD128 lane, and starts each at the counter's word (`crates/vanity/src/contract/lanes.rs`). The suffix check was what held it back: with suffix words on, every candidate was encoded in full. Now a 20-bit bitmap of the last four characters filters candidates first (`layout::tail`, `WordIndex::tail`), and the checksum behind it is 32 independent table lookups instead of a chain.
- With the real lists (7,600 words) and the tail filter, Safari runs field32+simd at 15.0 M/s for `G` and 15.2 M/s for `C`, up from 7.4. The shipped module, every list compiled in and no bench export, was 366 KB, 140 KB gzipped, and is now 503 KB, 192 KB gzipped, with the kernels and the GPU added since.
- A hidden page runs slower: macOS gives a hidden renderer lower-priority cores. Measure with the page in front, and don't run other heavy work while it measures.

## The kernels since

2026-11-30, the same Apple M1, millions of keys per second with every list on.

The page itself, 7 workers, and the GPU's where it has one. Chromium is Playwright's, headless, on its real GPU. Safari is the real 27.2, in front, through a local test page that runs the site's grinder:

| | CPU and GPU | CPU alone | GPU alone | `C` (CPU) |
|---|---:|---:|---:|---:|
| Chromium | 182–201 | 79–89 | 118–130 | not measured |
| Safari 27.2 | 170 | 96–109 | 110 | 55–57 |

Other programs were running on the Mac, so take these as ranges. No phone has been measured. Chromium emulating one was only used to check that it gets 4 workers and no GPU.

One thread of the field32+simd bench module, in Node 26 (V8) and Bun 1.4 (JavaScriptCore), before and after each step, interleaved:

| `G`, every list on | V8 | JavaScriptCore |
|---|---:|---:|
| four lanes, two denominators per pair | 9.8–9.9 | 11.5–11.7 |
| one denominator per pair | 11.9–12.6 | 13.6–13.8 |
| first 32 bits, then the rest of a key | 22.4–23.0 | 25.6–27.0 |
| words told by five or six letters | 24.9–25.3 | 29.2–29.6 |

- **One denominator.** `P + T` and `P − T` share one, as `crates/fast` explains: 3.5 products per key instead of 5, 18–31% faster without words.
- **First 32 bits.** A key's last product is 100 limb products, but 40 give its first 32 bits, where the filter reads. It is wrong once in about 2^18 (none in 200,000 tries), which loses a find and can never make a wrong one. Only what passes gets the whole product and its bytes.
- **The words** that could never show are out of the filters, and a hashed bitmap of five or six letters drops most of what the first one passes.
- **`C`**, every list on, one thread: 9.7–9.9 before, and 12.5–12.6 (V8 and JavaScriptCore) once only an id whose last 14 bits pass needs its checksum, 12% of them. Seven workers of Node: from 41–42 to 55.
- **Eight salts at once** were tried instead of four, twice: V8 gained 1–6%, JavaScriptCore lost a third, so `C` keeps four. x86 was not measured.

`make wasm-check` guards all of it inside the SIMD128 build, in both engines: every hit is derived again, and there must be as many hits as the odds give. A filter that loses keys would otherwise only look fast.

## The GPU

On a desktop with WebGPU, one more worker grinds `G` on the GPU (`web/src/grind/gpu.js`). It runs the same batch as the CPU's kernel in WGSL (`shader.js`), 256 pairs around each of up to 2,048 centers at a time. WGSL only multiplies 32 bits to 32, so a field element is 20 limbs of 13 bits.

The GPU only gets public data: the centers, a table of multiples of the base point, and the filters. It answers with positions and the `y` found there. The module alone knows the scalars, and makes and checks each key (`crates/fast/src/gpu.rs`, [security.md](security.md)).

It can only add to the workers, and they grind without it:
- Phones and tablets never use it, for heat and battery. iPads, which call themselves Macs, count as tablets.
- Software GPUs, and GPUs slower than 10 M keys a second in their first 3 seconds, are left out.
- The GPU tests a hunt on characters 1 to 7 and on the last four. A hunt that fixes under 10 bits there, such as `MOON????` at the end, would pass more keys than a job can report. The other workers hunt it alone, though its expected time still counts the GPU's keys, and `?grind=gpu` does not hunt it at all.
- **The probe.** A GPU can calculate wrongly and still look fast, since wrong finds are dropped. Before it grinds, it has to answer a test job exactly as the module's own kernel does: 131,072 keys, with a start, an end and the words to look for. One record missing, wrong or extra fails it.
- Every step has a time limit. A lost or stalled GPU is opened and probed again, at most 3 times. Any other error, a wrong answer above all, is final until the page is reloaded.
- Jobs are sized to take 7 to 16 ms. On the M1, frames stayed 17 ms apart with it grinding, and the first frame of a card came within 26 ms, as without it (headless Chromium).

`?grind=cpu` leaves the GPU alone, and `?grind=gpu` runs it by itself. `<html data-gpu>` says `on` or `off`, and the console says why it is off.

**Safari** first refused the shader: Safari 27 turns a WGSL array built from its values into Metal that its own compiler rejects. Field elements are structs for that reason. Try any change to the shader in the real Safari too, since neither Chromium nor the tests would catch this.

## Browsers

What was run for this version, on one Mac:

| | Grinding | Testnet sales |
|---|---|---|
| Chromium with WebGPU flags, with the GPU | yes, source, built site (its CSP too) and gaudy.dev | yes: found by the GPU alone, at either end |
| Chromium, no GPU | yes, source and built site (its CSP too) | yes: `G` and `C`, at either end |
| Chrome 156, the real one, no flags | yes, on gaudy.dev, with the GPU (168 M/s) | no |
| Safari 27.2, the real one | yes: source, with and without the GPU, and the published files with it (193 M/s), without their CSP | no |
| A phone, emulated in Chromium | yes, source, built site and gaudy.dev. As an iPhone, and as an iPad that calls itself a Mac, with a GPU at hand: none used | no |
| A real iPhone, iPad or Android phone, and Firefox | not run | no |

Everything but the GPU needs only what the site already needed: SIMD128, in Chrome 91, Firefox 89 and Safari 16.4.

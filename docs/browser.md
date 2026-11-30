# Grinding in the browser

The page grinds in Web Workers. Each worker runs its own instance of the browser module (`crates/web`, compiled to `wasm32-unknown-unknown`). The host sends no COOP/COEP headers, so there is no `SharedArrayBuffer`. The page fetches and compiles the module once and posts the compiled `WebAssembly.Module` to every worker (`web/src/grind/pool.js`). A worker yields to its event loop about every 20 ms, so a `stop` lands at once, and it reports what it tried every 250 ms (`web/src/grind/protocol.js`).

The pool has `min(cores − 1, 8)` workers, and at most 4 on phones. Workers keep running in a hidden tab, and the browser and the OS throttle them as they see fit. Randomness comes from `crypto.getRandomValues` (getrandom's `wasm_js` backend), never from a seeded generator.

## The bench

`make bench-web` builds the module four ways: 64- or 32-bit field limbs, each with or without SIMD128, with the bench's exports (the `bench` feature, left out of the shipped module). It then serves the bench on every interface, so a phone on the same network can open `http://<mac>:8643/bench/?auto`. `?sustain=300` measures the fast kernel for five minutes instead. Each run posts its results to `target/bench-web.jsonl`.

The index modes are:
- `none`, the pure kernel;
- `words`, the legendary, cool and deny lists;
- `full`, every list, the plain one too: what the page grinds with.

Apple M1 (4 performance and 4 efficiency cores), 7 workers, 2026-11-26, millions of keys per second. These runs predate the final lists: `full` was the cool list plus 7,220 random strings of 5–8 letters standing in for the plain list, a little pessimistic since random strings share fewer prefixes than words.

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
- At 19 M/s, a 5-letter word (25 bits) is found every 1.7 s on average, 6 letters in about a minute, and 7 letters in about half an hour.
- SHA-256 has no hardware instructions in the browser, while the native salt kernel uses the M1's. In WebAssembly it runs four salts at once, one per SIMD128 lane, and starts each at the counter's word (`crates/vanity/src/contract/lanes.rs`). The suffix check was what held it back: with suffix words on, every candidate was encoded in full. Now a 20-bit bitmap of the last four characters filters candidates first (`layout::tail`, `WordIndex::tail`), and the checksum behind it is 32 independent table lookups instead of a chain.
- With the real lists (7,600 words) and the tail filter, Safari runs field32+simd at 15.0 M/s for `G` and 15.2 M/s for `C`, up from 7.4. The shipped module, every list compiled in and no bench export, was 366 KB, 140 KB gzipped; with the four-lane kernels it is 432 KB, 168 KB gzipped.
- A hidden page runs slower: macOS gives a hidden renderer lower-priority cores. Measure with the page in front, and don't run other heavy work while it measures.

## The four-lane kernels

2026-11-28, Apple M1, millions of keys per second with every list on (`full`), the field32+simd bench module before and after the four-lane kernels. None of this ran in a browser: a hidden browser pane is throttled, so these are Node 26 (V8, Chromium's engine) and Bun 1.4 (JavaScriptCore, Safari's). Run `make bench-web` with the page in front for the browsers' own numbers; the table above predates the change.

One thread, the main one, best of three:

| Kernel | V8 before | V8 after | JavaScriptCore before | JavaScriptCore after |
|---|---:|---:|---:|---:|
| fast `G` | 4.5 | 10.0 | 4.2 | 11.9 |
| salt `C` | 3.4 | 10.2 | 3.5 | 10.3 |

Seven worker threads, the range of three rounds with old and new interleaved:

| Kernel | V8 before | V8 after | JavaScriptCore before | JavaScriptCore after |
|---|---:|---:|---:|---:|
| fast `G` | 18.5–19.7 | 34.9–38.5 | 11.6–15.5 | 38.9–46.4 |
| salt `C` | 11.5–14.1 | 35.5–40.3 | 11.6–15.0 | 34.4–44.8 |

Seven JavaScriptCore workers swing more than that between sessions: other runs gave 22–28 M/s for the new `G`, and one Bun worker alone 8.2 M/s against 11.9 on the main thread.

Where it comes from, `G`: the dual addition law gives `y` without products in its numerators (5 products per key, from 5.5); `x` is left out of the batch; a batch of 2049 keys per inversion, from 513, with the table built by repeated addition, so a worker still sets up in under 10 ms; and the four-lane SIMD128 product, which is most of it. Natively, where the 64-bit limbs stay, the kernel goes from 12.0 to 13.6 M/s. `C`: the checksum by table, then four SHA-256 lanes. A worker's memory grows from 3.2 to 3.5 MB for `G`, the larger batch, and stays at 4.1 MB for `C`.

A `G` suffix hunt used to check every key in full. Natively it went from 3.9 to 11.3 M/s, the speed of a prefix hunt, and each key now carries two tails, one per sign of `x`.

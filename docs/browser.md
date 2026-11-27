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

- WebAssembly has no 64×64→128 multiply. The 64-bit limbs pay for an emulated product, and the 32-bit limbs are twice as fast. SIMD128 adds 3–8% on `G`, and up to 70% on the salt kernel in Safari.
- The page ships field32+simd only. Every current browser has SIMD128: Chrome 91, Firefox 89, Safari 16.4.
- At 19 M/s, a 5-letter word (25 bits) is found every 1.7 s on average, 6 letters in about a minute, and 7 letters in about half an hour.
- In the browser the salt kernel is not twice as fast as `G`. SHA-256 has no hardware instructions there, while the native kernel uses the M1's. The suffix check was what held it back: with suffix words on, every candidate was encoded in full. Now a 20-bit bitmap of the last four characters filters candidates first (`layout::tail`, `WordIndex::tail`).
- With the real lists (7,600 words) and the tail filter, Safari runs field32+simd at 15.0 M/s for `G` and 15.2 M/s for `C`, up from 7.4. The shipped module, every list compiled in and no bench export, is 366 KB, 140 KB gzipped.
- A hidden page runs slower: macOS gives a hidden renderer lower-priority cores. Measure with the page in front, and don't run other heavy work while it measures.

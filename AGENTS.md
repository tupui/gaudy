# AGENTS.md

GAUDY: vanity Stellar addresses sold as a live drop. The page streams addresses that look like words; a buyer pauses the feed, connects a wallet, grabs one and signs.

The product is moving from a server to a static site where the browser grinds, prices and sells, with no server of ours (the plan's phases 0–6). Until phase 6, `crates/server` and `web/app.js` stay as they were at the tag `server-baseline`, out of the workspace.

- **`G…`**: one atomic transaction from the buyer's wallet. It pays our fee to `PAY_TO`, creates the vanity account with its own XLM, and becomes the account's only signer with our master weight at 0. We send no XLM and hand out no secret.
- **`C…`**: salts are ground for the buyer's own deployer, and the salt is revealed once the payment succeeds.

## Layout

- `config/gaudy.toml`: the one configuration: prices, word lists, feed bars, sale, seller, escrow key, networks. `crates/vanity/build.rs` checks it and compiles it into `vanity::site`; `GAUDY_NETWORK` (testnet unless set) picks the network of a build.
- `words/`: `legendary.txt`, `cool.txt`, `plain.txt` (EFF) and `deny.txt`; see `words/README.md`.
- `crates/vanity`: the core. No I/O, no clock, no threads (`crates/vanity/clippy.toml`): it runs the same in the browser's workers and in the CLI.
  - `site`: the compiled config.
  - `layout`: strkey bits, patterns, and the head and tail keys the kernels filter on.
  - `words`: the word index, with a `Grade` per word: a `Tier` (plain, cool, legendary) or denied.
  - `grind`: the `Matcher`/`Walker` traits, `Target` (words plus hunts, and `appraise`, which prices an address), and `verify`, which re-derives every hit the slow way before it leaves.
  - `pricing`: the one place a price is computed. `quote`: where a typed word can go and what each placement costs, through `appraise`, so a quote and a find agree.
  - `amount`, `vat`, `rate`, `receipt`: XLM text, VAT inside a price, the XLM/EUR rate (Reflector or Kraken) and a receipt's numbers.
  - `engine`: a worker's grinder. Its finds sit behind handles; it sells them from its own data (price, `PAY_TO`, network) and checks the price the page shows.
  - `xdr`, `sale`: raw XDR for exactly the shapes the module writes and reads, and the sale transactions, byte for byte the same as `handover`'s, so the browser build needs no `stellar-xdr`.
  - `escrow`, `gate`: a `C` salt sealed with its payment transaction, released once that payment succeeds (see docs/security.md for what this does not stop).
  - `g_ref`: the reference `G` kernel, built on dalek's public API, and the oracle.
  - `contract`: contract ids and the salt kernel.
  - `key`: `VanityKey`, a walked scalar that signs through `ed25519_dalek::hazmat::raw_sign` only after checking `scalar·B`.
  - `handover`: the server's sale builder on stellar-xdr, kept until phase 6.
- `crates/fast`: the fast `G` kernel, a batched affine walk on fiat-crypto field ops (64-bit limbs, or 32-bit with `field32`, the WebAssembly build), tested against `g_ref`.
- `crates/web`: the browser module, wasm-bindgen wrappers over the core. Its exports are the attack surface.
- `crates/cli`: `gaudy`, the operator's command line: `grind`, `quote`, `rates`.
- `crates/server`: the retired server (axum, Stellar RPC, SQLite), out of the workspace.
- `web/`: the page (vanilla JS, one CSS). `web/mock.ts` serves the old page on fake data.
  - `pkg/`: the shipped module (`make wasm`, not committed): 32-bit limbs and SIMD128, about 140 KB gzipped.
  - `src/grind/`: the engine workers (`worker.js`), their pool and protocol, and `grinder.js`, which merges their slices and gives each find the engine that sells it.
  - `src/net/`: every network call. `cache.js` (lazy, single-flight, TTL, backoff), `rpc.js` (failover), `stellar.js` (ledger, account, existence, submit, wait), `horizon.js` (a wallet's payments of the last year), `bytes.js`.
  - `src/sale/`: `account.js` and `contract.js`, the two sales; `escrows.js`, pending `C` salts in IndexedDB; `purchases.js`, a wallet's sales from Horizon; `receipt.js`, a receipt priced on click (Reflector under 18 h, Kraken after).
  - `bench/`: the speed bench (`make bench-web`, see `docs/browser.md`) and `engine.html`, a check of the engine workers.
  - `splash.js`, `art-painter.js`: the splash every load opens on, GAUDY the melted painter in front of the drop. A gate in `index.html`'s `<head>` sets it up before the first paint (`?card` renders the 1200×630 social card, `assets/card.png`). It shows only real data: live hits, and before one arrives, real addresses from keys the browser makes and discards (WebCrypto Ed25519), or nothing where that is missing. app.js feeds it `offer`, `rate` and `gone`; it has no failure state of its own, the drop shows those; while it is up it holds the keyboard and makes the rest of the page inert.
  - `pwa.ts`, `reload.js`, `manifest.webmanifest`: the PWA, named GAUDY. The build calls `rewriteManifest` and `writeServiceWorker` last; `sw.js` (unhashed, at the root) installs each release whole into its own cache and keeps the previous one a release longer, answers page loads and its files from that cache, and leaves the feed, the API and other hosts to the network. `startReload({ busy })` registers it and reloads into a new release unless a grab or a hunt is under way (then `reloadIfPending()` once it is over). Icons: `brand/splash/make-icons.sh` (the painter's head; the dripping G as the 32 px favicon).

## Pricing

`price = min(cap, step(letters) × top × tier)`, in stroops (`vanity::pricing`). `letters` is what a match fixes after the kind letter, `bits / 5` rounded up. `top` (×2) applies when it fixes character 1 (`GALAXY…`, `GDEGEN…`). The tier is the word's: legendary ×3, cool ×1.5, plain ×1, and custom strings count as plain. An address costs its priciest span, the hunt's included, so a hunt never sells a word below its price. A hunt's span takes the tier of the words its pattern spells. Denied words are never quoted, hunted or reported. The steps, multipliers, cap (50 XLM) and feed bars are in `config/gaudy.toml`; `gaudy rates` shows how often each tier turns up at a given speed.

## Measured

`make bench`, release, one Apple M1 performance core, 2026-11-26:

| Kernel | keys/s, pure kernel | keys/s, with the degen word index |
|---|---|---|
| `g_ref::RefWalker` (batch 1024) | 3.66 M | 3.66 M |
| `fast::FastWalker` (half batch 256) | 12.1 M | 11.7 M |
| `contract::SaltWalker` (batch 1024) | 48.6 M | 46.5 M |

In the browser, field32+simd on 7 workers does about 19 M `G` keys/s in Chromium and 17 M in Safari (`docs/browser.md`).

`FastWalker` costs about 5.5 field multiplications per candidate on the prefix path; a hit adds 2 for the sign of `x`. Expected tries are `2^bits`. At one core, a 5-character word (25 bits) takes about 3 s, 6 characters about 90 s, and 7 characters about 50 min. Divide by the number of cores in use.

## Rules

- Tests check the product against its spec: end-to-end flows and table-driven business rules (prices, gates). No tests per helper, no property tests, no fuzzing.
- Every price comes from `vanity::pricing` through `Target::appraise`; nothing else computes one.
- A `G` scalar never touches disk. It lives in memory from the hit to the handover and is dropped after.
- Our one signature, the vanity key's, is added only by the server, right before it submits. The wallet signs the unsigned offer first.
- Every sale carries a hash memo: the 32 raw bytes of the address it pays for. Payments to `PAY_TO` are the sales ledger on chain.
- Anything that signs or builds a transaction lives in `crates/vanity` with tests. The server only wires it up.
- The server holds no long-lived secret: `PAY_TO` is a public address. Test wallets in scripts are throwaway testnet keys.

## API of the retired server

Same origin as the page. JSON errors are `{"error", "detail"?}`. Static files are an allowlist: `/`, `/index.html`, `/theme.css`, `/app.js`, `/strkey.js`, `/splash.js`, `/art-painter.js`, `/dist/*`, `/assets/*`, `/legal/*`. The mock, lockfiles and screenshots are never served.

| Route | Reply |
|---|---|
| `GET /config` | `network`, `network_passphrase`, `explorer`, `max_prefix`, `max_suffix`, `pay_to`, `seller` |
| `GET /feed` | SSE (sets the `sid` cookie): `hit` (`id`, `kind`, `address`, `words`, `score`, `anchored`, `price`), `rate` (`keys_per_sec`, `total`), `hunt` and `hunt_end` (this session's only), `gone` (`address`: sold or dumped). A new stream first replays this session's own unbought hunt hits, then the 10 best available hits. A word joins the shop at most 3 times at once. |
| `GET /feed?deployer=&network=` | SSE for a `C` deployer: `hit`, `hunt`, `rate`, then `end` at the 15-minute cap |
| `POST /hunt {kind, prefix?, suffix?, deployer?}` | `{bits, anchored, eta_secs, price, max_finds}`. A hunt keeps grinding after its first find: it ends at `max_finds` (20) finds, on `DELETE /hunt`, or when it expires. The server announces the first two with `hunt_end` (`reason`: `max_finds` or `expired`). Errors: `400` bad pattern, `422 too_rare` (ETA above the cap), `429` (more than 3 per session), `409 no_stream` (a `C` hunt without its feed), `503 warming_up` (no rate yet) |
| `POST /hunt/quote {kind, prefix?, suffix?, deployer?}` | `{bits, anchored, eta_secs, price, too_rare, max_finds}` without starting anything. A `C` quote needs this session's `C` stream. |
| `DELETE /hunt` | `204`: stops every hunt of this session |
| `POST /grab/{address} {wallet}` | `{order, xdr, price, expires_at, expires_in}`. The same wallet grabbing again while its hold is live gets the same offer back. Errors: `409 sniped`, `410 taken`, `400 wallet_missing` |
| `POST /orders/{id} {signed_xdr}` | `200` delivered, with the receipt fields `created`, `wallet`, `network`, `pay_to`, `memo` (a `C` adds `salt`, `deployer`, `deploy`), `202 pending`. Errors: `400 bad_signature` (the hit is released; grab again), `409 already_submitted`, `410 expired`, `410 taken`, `422 tx_failed` |
| `GET /orders/{id}` | the delivered row, or its status |

An order whose outcome is unknown stays locked until its `max_time` has passed. A reconciler then asks the chain: if the wallet is a signer, the order was delivered; otherwise the hit is released.

**Pricing.** The price is our fee: the `PRICE_BY_LETTERS` step for the letters a match fixes after `G`/`C` (`vanity::layout::letters`, `bits / 5` rounded up: the A–D character counts as a full letter), times `ANCHOR_PREMIUM` (2) when it reads from the top (`anchored`: it fixes character 1, as `GALAXY…`, `GDEGEN…` or a hunt `GD…` do). A hit with several spans is priced by its best one (most letters, then from the top). Feed and hunt hits, `G` and `C`, cost the same. `Core::price` is the only place a price is computed; README.md "Pricing" holds the table and its reasons, keep both in step. A `G` hit and its grab also carry `funding`: what the wallet puts into its own new account, 3 base reserves plus `STARTING_BALANCE_MARGIN`. Words from the top have their own feed bar, `MIN_SCORE_ANCHORED`. The feed and the backlog show the priciest hits first.

**EUR and VAT.** Each delivered sale records its price in EUR for the books: XLM/EUR is XLM in USD (`ORACLE_XLM`) over EUR in USD (`ORACLE_FX`), from Reflector's Pulse oracles, read through `RPC_URLS` by simulating `lastprice` (an unsigned envelope from `PAY_TO`, never submitted). It is fetched only when a grab or a sale needs it and the cached rate is older than the oracle's 5-minute resolution: one fetch at a time, a 60 s backoff after a failure, and the last good rate served while its oracle timestamp is under 30 minutes old. A grab's `price_eur` comes from the cache only; a delivery waits at most 2 s, else EUR is null and the sale goes on. Prices contain VAT at `VAT_RATE` (20 by default, 0 for none): VAT = price × rate / (100 + rate), and the order keeps its `vat_rate`. `ORACLE=off` leaves EUR out.

Config is in `.env.example`; `docs/` holds the human-readable docs. Defaults: `MIN_SCORE=30`, `MIN_SCORE_ANCHORED=22`, `MIN_WORD_LEN=5`, `HOLD_SECS=120`, `FEE_PER_OP=10000`, `STARTING_BALANCE_MARGIN=1` XLM, `HUNT_ETA_CAP_SECS=600`, `THREADS` = cores − 2, and 2 threads per `C` session. The base reserve is read from the latest ledger header and refreshed every minute. The server refuses to start if RPC serves another network or the `PAY_TO` account is missing. The `SELLER_*` lines are printed on receipts and served in `/config`.

## Commands

```bash
make test        # cargo test for the workspace
make lint        # clippy and rustfmt --check
make bench       # native kernel throughput
make wasm        # the shipped module into web/pkg/
make smoke       # real G and C sales on testnet through the module and the page's sale code
make probe       # every RPC, Horizon and Kraken endpoint: CORS and each method, before a deploy
make wasm-bench  # the browser module in its four builds, sizes printed
make bench-web   # the browser bench on every interface, for phones too (docs/browser.md)
make deploy-pages  # publish web/ on Radicle Pages (gaudy.dev), from the pages worktree
make live        # whether gaudy.dev serves the pages branch
cargo run --release -p gaudy-cli -- quote degen          # placements, prices, times
cargo run --release -p gaudy-cli -- rates                # finds per minute by tier, to set the feed bars
cargo run --release -p gaudy-cli -- grind --kind g --prefix GDEGEN
```

The server's `make serve` is gone with it: `git checkout server-baseline` runs the old product.

The `pages` branch holds only the static allowlist, never the source. `make pages-init` made it once. The page still calls its API at the same origin, so on Radicle Pages it shows SERVER DOWN until it has a backend.

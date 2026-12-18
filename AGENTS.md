# AGENTS.md

GAUDY sells vanity Stellar addresses as a live drop. The site is static: the visitor's browser grinds keys in Web Workers, prices what it finds, builds the sale and checks the payment, all in a WebAssembly module compiled from this repository. There is no server of ours, but a campaign's (`worker/`), which only delivers its tokens. A buyer pauses the feed or hunts a word, connects a wallet, ticks the consent and presses BUY NOW.

- **`G…`**: one atomic transaction from the buyer's wallet. It pays the price to `PAY_TO`, creates the vanity account with the wallet's own XLM, and makes the wallet the account's only signer, with the found key's weight at 0 and the thresholds at 1. The module signs that transaction only; no key ever leaves it.
- **`C…`**: salts for the buyer's own deployer. The salt stays sealed until the payment that names the contract succeeds.

## Layout

- `config/gaudy.toml`: the one configuration: prices, word lists, feed bars, sale, seller, escrow key, networks. `crates/vanity/build.rs` checks it and compiles it into `vanity::site`. `GAUDY_NETWORK` (from `.env`, testnet unless set) picks the network of a build.
- `words/`: `legendary.txt`, `cool.txt`, `plain.txt` (EFF) and `deny.txt`; see `words/README.md`.
- `crates/vanity`: the core. No I/O, no clock, no threads (`crates/vanity/clippy.toml`): it runs the same in the browser's workers and in the CLI.
  - `site`: the compiled config.
  - `layout`: strkey bits, patterns, and the head and tail keys the kernels filter on.
  - `words`: the word index, with a `Grade` per word: a `Tier` (plain, cool, legendary) or denied. Its map holds every word, for prices; its filters only those long enough to show in the feed.
  - `grind`: `Target`, the words and hunts a kernel (`Walker`) looks for. A kernel asks `may` on a payload's first 32 and last 14 bits, then `want`, and only what passes is checked: nothing downstream sees what a filter drops. `appraise` prices an address, and `verify` re-derives every hit the slow way before it leaves.
  - `pricing`: the one place a price is computed. `quote`: where a typed word can go and what each placement costs, through `appraise`, so a quote and a find agree. `claim`: what a campaign token records of its address, the word that sets the price (a hunt's as typed), its letters and tier, through `appraise` too.
  - `engine`: a worker's grinder. Its finds sit behind handles; it sells them from its own data (price, `PAY_TO`, network) and only checks the price the page showed.
  - `xdr`, `sale`: raw XDR for exactly the shapes the module writes and reads, and the sale transactions. `make smoke` decodes what the wallet signs with stellar-sdk.
  - `escrow`, `gate`: a `C` salt sealed with its payment transaction, released once that payment succeeds.
  - `amount`, `vat`, `rate`, `receipt`: XLM text, the VAT inside a price, the XLM/EUR rate (Reflector or Kraken) and a receipt's numbers.
  - `contract`: contract ids and the salt kernel, which starts each hash at its counter's word: four at once on SIMD128 in the browser (`contract/lanes`), one at a time natively (`contract/native`). `random`: the one source of randomness, which refuses a broken generator. `key`: `VanityKey`, a walked scalar that signs through `ed25519_dalek::hazmat::raw_sign` only after checking `scalar·B`.
- `crates/fast`: the fast `G` kernel, a batched affine walk on fiat-crypto field ops: `y` only, `P + T` and `P - T` over one shared denominator, both signs of `x` from one `y`, four lanes (`quad`) per step; a key whose first 32 bits fail the filter costs 40 of its last product's 100 limb products. 64-bit limbs natively; in the browser, 32-bit limbs whose products SIMD128 forms two lanes at a time. `gpu`: the module's side of the GPU's kernel. It hands out jobs of public points, makes each key from its own scalar and the position the GPU answers with, and checks a GPU with a probe.
- `crates/nft`: the running campaign (`[campaign] active` in the config), compiled from its folder in `campaigns/` by `build.rs`, which checks it (`folder.rs`): its settings, levels, crews and the art's manifest, whose hash the NFT contract keeps. `Crew::draw` is the one draw of a token's traits, from what the token stores: crew, level, tier and seed. Without a campaign, `CAMPAIGN` is `None`; a build for a network the campaign has no contracts on fails.
- `campaigns/`: one folder per campaign (`campaign.toml`, `art/<crew>/NN-slot/<option>[@level].webp` with `art.toml`, `tools/`, `PLAN.md`), and `deny.txt`, the names no art may hold.
- `crates/web`: the browser module, wasm-bindgen wrappers over the core. Its exports are the attack surface: none returns a key, and a salt only from `releaseContract`. `campaign`, `claim`, `drawToken`, `nonce` (a session's), `tokenSeed` (an address's draw in that session) and `registryCall` (who holds a name) serve the campaign's finds, its card, its splash and its server, which runs this same module.
- `crates/cli`: `gaudy`, the operator's command line: `grind`, `quote`, `rates`, `ledger` (the books, `docs/bookkeeping.md`), and `campaign` (the manifest's hash, an address's claim, a seed's draw).
- `worker/`: the campaign's server, a Cloudflare Worker that runs the module (`web/pkg`), run locally only so far. Sessions and their luck, claims, the payment check on chain, and the operator's calls that deliver a sale's placeholder, name and token. One Durable Object, `Desk`, keeps it all and sends the calls in turn (`campaigns/dripped/PLAN.md`, The server).
- `contracts/`: the campaign's Soroban contracts (`campaigns/dripped/PLAN.md`), a workspace of their own, built for size.
  - `nft`: GAUDY's SEP-50 token, bound to its address: every transfer and approval refuses. Only an operator, the campaign's server, mints, at most one token per address and per word. A mint registers the word's name in the Stellar Registry, the contract as its owner, when the name is free and the address consented. The contract is also the deployer of every campaign `C` address: `deploy` puts the placeholder there.
  - `placeholder`: what stands at a sold `C` address. Its constructor consents to the address's name; its one function, `upgrade`, takes the payer's signature.
- `ledger/`: the mainnet books, written by `gaudy ledger sync` and committed and pushed by its 6-hourly job (`scripts/launchd/`). Sales are never edited: `void` takes one out of the totals.
- `web/`: the page, vanilla JS and one CSS.
  - `app.js`: the drop. It sets classes and text; every visual decision lives in `theme.css`. YOURS links a bought account to Skychart as `#add=G…&word=…`, which Skychart's `src/lib/gaudy-link.ts` reads.
  - `drips.js`: the goo under an address on its card.
  - `pkg/`: the module (`make wasm`, not committed), about 196 KB gzipped. `[profile.web]` leaves link-time optimisation off on purpose (`docs/browser.md`).
  - `src/grind/`: the engine workers, their pool and protocol, and `grinder.js`, which merges their slices and gives each find the engine that sells it. `gpu.js` and `shader.js` (WGSL): one more worker that grinds `G` on the GPU, on desktops with WebGPU.
  - `src/net/`: every network call. `campaign.js` (the campaign's server: a tab's session, a card's claim, a sale's payment and delivery), `cache.js` (lazy, single-flight, TTL, backoff), `rpc.js` (failover), `stellar.js` (base reserve, account, existence, and a sale's send, lookup and wait), `horizon.js` (a wallet's payments of the last year, an old transaction), `reflector.js` (Reflector's prices, simulated), `registry.js` (whether the campaign's registry holds a name, simulated), `rate.js` (the live XLM/EUR rate), `kraken.js` (the rate of a sale older than Reflector's 18 h).
  - `src/campaign/token.js`: a campaign card's NFT on a canvas, from the folder's art (`./campaign/`: `dev.ts` serves it, `build.ts` copies it).
  - `src/sale/`: `account.js` and `contract.js`, the two sales, and `answer.js`, what a sale that did not land means; `escrows.js`, `C` sales in IndexedDB; `purchases.js` and `receipt.js`, a wallet's sales and their receipts. `sale.test.js`: every answer the chain can give a sale, on a scripted RPC.
  - `splash.js`, `art-painter.js`: the splash every load opens on, GAUDY the melted painter, with the live find. It shows only real data, and app.js keeps the find it presents; once it has one, the grinders rest until ENTER. `art-ibex.js`: the splash while a campaign runs (`<html data-campaign>`, set by `dev.ts` and `build.ts`): the painter, his coat faded out, and under his dripping head a whole ibex going through the levels as his acid pours (the frames of the campaign's `splash/`, which `tools/splash.py` composes from its art), with the campaign's lore.
  - `pwa.ts`, `reload.js`, `manifest.webmanifest`: the PWA. The build writes `sw.js` last; `startReload({ busy })` reloads into a new release unless it would lose something: a card, a hunt or its finds, a paused feed, BOUGHT, a wallet being connected.
  - `build.ts`: the deployable site in `web/out/`, every asset content-hashed and its URLs rewritten, with `_headers` (the CSP) from the config. `licences.ts`: `legal/licences.html`, the licence texts of the crates in the module, the npm packages in the bundles and the fonts, which the build writes from what it ships. `gate.js`: the splash gate, run before the first paint (no inline script). `dev.ts`: the page on localhost.
  - `bench/`: the speed bench (`docs/browser.md`), and `make wasm-check`'s two checks of the built module: `random.js`, its randomness, and `check.js`, its kernels. `e2e/`: the end-to-end tests.
  - `legal/`: Impressum, Privacy, Terms, linked from the one footer line; Licences, written by the build, linked from the Terms.

## The sale, and what it does not stop

The module builds every transaction it signs, from the find's price and the compiled `PAY_TO` and network, so normal use and scripts calling its exports cannot get a `G` key without paying. It does not stop someone who reads the module's memory or patches the binary, nor, for a `C` sale, anyone who opens the escrow with its key, public in the config, or passes `releaseContract` a forged success result. A sale is at most 50 XLM; the owner accepts that risk (`docs/security.md`).

## Pricing

`price = min(cap, step(letters) × top × tier)`, in stroops (`vanity::pricing`). `letters` is what a match fixes after the kind letter, `bits / 5` rounded up. `top` (×2) applies when it fixes character 1 (`GALAXY…`, `GDEGEN…`). The tier is the word's: legendary ×3, cool ×1.5, plain ×1, and custom strings count as plain. An address costs its priciest span, the hunt's included, so a hunt never sells a word below its price; a hunt's span takes the tier of the words its pattern spells. Denied words are never quoted, hunted or reported. Steps, multipliers, the 50 XLM cap and the feed bars are in `config/gaudy.toml`; `gaudy rates` shows how often each tier turns up at a given speed.

Prices read in XLM, what the buyer pays, with the euro value small beside them. That is the owner's choice: PrAG §9 asks for the euro at least as prominent, a risk the owner accepts. Feed rows carry no price.

The page saves no order confirmation: RECEIPT prints the sale on demand; a phone shows it, to share or print. FAGG §18(1) Z 11 ends the right of withdrawal only with a confirmation on a durable medium, so a buyer may keep it. The Terms give the 14 days, withdrawal by email or post, and the model form (FAGG §4(1) Z 8); the owner wants no withdrawal function on the site (§13a). The owner accepts these risks and keeps the consent line as it is.

The feed shows one find per window (`window_ms`): the highest tier, then the priciest, whose words are not cooling down (`cooldown_secs`), one row per word.

## Rules

- Tests protect the buyer's flows, end to end: `make e2e` through the page, `make smoke` through the module alone. A unit test is only for what no flow can reach and nobody would notice: prices, denied words, finds a filter loses, keys or salts sold wrong, forged input, answers the chain gives at its own time, escrows of earlier releases, VAT. It checks behaviour, so a rewrite that keeps it passes. No tests per helper, no property tests, no fuzzing.
- Every price comes from `vanity::pricing` through `Target::appraise`; nothing else computes one.
- No export of the module returns a key. A found key lives in its worker's memory, zeroized when the page forgets the find or the sale lands.
- Randomness comes from `vanity::random` alone, which lint enforces: `crypto.getRandomValues`, no seed, no clock. A generator that fails or is plainly broken stops the module, with no fallback.
- The GPU only ever adds to the WebAssembly workers, which grind without it: phones and tablets never use theirs, and one that is missing, fails its probe, errs or keeps stalling is left out. It gets public data only and answers with positions. `?grind=cpu` leaves it alone, `?grind=gpu` runs it by itself.
- Every network call goes through `web/src/net/`: lazy, cached for the source's interval, single-flight, with backoff. Watching the feed makes none, and the splash grinds only until its first find. A price on screen (a quote, a find, the card) reads the live rate, two RPC calls per 5-minute oracle step; a `G` card reads the ledger for the funding (cached 60 s); a purchase reads the wallet's account and the address's existence, then sends and asks until the network answers; a visit reads each `C` sale a closed tab left, once; a receipt makes one rate call; BOUGHT reads the wallet's payments from Horizon once, again after a sale. While a campaign runs, the first find or card asks its server for the tab's session once (each find's NFT is drawn in the page), then a card asks the registry once whether its name is taken (one simulation, cached a minute), asks for the claim once a wallet is connected and again at BUY NOW, and after a sale sends the payment and follows its delivery.
- Only a definitive answer from the chain settles a sale (`docs/sale.md`). Once a sale is sent, an error says nothing about whether money moved: it never shows "nothing moved", and never deletes a `C` escrow. A landed one goes only once the buyer closes its salt's card, up for a second or more, and every release opens the escrows of earlier ones.
- Every sale carries a hash memo: the 32 raw bytes of the address it pays for. Payments to `PAY_TO` are the sales ledger on chain.
- Only mainnet builds are deployed. Testnet is for local work: a deployed testnet page adds nothing.
- Test wallets are throwaway testnet keys made by the tests. No secret lives in this repository; the escrow key in the config is public by design.

## Commands

```bash
make dev         # the module and the wallet kit, then the page on http://localhost:8644/
make test        # cargo test for the workspace and the contracts, and bun test for the sale's answers
make lint        # clippy, for the browser's module too, rustfmt --check, and the campaign server's types
make wasm        # the module into web/pkg/
make web         # the deployable site into web/out/
make smoke       # real G and C sales on testnet through the module and the page's sale code
make contracts   # the campaign's contracts
make nft-smoke   # the campaign's contracts on testnet with the real registry, freshly deployed: tokens, names, consents, the supply's end
make campaign-dev    # the campaign's server ready on testnet: a throwaway operator in worker/.dev.vars; run it as the launch configuration `campaign` (:8645)
make campaign-smoke  # G and C sales on testnet through that running server, and the payments that buy nothing
cd web/e2e && bunx playwright test campaign.spec.ts --project chromium  # the campaign's card and sales in a browser, on the page at :8644 and that server
make e2e         # the built site end to end on testnet, in a browser; its GPU tests fail without a real GPU
make ledger-check  # gaudy ledger sync on testnet's sales
make probe       # every RPC, Horizon and Kraken endpoint, CORS and each method, before a deploy
make bench       # native kernel throughput
make bench-web   # the browser bench, for phones too
make wasm-check  # inside the SIMD128 module, in V8 and JavaScriptCore: a broken random generator stops it, every hit of a few hunts re-derived, and as many hits as the odds give
make deploy-pages GAUDY_NETWORK=mainnet  # build and publish web/out on Radicle Pages (gaudy.dev); mainnet only
make live        # whether gaudy.dev serves the pages branch
cargo run --release -p gaudy-cli -- quote degen
cargo run --release -p gaudy-cli -- rates
cargo run --release -p gaudy-cli -- ledger --network mainnet sync
cargo run --release -p gaudy-cli -- campaign           # the manifest's hash, for the NFT contract's set_manifest
```

The `pages` branch holds only the built site, never the source; `make pages-init` made it once. The old server lives in history: `git checkout server-baseline`.

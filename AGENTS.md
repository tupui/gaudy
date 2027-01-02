# AGENTS.md

GAUDY sells vanity Stellar addresses as a live drop. The site is static: the visitor's browser grinds keys in Web Workers, prices what it finds, builds the sale and checks the payment, all in a WebAssembly module compiled from this repository. There is no server of ours, but a campaign's (`worker/`), which only delivers its tokens. A buyer pauses the feed or hunts a word, connects a wallet, ticks the consent and presses BUY NOW.

- **`G…`**: one atomic transaction from the buyer's wallet. It pays the price to `PAY_TO`, creates the vanity account with the wallet's own XLM, and makes the wallet the account's only signer, with the found key's weight at 0 and the thresholds at 1. The module signs that transaction only; no key ever leaves it.
- **`C…`**: salts for the buyer's own deployer. The salt stays sealed until the payment that names the contract succeeds.

## Layout

- `config/gaudy.toml`: the one configuration: prices, word lists, feed bars, sale, seller, escrow key, networks. `crates/vanity/build.rs` checks it and compiles it into `vanity::site`. `GAUDY_NETWORK` (from `.env`, testnet unless set) picks the network of the command line; the page has both networks' modules, and the campaign's server serves both.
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
- `crates/nft`: the running campaign (`[campaign] active` in the config), compiled from its folder in `campaigns/` by `build.rs`, which checks it (`folder.rs`): its settings, levels, the lore's stops, crews and the art's manifest, whose hash the NFT contract keeps. `Crew::draw` is the one draw of a token's traits, from what the token stores: crew, level, tier and seed; it also gives each drawn piece's odds, for the hunt and the card. Without a campaign, or in a build for a network the campaign has no contracts on, `CAMPAIGN` is `None` and the sale is the plain address's. `LANDING`, what the page opens on, is there on every network.
- `campaigns/`: one folder per campaign (`campaign.toml`, `art/<crew>/NN-slot/<option>[@level].webp` with `art.toml`, `tools/`, `PLAN.md`), and `deny.txt`, the names no art may hold.
- `crates/web`: the browser module, wasm-bindgen wrappers over the core. Its exports are the attack surface: none returns a key, and a salt only from `releaseContract`. `campaign`, `claim`, `drawToken`, `nonce` (a session's), `tokenSeed` (an address's draw in that session) and `tokenCall` and `registryCall` (whether a word has its token, who holds its name), `consentPreimage` (what a wallet signs for its name), `tokenKey` and `readToken` (the NFTs on chain) serve the campaign's finds, its card, its splash and its server, which runs this same module.
- `crates/cli`: `gaudy`, the operator's command line: `grind`, `quote`, `rates`, `ledger` (the books, `docs/bookkeeping.md`), and `campaign` (the manifest's hash, an address's claim, a seed's draw).
- `worker/`: the campaign's server, a Cloudflare Worker that runs its own build of the module (`worker/pkg`, `make worker-wasm`: the page's, plus the renderer, the art and every network's contracts). One server for every network, `gaudy-campaign` on workers.dev (`wrangler deploy`): each call names its network with `?network=`, and each network has its own operator, luck key (`TESTNET_…`, `MAINNET_…`) and `Desk`. A network without contracts in `campaign.toml` or without keys is refused. The Worker (`index.ts`) only lets a call in; the network's `Desk` answers it (`api.ts`) inside its Durable Object, since a claim takes some 100 ms of CPU and a Worker's request has 10 on Cloudflare's Free plan. Sessions and their luck, claims keyed by the session that made them (only that session's nonce gets a sale its NFT; a token stores its hash), a claim refused for a word whose token or name is taken (each sells once), a word held for the signed payment about to buy it until the chain says it landed or never will, and to a page that sells for another NFT contract, the payment check on chain (a `C` address is deployed from its payment and salt alone, claim or not), then one delivery per alarm, retried until it lands: the placeholder, the token's picture and metadata (`nft::render`, pinned on Filebase's IPFS, `ipfs.ts`), the name and the mint with the metadata's CID. `dev.ts` runs it locally with the Filebase token from the Keychain (item gaudy, account production), never in a file of the repository. One Durable Object, `Desk`, keeps it all (`campaigns/dripped/PLAN.md`, The server).
- `contracts/`: the campaign's Soroban contracts (`campaigns/dripped/PLAN.md`), a workspace of their own, built for size.
  - `nft`: GAUDY's SEP-50 token, bound to its address: every transfer and approval refuses. Only an operator, the campaign's server, mints, at most one token per address and per word. A mint registers the word's name in the Stellar Registry, the contract as its owner, when the name is free: a `C` among the registry's contracts, a `G` among its accounts, which its consent allows. The contract is also the deployer of every campaign `C` address: `deploy` puts the placeholder there.
  - `placeholder`: what stands at a sold `C` address. Its one function, `upgrade`, takes the payer's signature.
  - `correct`: the step that gives a token back its word's first letter, lost in the sales before January 2027, in the token, its picture and its name: `scripts/correct-word.ts` (`campaigns/dripped/RUNBOOK.md`).
  - `migrate`: the step between two versions of `nft` when the art or the placeholder changes. New art goes into the contract that sells, never into a new one: `scripts/campaign-deploy.ts <network> upgrade` keeps its id, tokens, words and count.
- `ledger/`: the mainnet books, written by `gaudy ledger sync` and committed and pushed by its 6-hourly job (`scripts/launchd/`). Sales are never edited: `void` takes one out of the totals.
- `web/`: the page, vanilla JS and one CSS.
  - `app.js`: the drop, its views (FEED, GALLERY, YOURS), Help, and the one card that buys an address and shows one sold. It sets classes and text; every visual decision lives in `theme.css` (`docs/design.md`). The card links a bought account to Stratum (NEW TX), to transact from it, and to Skychart as `#add=G…&word=…`, which Skychart's `src/lib/gaudy-link.ts` reads.
  - `drips.js`: the goo under an address on its card.
  - `pkg/`: the module (`make wasm`, not committed), about 229 KB gzipped. `[profile.web]` leaves link-time optimisation off on purpose (`docs/browser.md`).
  - `src/grind/`: the engine workers, their pool and protocol, and `grinder.js`, which merges their slices, gives each find the engine that sells it, and rests them all while the page is hidden or a card is open. `gpu.js` and `shader.js` (WGSL): one more worker that grinds `G` on the GPU, on desktops with WebGPU.
  - `src/net/`: every network call. `campaign.js` (the campaign's server: a tab's session, a card's claim, a sale's payment and delivery), `cache.js` (lazy, single-flight, TTL, backoff), `rpc.js` (failover), `stellar.js` (base reserve, account, existence, and a sale's send, lookup and wait), `horizon.js` (a wallet's payments of the last year, an old transaction), `reflector.js` (Reflector's prices, simulated), `tokens.js` (the campaign's NFTs from their entries on chain, and whether the last one is out), `registry.js` (whether a campaign's word is taken, its token or its name, simulated), `rate.js` (the live XLM/EUR rate), `kraken.js` (the rate of a sale older than Reflector's 18 h).
  - `src/campaign/token.js`: a campaign card's NFT on a canvas, from the folder's art (`./campaign/`: `dev.ts` serves it, `build.ts` copies it).
  - `src/sale/`: `account.js` and `contract.js`, the two sales, each an offer (every read, and the transaction built) and its payment (the wallet, then the network), and `answer.js`, what a sale that did not land means; `escrows.js`, `C` sales in IndexedDB, and a campaign's sales its server has still to deliver, which a later visit tells it again; one database per network and per kind of record; `purchases.js` and `receipt.js`, a wallet's sales and their receipts. `sale.test.js`: every answer the chain can give a sale, on a scripted RPC.
  - `splash.js`, `art-painter.js`: the splash every load opens on, GAUDY the melted painter, with the live find. It shows only real data, and app.js keeps the find it presents; once it has one, the grinders rest until ENTER. `art-ibex.js`: the splash while a campaign runs (`<html data-campaign>`, set by `dev.ts` and `build.ts`): the painter, his coat faded out, and under him Sepp, an ibex, and Nix, an anglerfish, sunk in the dark, her lure lit. Once, on load, he melts on them from his own paint, a simulation in vectors (`src/campaign/melt.js`) over his traced picture (`splash/painter.svg`): his eyes flare, drips he paints swell, pinch off and fall from his jaw, his chin and his palm, and what lands on Nix and Sepp coats them as viscous goo, drips off their edges, runs down them level by level and leaves them Molten (the members' frames and his vector in the campaign's `splash/`, which `tools/splash.py` composes from the art and traces from his picture).
  - `pwa.ts`, `reload.js`, `manifest.webmanifest`: the PWA. The build writes `sw.js` last; `startReload({ busy })` reloads into a new release unless it would lose something: a card, a hunt or its finds, a paused feed, the gallery, YOURS or Help, a wallet being connected.
  - `active.ts`: the running campaign's folder, for the page's and the campaign's scripts.
  - `build.ts`: the deployable site in `web/out/`, every asset content-hashed and its URLs rewritten, with `_headers` (the CSP) from the config. `licences.ts`: `legal/licences.html`, the licence texts of the crates in the module, the npm packages in the bundles and the fonts, which the build writes from what it ships. `gate.js`: the splash gate, run before the first paint (no inline script), and the page's network: mainnet, or testnet with `?network=testnet`. `dev.ts`: the page on localhost, on testnet unless `?network=mainnet`.
  - `bench/`: the speed bench (`docs/browser.md`), and `make wasm-check`'s two checks of the built module: `random.js`, its randomness, and `check.js`, its kernels. `e2e/`: the end-to-end tests, and in `e2e/design/` what draws the design canvas.
  - `legal/`: Impressum, Privacy, Terms, linked from the one footer line; Licences, written by the build, linked from the Terms.

## Design

The design is one Claude Design canvas, [Gaudy design](https://claude.ai/artifact/G7jNQ4gTUmJ9PD6ppa6f1G), private to its owner until shared from its Share menu. Read it with the Artifact tools: `project/canvas.json` for the boards, `project/<board>.dc.html` for one. Its first board maps the flows, beside the colours and type; then one row per flow, each board the running page's own screen. `docs/design.md` says why the page looks as it does, `web/theme.css` holds the values.

A board is the spec for what its screen shows and says. The addresses, words, prices, counts and speed on it are examples: the pictures are taken on testnet, without its strip.

- A UI change redraws its boards and republishes the canvas with the commit. A new screen or state gets a line in `web/e2e/design/screens.ts`, a step in `capture.ts` and a row below; a new way through the page, an arrow in `map.ts`.
- A board edit, or a comment on one, is a brief: change the code, then redraw the board.
- Where a board and the code disagree, say which one is stale and fix it.
- The canvas holds what the page is, no variants and no history, on 40 boards at most: with 41, the overview left one blank. An idea is drawn on a canvas of its own until it is built.
- The map names the commit it was drawn from. To find drift: `git diff --stat <that commit>..HEAD -- web/index.html web/app.js web/theme.css web/splash.js web/art-ibex.js campaigns/dripped/campaign.toml`.
- Without the Artifact tools, name the boards that need the change in your summary.

To redraw (all of it lands in `web/e2e/design-out/`, not committed):

1. `make design`: every screen, through a G and a C sale on testnet and the deployed campaign server. For some only: `cd web/e2e && bunx playwright test -c design.config.ts -g "<test>"`, on a built site; the tests after the G sale need it.
2. Look at the pictures in `design-out/shots/`, and upload the `.webp` of those that changed to the canvas. Write each one's url under its board's name in `design-out/uploads.json`.
3. Read `project/canvas.json` from the canvas right then, since the owner moves and edits boards by hand, and the boards you replace. Then `cd web/e2e && bun design/boards.ts <that file> <commit>` writes the boards and the index into `design-out/project/`. A board already on the canvas keeps its place, and one without a new picture stays as it is.
4. Publish `design-out/project/` to the canvas.

| Row | Boards | Code (under `web/`) |
|---|---|---|
| Map | `Main` | `e2e/design/map.ts` |
| Look, beside the map | `Look` | `theme.css`, `:root` |
| Arrive | `Splash`, `SplashEnd`, `SplashPhone`, `SocialCard` | `splash.js`, `art-ibex.js`, `src/campaign/melt.js`, its texts in `campaigns/dripped/campaign.toml`; the social card is `?card`, the painter and the mark alone, saved to `assets/card.png` by `capture.ts` |
| Find an address | `Feed`, `HuntPlaces`, `HuntRunning`, `HuntFound`, `HuntTaken`, `FeedPhone`, `HuntPlacesPhone`, `HuntFoundPhone` | `app.js`: `row`, `setPaused`, `onWord`, `paintChips`, `paintHunting`, `paintFound`, `paintFoundMember`, `paintTraits`, `stopIfTaken` |
| Buy a G account | `Card`, `CardWallet`, `CardName`, `CardReady`, `CardSending`, `Bought`, `CardPhone`, `BoughtPhone` | `app.js`: `openCard`, `PHASES`, `paintNft`, `tokenLines`, `win`; `drips.js`, `src/campaign/token.js`, `src/sale/account.js` |
| Buy a C contract | `CardContract`, `BoughtContract` | the same, `paintDeploy`, `src/sale/contract.js` |
| A sale that stops | `Refused`, `NoSignal`, `Stops` | `app.js`: `LOSSES`, `lose`; `src/sale/answer.js`, `docs/sale.md` |
| Come back to what you own | `YoursNoWallet`, `YoursEmpty`, `Yours`, `YoursCard`, `YoursPhone`, `ReceiptPhone` | `app.js`: `openYours`, `salesOf`, `soldTile`, `openSold`, `paintOwn`, `fillReceipt`; `src/sale/purchases.js`, `src/sale/receipt.js` |
| Look around the gallery | `Gallery`, `Lore`, `GalleryFilter`, `GalleryCard`, `GalleryPhone` | `app.js`: `openGallery`, `paintGallery`, `openLore`, `loreStop`, `loreMelt`; `src/net/tokens.js` |
| Get help | `Help`, `HelpPhone` | `index.html`, `#help` |

Not drawn: the legal pages, the paused feed, the printed receipt (the phone's, on one page), the TESTNET strip, a phone held sideways, the phone's stopped sales, a build without the campaign (the deployer field, a contract's salt), the splash on a network without the campaign's contracts (`soon`), a card whose server refuses or whose word gets no name, a contract paid in a tab closed since, a sold row of the feed, a stopped grinder, and the gallery and YOURS while the network does not answer.

## The sale, and what it does not stop

The module builds every transaction it signs, from the find's price and the compiled `PAY_TO` and network, so normal use and scripts calling its exports cannot get a `G` key without paying. It does not stop someone who reads the module's memory or patches the binary, nor, for a `C` sale, anyone who opens the escrow with its key, public in the config, or passes `releaseContract` a forged success result. A sale is at most 50 XLM; the owner accepts that risk (`docs/security.md`).

## Pricing

`price = min(cap, step(letters) × top × tier)`, in stroops (`vanity::pricing`). `letters` is what a match fixes after the kind letter, `bits / 5` rounded up. `top` (×2) applies when it fixes character 1 (`GALAXY…`, `GDEGEN…`). The tier is the word's: legendary ×3, cool ×1.5, plain ×1, and custom strings count as plain. An address costs its priciest span, the hunt's included, so a hunt never sells a word below its price; a hunt's span takes the tier of the words its pattern spells. Denied words are never quoted, hunted or reported. Steps, multipliers, the 50 XLM cap and the feed bars are in `config/gaudy.toml`; `gaudy rates` shows how often each tier turns up at a given speed.

Prices read in XLM, what the buyer pays, with the euro value small beside them. That is the owner's choice: PrAG §9 asks for the euro at least as prominent, a risk the owner accepts. Feed rows carry no price.

The page saves no order confirmation: Receipt prints the sale on demand; a phone shows it, to share or print. FAGG §18(1) Z 11 ends the right of withdrawal only with a confirmation on a durable medium, so a buyer may keep it. The Terms give the 14 days, withdrawal by email or post, and the model form (FAGG §4(1) Z 8); the owner wants no withdrawal function on the site (§13a). The owner accepts these risks and keeps the consent line as it is.

The feed shows one find per window (`window_ms`): the first whose words are not cooling down (`cooldown_secs`), one row per word, so a legendary word is as rare on the rows as in the grind. The splash takes the best of its window.

## Rules

- Tests protect the buyer's flows, end to end: `make e2e` through the page, `make smoke` through the module alone. A unit test is only for what no flow can reach and nobody would notice: prices, denied words, finds a filter loses, keys or salts sold wrong, forged input, answers the chain gives at its own time, escrows of earlier releases, VAT. It checks behaviour, so a rewrite that keeps it passes. No tests per helper, no property tests, no fuzzing.
- Every price comes from `vanity::pricing` through `Target::appraise`; nothing else computes one.
- No export of the module returns a key. A found key lives in its worker's memory, zeroized when the page forgets the find or the sale lands.
- Randomness comes from `vanity::random` alone, which lint enforces: `crypto.getRandomValues`, no seed, no clock. A generator that fails or is plainly broken stops the module, with no fallback.
- The GPU only ever adds to the WebAssembly workers, which grind without it: phones and tablets never use theirs, and one that is missing, fails its probe, errs or keeps stalling is left out. It gets public data only and answers with positions. `?grind=cpu` leaves it alone, `?grind=gpu` runs it by itself.
- Every network call goes through `web/src/net/`: lazy, cached for the source's interval, single-flight, with backoff. Watching the feed makes none, and the splash grinds only until its first find; while a campaign runs it reads one entry, whether the last NFT is out. A price on screen (a quote, a find, the card) reads the live rate, two RPC calls per 5-minute oracle step; a `G` card reads the ledger for the funding (cached 60 s); a purchase reads the base reserve, the wallet's account and the address's existence, then sends, again only while no node has taken it, and asks until the network answers; a visit reads each `C` sale a closed tab left, once; a receipt reads the rate at its sale's time and, while a campaign runs, its NFT on chain; YOURS, and the gallery once a wallet is connected, read the wallet's payments from Horizon once, again after a sale; the gallery and YOURS read the campaign's NFTs, 200 a request, all of them once a visit and then only new ones, at most once a minute; TRY AGAIN on a failed sale reads the ledger afresh. While a campaign runs, the first find or card asks its server for the tab's session once (each find's NFT is drawn in the page), then a hunt and a card ask once whether their word is taken (two simulations, its token and its name, cached a minute), asks for the claim once a wallet is connected and again when the buyer ticks the consent, has the word held between the wallet's signature and the send, and after a sale sends the payment and follows its delivery; a visit tells it again of each sale a closed tab left undelivered, once (a `G` sale whose hash the tab never learnt is found as its account's first operation, one Horizon read).
- One press opens at most one wallet window, and nothing is awaited before it: browsers block any other. So the reads of a sale run when the buyer ticks the consent, a name is signed on its own press, and BUY NOW only pays.
- Only a definitive answer from the chain settles a sale (`docs/sale.md`). Once a sale is sent, an error says nothing about whether money moved: it never shows "nothing moved", and never deletes a `C` escrow. A landed one goes once the buyer closes its salt's card, up for a second or more, or, for a campaign's, once its server has delivered; every release opens the escrows of earlier ones.
- Every sale carries a hash memo: the 32 raw bytes of the address it pays for. Payments to `PAY_TO` are the sales ledger on chain.
- One site, one page, at the root: mainnet, and testnet only with `?network=testnet`, no path, no redirect, no second build. `gate.js` sets `<html data-network>` before the first paint, and `app.js` loads that network's module (`pkg/mainnet_bg.wasm`, `pkg/gaudy_bg.wasm`, one glue) and refuses any other. Both open on the campaign's landing (`landing()`); where the campaign has no contracts yet, its line is `soon` and cards show no NFT. Testnet says TESTNET on every screen, never on the social card, one picture for both networks, and IndexedDB and session storage are named by network, so neither ever reads the other's sales. A testnet sale releases nothing of value on mainnet: signatures bind the network's passphrase, a `C` id includes the network's, and a found key never leaves the module.
- Test wallets are throwaway testnet keys made by the tests. No secret lives in this repository; the escrow key in the config is public by design.

## Commands

```bash
make dev         # the module and the wallet kit, then the page on http://localhost:8644/
make demo        # the same page on the deployed campaign server: a campaign sale on testnet with nothing else running
make test        # cargo test for the workspace and the contracts, and bun test for the sale's answers
make lint        # clippy, for the browser's module too, rustfmt --check, and the campaign server's types
make wasm        # both networks' modules into web/pkg/
make web         # the deployable site into web/out/
make smoke       # real G and C sales on testnet through the module and the page's sale code
make contracts   # the campaign's contracts
make nft-smoke   # the campaign's contracts on testnet with the real registry, freshly deployed: tokens, names, consents, the supply's end
make campaign-dev    # the campaign's server ready on testnet: a throwaway operator in worker/.dev.vars; run it as the launch configuration `campaign` (:8645), which asks the Keychain for the Filebase token
make campaign-smoke  # G and C sales on testnet through that running server: the token rendered, pinned and minted, and the payments that buy nothing
CAMPAIGN_SERVER=https://gaudy-campaign.tansu-964.workers.dev make campaign-smoke  # the same on the deployed server, on testnet
cd web/e2e && bunx playwright test campaign.spec.ts --project chromium  # the campaign's card and sales in a browser, on the page at :8644 and that server
make e2e         # the built site end to end on testnet without the campaign; its GPU tests fail without a real GPU
make campaign-e2e  # the site as it deploys, in a browser with ?network=testnet on the deployed campaign server, and a testnet sale the page never shows on mainnet
bun scripts/campaign-deploy.ts testnet  # a fresh NFT contract for a new campaign, written into campaign.toml (campaigns/dripped/RUNBOOK.md)
bun scripts/campaign-deploy.ts testnet upgrade  # the campaign's own contract to this build's code and art, in place
make design      # pictures of every screen for the design canvas (Design, above)
make ledger-check  # gaudy ledger sync on testnet's sales
make probe       # every RPC, Horizon and Kraken endpoint, CORS and each method, before a deploy
make bench       # native kernel throughput
make bench-web   # the browser bench, for phones too
make wasm-check  # inside the SIMD128 module, in V8 and JavaScriptCore: a broken random generator stops it, every hit of a few hunts re-derived, and as many hits as the odds give
make deploy-pages  # build the site (make wasm web) and publish it on Radicle Pages (gaudy.dev)
make live        # whether gaudy.dev serves the pages branch
cargo run --release -p gaudy-cli -- quote degen
cargo run --release -p gaudy-cli -- rates
cargo run --release -p gaudy-cli -- ledger --network mainnet sync
cargo run --release -p gaudy-cli -- ledger --network mainnet report --period 2026-Q4 --pdf <file>  # the accountant's list of sales
cargo run --release -p gaudy-cli -- campaign           # the manifest's hash, for the NFT contract's set_manifest
```

The `pages` branch holds only the built site, never the source; `make pages-init` made it once.

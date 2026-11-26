# AGENTS.md

GAUDY: vanity Stellar addresses sold as a live drop. The server grinds, and the page streams addresses that look like words. A buyer pauses the feed, connects a wallet, grabs one and signs.

- **`G…`**: one atomic transaction from the buyer's wallet. It pays our fee to `PAY_TO`, creates the vanity account with its own XLM, and becomes the account's only signer with our master weight at 0. We send no XLM and hand out no secret.
- **`C…`**: we grind salts for the buyer's own deployer and reveal the salt once the payment succeeds.
- **Already on chain**: a `G` that already exists is dumped and written to `incidents.jsonl`; a `C` with an instance is dropped.

## Layout

- `crates/vanity`: the core, with no I/O.
  - `layout`: strkey bits and patterns.
  - `words`: the word index.
  - `grind`: the `Matcher`/`Walker` traits, the `Grinder` threads, and `verify`, which re-derives every hit the slow way before it leaves.
  - `g_ref`: the reference `G` kernel, built on dalek's public API, and the oracle.
  - `contract`: contract ids and the salt kernel.
  - `key`: `VanityKey`, a walked scalar that signs through `ed25519_dalek::hazmat::raw_sign` only after checking `scalar·B`.
  - `handover`: the offers a wallet signs, checking the signed transaction is exactly the one offered, and the final envelope.
- `crates/fast`: the fast `G` kernel, a batched affine walk on fiat-crypto field ops, tested against `g_ref`.
- `crates/server`: the binary `vanity` (axum, Stellar RPC, SQLite for finished orders).
- `web/`: one static page (vanilla JS, one CSS), served by the server. `web/mock.ts` serves it on fake data.
  - `splash.js`, `art-painter.js`: the splash every load opens on, GAUDY the melted painter in front of the drop. A gate in `index.html`'s `<head>` sets it up before the first paint (`?card` renders the 1200×630 social card, `assets/card.png`). It shows only real data: live hits, and before one arrives, real addresses from keys the browser makes and discards (WebCrypto Ed25519), or nothing where that is missing. app.js feeds it `offer`, `rate` and `gone`; it has no failure state of its own, the drop shows those; while it is up it holds the keyboard and makes the rest of the page inert.
- `words/degen.txt`: the bundled word list.

## Measured

`make bench`, release, one Apple M1 performance core, 2026-11-26:

| Kernel | keys/s, pure kernel | keys/s, with the degen word index |
|---|---|---|
| `g_ref::RefWalker` (batch 1024) | 3.66 M | 3.66 M |
| `fast::FastWalker` (half batch 256) | 12.1 M | 11.7 M |
| `contract::SaltWalker` (batch 1024) | 48.6 M | 46.5 M |

`FastWalker` costs about 5.5 field multiplications per candidate on the prefix path; a hit adds 2 for the sign of `x`. Expected tries are `2^bits`. At one core, a 5-character word (25 bits) takes about 3 s, 6 characters about 90 s, and 7 characters about 50 min. Divide by the number of cores in use.

## Rules

- A `G` scalar never touches disk. It lives in memory from the hit to the handover and is dropped after.
- Our one signature, the vanity key's, is added only by the server, right before it submits. The wallet signs the unsigned offer first.
- Every sale carries a hash memo: the 32 raw bytes of the address it pays for. Payments to `PAY_TO` are the sales ledger on chain.
- Anything that signs or builds a transaction lives in `crates/vanity` with tests. The server only wires it up.
- The server holds no long-lived secret: `PAY_TO` is a public address. Test wallets in scripts are throwaway testnet keys.

## API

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
make bench       # kernel throughput
make serve       # the server on testnet, from .env
make smoke       # testnet end to end
make deploy-pages  # publish web/ on Radicle Pages (gaudy.dev), from the pages worktree
make live        # whether gaudy.dev serves the pages branch
```

The `pages` branch holds only the static allowlist, never the source. `make pages-init` made it once. The page still calls its API at the same origin, so on Radicle Pages it shows SERVER DOWN until it has a backend.

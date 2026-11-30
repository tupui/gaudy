# Operating GAUDY

GAUDY has nothing to run: the site is static files, and every visitor's
browser does the work. Operating it means setting the config, building, and
deploying, plus keeping the books with `gaudy ledger`.

## The config

[config/gaudy.toml](../config/gaudy.toml) holds everything the site and the
command line share:

- `[price]`: the steps by letters, the premium from the top, the tier
  multipliers and the cap;
- `[words]`: the four lists ([words/README.md](../words/README.md));
- `[feed]`: the fewest letters a word of each tier needs to show, the window
  in which the feed keeps its best find, and how long a word waits before it
  shows again;
- `[sale]`: the fee per operation, the starting balance margin for a new
  account, how long a sale transaction stays valid, and the VAT rate;
- `[seller]`: the lines printed on receipts;
- `[escrow]`: the key that seals a pending contract salt in the browser. It
  ships in every build, so it is not a secret. Never change it once mainnet
  sells, or a pending salt can no longer be opened;
- `[network.testnet]` and `[network.mainnet]`: the passphrase, `PAY_TO`, the
  RPC endpoints in order, Horizon, the explorer, and the two Reflector
  oracles.

`crates/vanity/build.rs` checks the whole file and the word lists at build
time and refuses anything malformed. A change needs a rebuild of the module
and of the command line.

`gaudy rates` prints how often each tier turns up at a given speed, to set the
`[feed]` bars:

```bash
cargo run --release -p gaudy-cli -- rates --keys-per-sec 180e6
```

## Builds

The network of a build is `GAUDY_NETWORK`, read from `.env` (copy
`.env.example`), testnet unless it says `mainnet`. A build for a network
without `pay_to` fails.

```bash
make wasm        # the module into web/pkg/
make web         # the deployable site into web/out/, hashed, with _headers
bun web/dev.ts   # the page from web/ on http://localhost:8644/
```

The module needs Rust's `wasm32-unknown-unknown` target, `wasm-bindgen`
0.2.130 (the version of the crate) and `wasm-opt`.

## Deploying

Only mainnet builds are deployed. The site is published on Radicle Pages at
<https://gaudy.dev> from the `pages` branch, which holds only `web/out`.

```bash
make probe                                # every endpoint the page calls answers, with CORS
make deploy-pages GAUDY_NETWORK=mainnet   # builds, then refuses anything but a mainnet build
make live                                 # gaudy.dev serves the pages branch
```

`deploy-pages` needs a clean tree, since a publish names the commit it was
built from. It builds the module and the site, checks the network compiled
into `web/out`, and pushes the `pages` branch to Radicle.

A new release reaches open pages through the service worker: the page reloads
into it, unless that would lose something, such as a card, a hunt or its finds, and
then once it is over.

## Requests from buyers

The Terms promise two answers by email or post, both from `legal@`:

- **A withdrawal.** Within 14 days of a sale, while the buyer still has the
  right (the Terms, *Right of withdrawal*): refund the price within 14 days, in
  XLM to the wallet that paid.
- **A salt that never showed.** A contract sale whose payment landed but whose
  salt the page never showed: refund the price if no contract is deployed at
  the address (`contract/<C…>` on the explorer). A deployed contract means
  the salt was used.

A refund goes from `PAY_TO` to the paying wallet. The sale then leaves the
books with `gaudy ledger --network mainnet void <hash> --reason "Refunded: …"`
([bookkeeping.md](bookkeeping.md#voids)).

## The command line

```bash
cargo run --release -p gaudy-cli -- quote degen
cargo run --release -p gaudy-cli -- grind --kind g --prefix GDEGEN --count 3
cargo run --release -p gaudy-cli -- grind --kind c --suffix MOON --deployer G…
cargo run --release -p gaudy-cli -- ledger --network mainnet sync
```

`quote` prints every placement of a word with its price and expected time.
`grind` hunts on every core and prints what it finds with its price; an
account find prints only its address, since a walked key cannot be exported.
`ledger` keeps the books, see [bookkeeping.md](bookkeeping.md).

## Checks

```bash
make test    # the Rust tests, and the sale's answers on a scripted chain (bun test)
make lint    # clippy and rustfmt
make smoke   # an account and a contract bought on testnet through the module
make e2e     # the same through the page, in a browser, under a minute
make bench   # the kernels, natively
make bench-web  # the kernels in the browser; phones on the same network too
```

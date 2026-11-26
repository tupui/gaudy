# Operating the server

This document covers running the server, its settings, the files it writes,
the command-line grinder and the mock of the page.

## Running

The project needs Rust 1.95 and [bun](https://bun.sh). The end to end test
also needs the [Stellar CLI](https://developers.stellar.org/docs/tools/cli).

| Command | What it does |
|---|---|
| `make serve` | Builds the page and runs the server in release mode, with the settings of `.env`. |
| `make smoke` | Creates throwaway testnet accounts, writes a `.env` if there is none, starts the server, then buys an account and a contract salt and checks the result on chain. With `SMOKE_WASM` set to a contract `.wasm`, it also deploys that contract at the bought address. |
| `make test` | Runs the tests of the workspace. |
| `make lint` | Runs clippy and `rustfmt --check`. |
| `make bench` | Measures the kernels. |

The server must run in release mode, since the curve code is far too slow in
debug. At start, it refuses to run when the RPC serves another network than
`NETWORK`, or when the `PAY_TO` account does not exist.

## Settings

The settings are read from the environment and from `.env`, which never
overrides the environment. `.env.example` lists them with their defaults.

| Setting | Default | Meaning |
|---|---|---|
| `NETWORK` | `testnet` | `testnet` or `mainnet`. |
| `NETWORK_PASSPHRASE` | from `NETWORK` | Only for a custom network. |
| `RPC_URLS` | the SDF testnet RPC | Stellar RPC servers, tried in order. Required on mainnet. |
| `EXPLORER` | stellar.expert | Where the page links transactions. |
| `PAY_TO` | none, required | The `G` address that receives the payments. It must exist. |
| `PORT` | 8080 | The HTTP port. |
| `THREADS` | cores − 2 | Grinder threads for the account feed. |
| `WORD_FILES` | none | More word lists, one word per line, as a comma list. Lines starting with `#` are skipped. |
| `MIN_WORD_LEN` | 5 | The shortest word the feed looks for, 4 at least. |
| `MIN_SCORE` | 30 | The feed bar, in bits: 6 letters after the first two characters. |
| `MIN_SCORE_ANCHORED` | 22 | The feed bar for a word that reads from the top: 5 letters. 27 keeps 6 letters and more. |
| `PRICE_BY_LETTERS` | `1:1,3:2,4:5,5:15,6:60,7:250,8:1000,9:5000,10:20000` | Our fee in XLM by letters, see the [README](../README.md#pricing). |
| `ANCHOR_PREMIUM` | 2 | The price multiplier for a match that reads from the top, between 1 and 1000. |
| `HOLD_SECS` | 120 | How long a grab holds an address, and the `max_time` of its transaction. |
| `FEE_PER_OP` | 10000 | The network fee per operation, in stroops. |
| `STARTING_BALANCE_MARGIN` | 1 | XLM added to 3 base reserves in a new account, for its first fees. |
| `HUNT_ETA_CAP_SECS` | 600 | A hunt expected to take longer is refused. |
| `VAT_RATE` | 20 | The VAT contained in the prices, in percent. 0 leaves VAT out. |
| `ORACLE` | `on` | `off` leaves the EUR value of sales out. |
| `ORACLE_XLM`, `ORACLE_FX` | Reflector, per network | The oracles for XLM and EUR, both in USD. |
| `SELLER_NAME`, `SELLER_ADDRESS`, `SELLER_VAT_ID`, `SELLER_EMAIL` | empty | Printed on receipts. An empty line is left out. |
| `DB_PATH` | `vanity.sqlite` | The delivered orders. |
| `INCIDENTS_PATH` | `incidents.jsonl` | Account addresses found already on chain. |
| `WEB_DIR` | `web` | Where the page is served from. |

The base reserve is not a setting. It is read from the latest ledger header
and refreshed every minute.

`PRICE_TABLE`, the former price setting keyed by bits, is refused at start.
To convert it, divide each key by 5: `25:15` becomes `5:15`.

## Files

- `vanity.sqlite` holds every delivered order, with its price in XLM and in
  EUR, its VAT rate and, for a contract, its salt. It is the only state that
  survives a restart.
- `incidents.jsonl` gets one line per account address found already on chain.
  Each line deserves a look, see [sale.md](sale.md#incidents).

The hits on sale and their keys live in memory only. A restart empties the
shop.

## Command-line grinder

The `vanity` binary can also grind without the server:

```bash
cargo run --release -p vanity-server -- grind --kind g --prefix GDEGEN
```

```bash
cargo run --release -p vanity-server -- grind --kind c --prefix C?MOON --deployer G...
```

A `G` match prints only the address, since a walked scalar cannot be exported
as a secret. Hence it is only useful as a check. A `C` match prints its salt.
`--suffix`, `--count` (0 keeps going), `--threads` and `--network` are also
accepted.

## The page alone

`web/mock.ts` serves the page with fake data on <http://localhost:8642/>.
It answers the same API with the same prices as the server.

```bash
cd web && bun run dev
```

Cookies drive the mock from the browser, for instance `wallet=stub` for a
fake wallet that signs, or `mock=sniped` for a grab that fails. The full list
is at the top of `web/mock.ts`.

# Bookkeeping

`gaudy ledger` keeps the books of the sales: every sale to `PAY_TO`, in XLM
and in EUR, with the VAT it contains (20%, `sale.vat_rate` in
`config/gaudy.toml`). It reads only public data and needs no key.

The mainnet books live in `ledger/` and are committed. Every field is chain
data or a public rate, so they publish nothing the chain does not. They do
gather the revenue, the VAT and the buyers' wallets in one readable place.

```bash
cargo install --locked --path crates/cli   # gaudy, into ~/.cargo/bin
gaudy ledger --network mainnet sync        # append the new sales
gaudy ledger --network mainnet status      # last sync and totals
gaudy ledger --network mainnet report --period 2026-Q4 --pdf ~/Documents/umsatzliste-2026-Q4.pdf
gaudy ledger --network mainnet receipt <hash>
gaudy ledger --network mainnet void <hash> --reason "Owner's test purchase"
```

`--dir` defaults to `./ledger`, so the commands run from the repository's
root. A directory holds the books of one network and one `PAY_TO`: the
commands refuse a directory kept for another.

## What `sync` does

`sync` reads `PAY_TO`'s payments from Horizon, oldest first, from where the
last run stopped, one page of 200 at a time. Each record goes to one of two
files:

- `sales.jsonl`, one line per sale. A sale is a successful payment of XLM to
  `PAY_TO` whose transaction carries a hash memo, the 32 bytes of the address
  bought. It is a `G` sale when the same transaction creates that account,
  else a `C` sale. Checking this takes one more Horizon call, and only for a
  transaction of more than one operation.
- `other.jsonl`, everything else: the funding of `PAY_TO`, payments without a
  hash memo, outgoing payments, and a second payment to `PAY_TO` in a
  transaction already booked as a sale, since a transaction pays for one
  address. These lines are kept so the books are
  complete. Each has the operation `id`, `hash`, `time`, `ledger`, `type`,
  `from`, `to`, `asset`, `amount`, `memo_type` and `memo`.

`cursor.json` holds the network, `PAY_TO` and the last record booked, so it
changes only with a new record. `synced` holds the time a sync last read to
the end. It changes on every run, so git ignores it.

A second run adds nothing: every record is keyed by its operation id. When a sale cannot be priced, the run stops
at that sale with exit code 1. Everything before it is kept, and the next run
starts from it.

The fields of a sale:

| Field | Meaning |
|---|---|
| `operation` | Horizon's id of the payment operation. |
| `hash` | The transaction. |
| `time` | When its ledger closed, UTC. |
| `ledger` | The ledger number. |
| `kind` | `G` (an account) or `C` (a contract address). |
| `address` | The address sold. |
| `buyer` | The wallet that paid. |
| `price_xlm`, `net_xlm`, `vat_xlm` | The price paid, and its net and VAT parts. |
| `vat_rate` | The VAT rate in percent. |
| `price_eur`, `net_eur`, `vat_eur` | The same in EUR. |
| `eur_per_xlm` | The rate behind the EUR amounts. |
| `rate_source` | `reflector` or `kraken`. |
| `rate_time` | When the oracle recorded the rate, or when the Kraken trade happened. |
| `config_version` | The `version` of `config/gaudy.toml` the binary was built with. |

The EUR price is the XLM price at the rate, rounded to the cent. The VAT is
rounded from that amount, and the net is the rest, so the parts always add up.
The page computes its receipts with the same code (`vanity::receipt`).

## Voids

A payment can be a sale on chain and still not be revenue, such as the
owner's own test purchase. `void <hash> --reason <text>` takes that sale out
of `status`, `report` and `receipt`. It appends a line to `voids.jsonl`, with
the sale's `hash`, the `reason` and the `time` of the void. The sale's row
stays in `sales.jsonl` as it was booked, since a correction must leave the
original entry readable (§131 BAO). `sync` never books a voided sale again.

## Where the numbers come from

The sales come from Horizon. RPC's `getEvents` only keeps 7 days, while
Horizon keeps a year, and its `join=transactions` brings each payment's memo
along.

The rate follows the page's rule. A sale less than 18 hours old takes
Reflector's price at the sale's close time: XLM in USD divided by EUR in USD,
read through Stellar RPC, which fails over across the endpoints in
`config/gaudy.toml`. Reflector keeps about 18 hours of records. So an older
sale, or one for which either price is missing or RPC fails, takes the first
XLMEUR trade on Kraken at or after the close time, and is marked
`rate_source: "kraken"`.

Every call has a 10-second timeout. After a 429 or a 5xx reply, the call waits
and tries again. Kraken gets at most one call per second.

## Every 6 hours

Every sale should be priced through Reflector, so `sync` runs every 6 hours.
Each sale is then inside Reflector's 18-hour window for three runs, and two of
them can be missed. `scripts/launchd/dev.gaudy.ledger.plist` runs
`gaudy ledger --network mainnet sync --commit --push --alert` on the repository's
`ledger/` at 0:00, 6:00, 12:00 and 18:00 local time, and when it is loaded. It
writes its output to `~/Library/Logs/gaudy-ledger.log`.

When the Mac sleeps through one or more of these times, launchd runs the sync
once on wake. That is why the plist uses `StartCalendarInterval`: launchd skips
a `StartInterval` that passes during sleep (`man launchd.plist`). A sale the Mac
sleeps on for more than 18 hours still takes Kraken's rate.

- `--commit` commits `ledger/` when it differs from `HEAD`, with a message
  that counts the new rows, such as `Book 2 sales and 1 other payment`. It
  commits the ledger's files only, so the rest of the working tree stays as
  it is. It commits only on `main`, so the books have one history.
- `--push` pushes `main` to its upstream, `rad/main`, when every commit the
  upstream lacks changes `ledger/` only. Other work waiting on `main` is never
  published: the books then wait for the owner's next push. Radicle signs the
  push with the key held by the macOS ssh-agent, which launchd jobs share.
  After a restart the agent is empty until `rad auth`.
- `--alert` shows a notification. "GAUDY books are stale" appears when no
  sync has read to the end for more than 12 hours, which means two runs in a
  row failed or were slept through, or when none ever finished. `status`
  exits with 1 on the same rule. "GAUDY books not committed" and "GAUDY books
  not pushed" appear when a commit or a push fails.

macOS keeps background jobs out of `~/Documents` unless they are granted
access. launchd starts `gaudy`, so `gaudy` needs that access when the
repository lives there. It runs `git`, Radicle's `git-remote-rad` and `osascript` itself, so one grant
covers the whole job. The grant belongs to the binary's signature. Cargo
signs each build with a new ad hoc identity, so the binary is signed with an
Apple Development identity, which stays the same across builds.

1. Install and sign the binary. `cargo install` copies it to
   `~/.cargo/bin`, out of the repository, so a rebuild doesn't change it under
   the schedule. The binary includes `config/gaudy.toml`, so install and sign
   it again after changing the config. `security find-identity -v -p
   codesigning` lists the identities.

   ```bash
   cargo install --locked --path crates/cli
   codesign --force --identifier dev.gaudy.cli --sign "Apple Development: <you>" ~/.cargo/bin/gaudy
   ```

2. Install the plist, from the repository's root. launchd expands neither `~`
   nor `$HOME`, so `sed` writes the absolute paths in.

   ```bash
   sed -e "s|@HOME@|$HOME|g" -e "s|@REPO@|$PWD|g" scripts/launchd/dev.gaudy.ledger.plist > ~/Library/LaunchAgents/dev.gaudy.ledger.plist
   ```

3. Load it. The first run asks whether `gaudy` may access the Documents
   folder: allow it. A refusal is changed in System Settings, Privacy &
   Security, Files and Folders.

   ```bash
   launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/dev.gaudy.ledger.plist
   launchctl print gui/$(id -u)/dev.gaudy.ledger | grep -E 'state|last exit'
   ```

launchd keeps the plist it loaded, so a changed one counts only once the job is
reloaded. Unload it as below, then repeat steps 2 and 3. Loading it runs a sync
at once.

```bash
launchctl bootout gui/$(id -u)/dev.gaudy.ledger
```

`launchctl kickstart gui/$(id -u)/dev.gaudy.ledger` runs it now, and the
`bootout` line alone stops it. A sync or a `void` locks the directory, so one
started while another runs stops with an error.

## Reports and receipts

`report --period` prints the count of a month (`2026-12`), a quarter
(`2026-Q4`) or a year (`2026`), its gross, net and VAT in XLM and in EUR, and
how many rates came from Kraken. Periods are in UTC, one or two hours behind
Austria, so a sale just after midnight there counts in the day before. It also
prints the year's gross in EUR so far, for the EUR 10,000 One-Stop Shop
threshold on EU cross-border B2C sales. Since buyers are anonymous, this is an
upper bound: it counts every sale, including domestic, non-EU and B2B ones.

`--pdf <file>` also writes the period's sales as one PDF, the list for the
accountant, in German:

- the seller, the period, how far the books reach, and the sums per month and
  VAT rate, the same as the ones printed;
- one entry per sale: its amounts, VAT, rate with source and time, the address
  sold, the buyer's wallet and the transaction. Its number is its place in
  `sales.jsonl`, so it is the same in every list;
- the voided sales apart, with their reasons, outside the sums;
- how the EUR amounts are made, and how many other payments the account had.

Until a sync has run after the period's end, the list says it is provisional
("Vorläufig"). So sync first, then write it. The file is a view of the books,
which stay the record: it can be written again at any time. A file inside the
books' directory is refused, since the schedule publishes everything there.

`receipt <hash>` prints the receipt lines the page prints, from the stored
row. It leaves out the salt, the deployer and the account funding, which are
not in the row.

## Tests

`crates/cli/tests/report.rs` writes a quarter's list from a directory of
books, offline, in `make test`. The tests of `sync` book testnet's 20 newest
payments to `PAY_TO`, twice, and its first, the funding. They need the network,
so they don't run there:

```bash
cargo test -p gaudy-cli --test ledger -- --ignored
```

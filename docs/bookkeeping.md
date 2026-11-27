# Bookkeeping

`gaudy ledger` keeps the books of the sales: every sale to `PAY_TO`, in XLM
and in EUR, with the VAT it contains (20%, `sale.vat_rate` in
`config/gaudy.toml`). It reads only public data and needs no key.

```bash
cargo install --locked --path crates/cli              # gaudy, into ~/.cargo/bin
gaudy ledger --network mainnet --dir ledger sync      # append the new sales
gaudy ledger --network mainnet --dir ledger status    # last sync and totals
gaudy ledger --network mainnet --dir ledger report --month 2026-11
gaudy ledger --network mainnet --dir ledger receipt <hash>
```

`--dir` defaults to `./ledger`. A directory holds the books of one network and
one `PAY_TO`: the commands refuse a directory kept for another.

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

`cursor.json` holds the last record booked and `synced_at`, the time a sync
last read to the end.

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
`gaudy ledger --network mainnet sync` every 21600 seconds and when it is
loaded. It writes its output to `ledger.log`, next to the ledger directory.

1. Install the binary. `cargo install` copies it to `~/.cargo/bin`, out of
   the repository, so a rebuild doesn't change it under the schedule. The
   binary includes `config/gaudy.toml`, so install it again after changing
   the config.

   ```bash
   cargo install --locked --path crates/cli
   mkdir -p ~/gaudy
   ```

2. Edit the plist. Replace `CHANGE_ME` in each path with your user name: the
   binary in `~/.cargo/bin`, the ledger directory and the log in `~/gaudy`.
   launchd expands neither `~` nor `$HOME`, so the paths stay absolute. The
   log's folder must exist. `sync` creates the ledger directory itself.

3. Load the plist:

   ```bash
   cp scripts/launchd/dev.gaudy.ledger.plist ~/Library/LaunchAgents/
   launchctl bootstrap gui/$(id -u) ~/Library/LaunchAgents/dev.gaudy.ledger.plist
   launchctl print gui/$(id -u)/dev.gaudy.ledger | grep -E 'state|last exit'
   ```

`launchctl kickstart gui/$(id -u)/dev.gaudy.ledger` runs it now, and
`launchctl bootout gui/$(id -u)/dev.gaudy.ledger` stops it. When the Mac
sleeps, launchd runs the missed sync once on wake. Don't run a manual `sync`
on the same directory while the job runs, because two runs at once could each
book the same sale. Use `kickstart` instead.

## The alert

`status` prints the last sync, the number of sales and the totals. It exits
with 1 when no sync has read to the end for more than 12 hours, which means two
runs in a row failed, or when none ever finished. Any check that watches exit
codes can use it, for instance:

```bash
gaudy ledger --network mainnet --dir ~/gaudy/ledger status >/dev/null \
  || osascript -e 'display notification "Read ~/gaudy/ledger.log" with title "GAUDY ledger is stale"'
```

`ledger.log` holds the reason.

## Reports and receipts

`report --month YYYY-MM` prints the month's count, its gross, net and VAT in
XLM and in EUR, and how many rates came from Kraken. Months are in UTC. It
also prints the year's gross in EUR so far, for the EUR 10,000 One-Stop Shop
threshold on EU cross-border B2C sales. Since buyers are anonymous, this is an
upper bound: it counts every sale, including domestic, non-EU and B2B ones.

`receipt <hash>` prints the receipt lines the page prints, from the stored
row. It leaves out the salt, the deployer and the account funding, which are
not in the row.

## Test

The test makes two real runs of `sync` against testnet's `PAY_TO`. It needs
the network, so it doesn't run in `make test`:

```bash
cargo test -p gaudy-cli --test ledger -- --ignored
```

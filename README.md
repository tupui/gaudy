# GAUDY

GAUDY sells vanity Stellar addresses as a live drop. A server grinds keys and
streams the addresses that contain a word, such as `GDEGEN…` or `GAMOON…`. A
buyer pauses the feed, connects a wallet and signs one transaction to take the
address.

Both kinds of Stellar addresses are on offer. An account address starts with
`G` and a contract address starts with `C`.

## How a sale works

An account is sold with a single transaction from the buyer's wallet. It is
made of three operations:

1. the wallet pays our fee to our payment address, `PAY_TO`,
2. the wallet creates the vanity account with its own starting balance,
3. the vanity account adds the wallet as its only signer and sets its own
   master weight to 0.

The three operations succeed together or fail together. Hence the buyer never
pays for an account they do not get. We send no XLM and never hand out a
secret key. After the sale our key has no weight on the account, so the buyer
does not need to trust us to forget it.

A contract address is the hash of the network, the deployer and a 32-byte
salt. We grind salts for the buyer's own deployer. The buyer pays, then the
server reveals the salt. Only that deployer can deploy a contract at the
address, so the salt is useless to anyone else.

Each sale carries a hash memo with the raw bytes of the address it pays for.
The payments to `PAY_TO` are then a complete record of the sales on chain.
The details, including what happens when a transaction fails or its outcome
is unknown, are in [docs/sale.md](docs/sale.md).

## Pricing

The price is our fee. It depends on two things the buyer can see in the
address: how many letters the match fixes, and whether it reads from the top.

**Letters.** These are the characters a match fixes after the version letter
`G` or `C`. The character right after the version letter is always A, B, C
or D. It carries 2 bits instead of 5, but it counts as a full letter when the
match fixes it. Hence `GDEGEN…`, `G?DEGEN…` and `GALAXY…` all fix 5 letters,
where `?` stands for any character. The `G` of `GALAXY` is given for free by
the address kind.

**From the top.** A match reads from the top when it fixes that A–D
character, so that the word starts right after the version letter. This is
the case of `GALAXY…` and `GDEGEN…`, but not of `G?DEGEN…`. Such a match
costs `ANCHOR_PREMIUM` times more, 2 by default. A hunt is priced by its
pattern. A hunt for `GAMOON` fixes the `A`, so it counts 5 letters from the
top, while a hunt for `G?MOON` counts 4 letters.

The price is the step of `PRICE_BY_LETTERS` for the letters of the match,
times the premium when it reads from the top. The default table is given
below. The expected tries are `2^(5 × letters)` for a word placed after the
first two characters. A word from the top needs 8 times fewer tries, since
its first letter is one of 4 values instead of 32. The time is the expected
time on one performance core of an Apple M1 with the fast kernel, at
12.1 million keys per second.

| Letters | Example | Price (XLM) | From the top (XLM) | Expected tries | One M1 core |
|---:|---|---:|---:|---:|---:|
| 1–2 | `GA…` | 1 | 2 | — | — |
| 3 | `G?XLM…` | 2 | 4 | 2^15 | instant |
| 4 | `G?MOON…`, `…PUMP` | 5 | 10 | 2^20, 1 M | 0.1 s |
| 5 | `G?DEGEN…`, `GDEGEN…` | 15 | 30 | 2^25, 34 M | 3 s |
| 6 | `G?GOLDEN…`, `GBANDIT…` | 60 | 120 | 2^30, 1.1 G | 90 s |
| 7 | `G?STELLAR…`, `GDIAMOND…` | 250 | 500 | 2^35, 34 G | 47 min |
| 8 | | 1,000 | 2,000 | 2^40, 1.1 T | 25 h |
| 9 | | 5,000 | 10,000 | 2^45 | 34 days |
| 10 and more | | 20,000 | 40,000 | 2^50 | 3 years |

Not every row is on sale with the defaults. The feed shows words of 6 letters
or more (`MIN_SCORE=30` bits), and words of 5 letters or more when they read
from the top (`MIN_SCORE_ANCHORED=22` bits). A hunt is refused when it is
expected to take more than 10 minutes (`HUNT_ETA_CAP_SECS=600`). At 40
million keys per second, an account hunt can then have up to 6 letters after
the first two characters, and up to 7 letters from the top. A contract hunt
can have 7 letters anywhere, since salts are faster to try. The bundled words have 7 letters
at most. Hence the rows from 8 letters on apply only to longer words added
with `WORD_FILES`, which the feed finds every few hours.

The logic behind these choices is the following.

- **The price follows what the buyer sees, not our cost.** Every address we
  sell takes seconds to minutes of CPU time. A price based on the cost of
  grinding would be close to zero. The value of an address lies in the word it
  shows, so the price is set per letter.
- **Each letter multiplies the price by about 4.** The work grows 32 times per
  letter, so the price grows much slower than the work. Long words stay
  affordable, while each added letter is still clearly worth more.
- **A word from the top costs twice as much.** It reads as a word from the
  first character, and wallets that shorten an address show its start. It is
  also 8 times cheaper for us to find. This is why the table counts letters
  and not bits. Counted in bits, as the previous table did, `GDEGEN…` (22 bits)
  fell into a lower step than `G?DEGEN…` (25 bits). The address that reads
  better then cost 10 XLM against 15 XLM. Counted in letters, both have the
  same base price, and the premium makes `GDEGEN…` the more expensive.
- **A hunt uses the same table as the feed.** The buyer pays for what the
  address shows, not for the way it was found. A hunt only brings the word the
  buyer asked for sooner.
- **An account and a contract cost the same.** The buyer of an account also
  puts its starting balance into the new account: 3 base reserves plus
  `STARTING_BALANCE_MARGIN`, 2.5 XLM with today's reserve. This amount stays
  in the buyer's account and is not part of the price.
- **Each address is sold once.** The same word sits in the shop at most 3
  times at once, and the shop shows the most expensive addresses first.

An address with two words, such as a contract with a word at each end, is
priced by its best word: the one with the most letters, then the one from the
top. Prices contain VAT at `VAT_RATE`. Each sale also records its price in EUR
at the time of the sale, for the books.

The levels are set with `PRICE_BY_LETTERS`, a list of `letters:XLM` steps,
and `ANCHOR_PREMIUM`. A match takes the largest step that does not exceed its
letters. The old `PRICE_TABLE`, keyed by bits, is refused at start with a
message on how to convert it. All settings are described in
[docs/operating.md](docs/operating.md).

The page is published on Radicle Pages, at <https://gaudy.dev>, from the
`pages` branch, which holds only the static files. `make deploy-pages`
publishes the committed `web/`, and `make live` checks the site serves it.

## How the grinding works

Each character of an address carries 5 bits, except the second one, which
carries 2. The usual way to make a Stellar key is to hash a random seed. We
work on the private scalar instead. Adding 1 to the scalar adds the base point
to the public key, and a batch of keys shares a single field inversion. This
costs about 5.5 field multiplications per candidate key. Contract salts are
cheaper, with one SHA-256 compression per candidate.

The table below gives the speed on one performance core of an Apple M1.

| Kernel | Keys per second |
|---|---|
| Account, reference (`crates/vanity`) | 3.7 M |
| Account, fast (`crates/fast`) | 12.1 M |
| Contract salt | 48.6 M |

The server runs on all cores but two, which gives between 30 and 50 million
account keys per second on the same laptop. Every hit is derived again the
slow way before it reaches the shop. More on the address layout, the word
index, the feed and hunts is in [docs/grinding.md](docs/grinding.md).

## Running it

The project needs Rust 1.95, [bun](https://bun.sh) and the
[Stellar CLI](https://developers.stellar.org/docs/tools/cli) for the end to
end test. Everything runs on testnet for now.

```bash
make smoke
```

This creates and funds throwaway testnet accounts, writes a `.env` file,
starts the server and buys an account and a contract salt. It then checks the
result on the network.

To run the shop and open it in a browser on <http://localhost:8080>:

```bash
make serve
```

The tests, the linters and the benchmark run with `make test`, `make lint`
and `make bench`. The page can also run alone on fake data, see
[docs/operating.md](docs/operating.md).

## Documentation

- [docs/sale.md](docs/sale.md): the sale transactions, holds, failures,
  reconciliation, receipts, EUR and VAT.
- [docs/grinding.md](docs/grinding.md): the address layout, rarity, the word
  index, the kernels, the feed and hunts.
- [docs/security.md](docs/security.md): what the buyer has to trust, and
  what they do not.
- [docs/operating.md](docs/operating.md): running the server, every setting,
  the files it writes, the command-line grinder and the mock.
- [AGENTS.md](AGENTS.md): the code layout, the rules the code follows and the
  HTTP API.

## Layout

- `crates/vanity`: addresses, word matching, the reference kernel, contract
  salts, key signing and the sale transaction. It does no I/O.
- `crates/fast`: the fast account kernel, tested against the reference one.
- `crates/server`: the `vanity` binary, which serves the page and the API.
- `web/`: the page, in plain JavaScript and one stylesheet, with the splash a
  first-time visitor sees in front of it.
- `words/degen.txt`: the words the feed looks for.
- `brand/`: the logo's originals and their generator (`src/`), and the
  splash art's master image, source and card script (`splash/`).

## Status

This is a working prototype on testnet. It has not been audited.

The buyer's wallet must be able to sign for an account whose signer is
another key. Not every wallet does this today. An API for agents, paid with
[x402](https://www.x402.org), is planned on top of the same sale logic.

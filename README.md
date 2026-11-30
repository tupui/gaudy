# GAUDY

GAUDY sells vanity Stellar addresses as a live drop. The visitor's own browser
grinds keys and streams the addresses that contain a word, such as `GDEGEN…`
or `GAMOON…`. A buyer pauses the feed or hunts a word, connects a wallet and
signs one transaction to take the address.

Both kinds of Stellar addresses are on offer. An account address starts with
`G` and a contract address starts with `C`. There is no server: the site is
static files, and everything runs in the browser, in a WebAssembly module
built from this repository.

## How a sale works

An account is sold with a single transaction from the buyer's wallet. It is
made of three operations:

1. the wallet pays the price to our payment address, `PAY_TO`,
2. the wallet creates the vanity account with its own starting balance,
3. the vanity account adds the wallet as its only signer, and sets its own
   master weight to 0 and its thresholds to 1.

The three operations succeed together or fail together. Hence the buyer never
pays for an account they do not get. The module builds this transaction
itself, from the price of the find and the compiled `PAY_TO`, and its key
signs nothing else. After the sale the key has no weight on the account, and
it is wiped from the browser's memory.

A contract address is the hash of the network, the deployer and a 32-byte
salt. The browser grinds salts for the buyer's own deployer. A salt cannot be
handed over in a transaction the way an account is, so the buyer pays first,
then the page shows the salt. Only that deployer can deploy a contract at the
address, so the salt is useless to anyone else. A tab closed between the
payment and the salt finds it again on the next visit.

Each sale carries a hash memo with the raw bytes of the address it pays for.
The payments to `PAY_TO` are then a complete record of the sales on chain,
from which `gaudy ledger` keeps the books in EUR. The details are in
[docs/sale.md](docs/sale.md), and what this design does not protect against
is in [docs/security.md](docs/security.md).

## Pricing

The price depends on three things the buyer can see in the address: how many
letters the match fixes, whether it reads from the top, and the word.

**Letters.** These are the characters a match fixes after the version letter
`G` or `C`. The character right after the version letter is always A, B, C
or D. It carries 2 bits instead of 5, but it counts as a full letter when the
match fixes it. Hence `GDEGEN…`, `G?DEGEN…` and `GALAXY…` all fix 5 letters,
where `?` stands for any character.

**From the top.** A match reads from the top when it fixes that A–D
character, so that the word starts right after the version letter, as in
`GALAXY…` and `GDEGEN…`. It costs twice as much.

**The word.** Words come in three tiers. Legendary words, about fifty icons
of web3 and degen culture such as `WAGMI` or `HODL`, cost three times as
much; cool words, such as `NORMIE` or `BULLRUN`, one and a half times; plain
English words and any other string, once. Some words are never sold: brands,
exchanges, wallets, famous people, and slurs.

The price is the step for the letters, times 2 from the top, times the tier,
and never more than 50 XLM. An address costs its most expensive word. Hence a
hunt for `GA` that finds `GALPHA…` sells a legendary word, at its price.

| Letters | Plain | From the top | Cool | From the top | Legendary | From the top |
|---:|---:|---:|---:|---:|---:|---:|
| 4 | 2 | 4 | 3 | 6 | 6 | 12 |
| 5 | 4 | 8 | 6 | 12 | 12 | 24 |
| 6 | 8 | 16 | 12 | 24 | 24 | 48 |
| 7 | 16 | 32 | 24 | 48 | 48 | 50 |
| 8 | 32 | 50 | 48 | 50 | 50 | 50 |
| 9 or more | 50 | 50 | 50 | 50 | 50 | 50 |

Prices are in XLM and contain VAT. The page shows their value in euro beside
them. A buyer of an account also puts its starting balance into the new
account, which stays theirs: 3 base reserves, for the account and the wallet
as its signer, and 1 XLM for its first fees, 2.5 XLM with today's reserve.
The prices, tiers, cap and word lists are all in
[config/gaudy.toml](config/gaudy.toml).

The logic is the following. The price follows what the buyer sees, not the
cost of finding it, since the visitor's machine does the work. A letter more
doubles the price, far slower than the work, which grows 32 times. A step for
8 letters comes before the cap, since such a word is now found in about two
hours on an Apple M1. A word from the top reads as a word from the first character, and
wallets that shorten an address show its start. The tiers make the words the
culture cares about worth more than a dictionary word of the same length.

## How the grinding works

Each character of an address carries 5 bits, except the second one, which
carries 2. The usual way to make a Stellar key is to hash a random seed. We
work on the private scalar instead. Adding 1 to the scalar adds the base point
to the public key, and a batch of keys shares a single field inversion. Two
keys on either side of a point also share one denominator. This costs 3.5
field multiplications per candidate key, and less for the keys a word filter
drops on their first 32 bits. Contract salts cost one SHA-256 compression each.

In the browser the module runs in one Web Worker per core but one, with 32-bit
limbs and SIMD, since WebAssembly has no 64-bit multiply into 128 bits. On a
desktop with WebGPU, the GPU grinds accounts too. It only ever sees public
points, and phones never use theirs. On an Apple M1 laptop this gives 170 to
200 million account keys per second in Chromium and Safari, 80 to 110 million
of them on the CPU. A 5-letter word then turns up every 0.2 seconds, a 6-letter
word every 6 seconds and a 7-letter word every 3 minutes. Every hit is
derived again the slow way before it can be sold. More on the address layout,
the word index, the feed and hunts is in [docs/grinding.md](docs/grinding.md),
and the measurements are in [docs/browser.md](docs/browser.md).

## Running it

The project needs Rust 1.95 with the `wasm32-unknown-unknown` target,
[bun](https://bun.sh), `wasm-bindgen` 0.2.130 and `wasm-opt`.

```bash
make wasm
bun web/dev.ts
```

This builds the module for testnet and serves the page on
<http://localhost:8644/>. A build picks its network from `GAUDY_NETWORK` in
`.env`, testnet unless it says mainnet. The site deployed at
<https://gaudy.dev> is always a mainnet build.

```bash
make smoke
make e2e
```

The first buys an account and a contract address on testnet through the
module, from a throwaway funded wallet, and checks the result on the network.
The second does the same through the page in a browser. `make test` runs the
Rust tests and every answer the network can give a sale, on a scripted chain.
`make lint` runs the linters, and `make probe` checks every network endpoint
the page calls.

## Documentation

- [docs/sale.md](docs/sale.md): the sale transactions, failures, receipts,
  EUR and VAT.
- [docs/grinding.md](docs/grinding.md): the address layout, rarity, the word
  index, the kernels, the feed and hunts.
- [docs/browser.md](docs/browser.md): the module in the browser and its
  measured speed.
- [docs/security.md](docs/security.md): what the buyer has to trust, and what
  the design does not stop.
- [docs/bookkeeping.md](docs/bookkeeping.md): the books, from the chain.
- [docs/operating.md](docs/operating.md): the config, the builds, the deploy
  and the command line.
- [AGENTS.md](AGENTS.md): the code layout and the rules the code follows.

## Layout

- `config/` and `words/`: the one configuration and the word lists.
- `crates/vanity`: addresses, words, prices, the kernels, the sales and the
  payment gate. It does no I/O.
- `crates/fast`: the fast account kernel, tested against the reference one.
- `crates/web`: the WebAssembly module the page runs.
- `crates/cli`: the `gaudy` command line, for grinding, quotes and the books.
- `web/`: the page, in plain JavaScript and one stylesheet, with the splash in
  front of it.
- `brand/`: the logo's originals and their generator, and the splash art.

## Status

GAUDY sells on mainnet at <https://gaudy.dev>. It has not been audited.

The buyer's wallet must be able to sign for an account whose signer is
another key. Not every wallet does this today. Agents can already buy through
the module from Node, and an API paid with [x402](https://www.x402.org) can
sit on top of the same sale logic later.

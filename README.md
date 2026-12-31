# GAUDY

GAUDY sells vanity Stellar addresses as a live drop. The visitor's own browser
grinds keys and streams the addresses that contain a word, such as `GDEGEN…`
or `GAMOON…`. A buyer pauses the feed or hunts a word, connects a wallet and
signs one transaction to take the address.

Both kinds of Stellar addresses are on offer. An account address starts with
`G` and a contract address starts with `C`. The site is static
files, and everything runs in the browser, in a WebAssembly module built from
this repository. Only a campaign, when one runs, has a server (`worker/`),
which delivers its NFTs.

A campaign runs now: each address comes with an NFT bound to it and a name in
the Stellar Registry, 1,000 in all. Try it with play money at
<https://gaudy.dev/?network=testnet>, or for real at <https://gaudy.dev>.

**Who it is for.** People who show their address in public and want it
recognised: collectors and traders, creators who take tips, projects with a
treasury to point at. And teams who deploy a contract and want its id to carry
their word. The address says the word, the registry name lets people type it,
and the NFT shows how rare the find was.

## The campaign: an NFT and a name with the address

This is the work of the hackathon [Stellar Hacks: Full
Orbit](https://dorahacks.io/hackathon/stellar-hacks-full-orbit/detail), written
from 2026-12-17 on. The sale of plain `G` and `C` addresses was there before,
up to commit `1737489`. What was added since:

```bash
git diff --stat 1737489 HEAD -- . ':!*.webp' ':!*test_snapshots*'
```

- **An NFT bound to the address.** `contracts/nft` is a
  [SEP-50](https://github.com/stellar/stellar-protocol/blob/master/ecosystem/sep-0050.md)
  contract that mints one token onto the address that was sold, one per
  address and one per word. Transfers and approvals refuse, so the token goes
  where the address goes.
- **A name in the Stellar Registry.** The same call registers the word:
  `copium` resolves to `GCOPIUM…`, an account, and a `C` address is named among
  the registry's contracts. An account has to consent, so the buyer's wallet
  signs that before the account exists.
- **A contract at each `C` address.** The NFT contract is the deployer the
  browser grinds salts for. Once the sale is paid, it deploys
  `contracts/placeholder` there, which only the payer can upgrade to their own
  code.
- **Art that records the work.** Each letter more takes about 32 times the
  work, and brings more acid: Clean, Splashed, Dripping, Soaked, Molten. A `G`
  account gets an ibex, a `C` contract an anglerfish, drawn from 467 layers.
  The card shows the exact NFT before the buyer pays.
- **A server that delivers.** `worker/` is a Cloudflare Worker that checks the
  payment on the chain, renders the picture, pins it with its metadata on
  IPFS, and mints. It runs the same Rust code as the page, so both draw the
  same token. The design is in
  [campaigns/dripped/PLAN.md](campaigns/dripped/PLAN.md).

![An ibex from Clean to Molten, five renders from one seed](https://raw.githubusercontent.com/tupui/gaudy/submission-assets/ibex-strip.png)
![An anglerfish from Clean to Molten, five renders from one seed](https://raw.githubusercontent.com/tupui/gaudy/submission-assets/anglerfish-strip.png)

### On chain

| | Mainnet | Testnet |
|---|---|---|
| NFT contract | [`CCI6QVWUAHPMZRKXDZL35MGYYGFWJXTSPK3IZS3FMBYIUVU6SJUW4VMU`](https://stellar.expert/explorer/public/contract/CCI6QVWUAHPMZRKXDZL35MGYYGFWJXTSPK3IZS3FMBYIUVU6SJUW4VMU) | [`CAA24AC5O5X57PIGDQ6LHLGTY5UC5EUOU4MOFCFIK6MPZHBXF22CVRLQ`](https://stellar.expert/explorer/testnet/contract/CAA24AC5O5X57PIGDQ6LHLGTY5UC5EUOU4MOFCFIK6MPZHBXF22CVRLQ) |
| Stellar Registry, `unverified` | `CDGXRABY27IUZ5Q5TCA3ALKMJL3QQYUHSD2K5M3APXPSJLCDPVZBZ6OJ` | `CDBL7MNO7UI5OAAIC67UIWKQ4P3S6RVQSFCQXUHUW6TOFCXSYRPNHY4S` |

The first four sales on mainnet. We bought tokens 0 and 1
ourselves on 2026-12-18, with our own wallet and real XLM, to check the whole
path. Token 2 is the campaign's first customer: someone we do not know paid
2 XLM for it on 2026-12-22. Its NFT landed 25 seconds after the payment, on the
server's second try.

| Token | Address | Payment | Mint |
|---|---|---|---|
| 0 | `GCOPIUMDRN5FW5OPWUOV7YIBHKM3IN3SNRYLXYD2T5EHM3LMA55TVHAE` | [`a489d396…520669a`](https://stellar.expert/explorer/public/tx/a489d39614d900498529a41979cb97802d2416fef1b3b2c1053d714de520669a) | [`44a26e50…f8e32cb`](https://stellar.expert/explorer/public/tx/44a26e50a0e5a618ba583d4fc823a6464fe1c10c61f9b28ef7f8e56e8f8e32cb) |
| 1 | `CAMO2SGNUEKVDL2S6Y6BC663AK4Q67W2HUJAX4GIN6EOU3RYXTX6SAKM` | [`bfb59544…874c409`](https://stellar.expert/explorer/public/tx/bfb595442a391a6826067108175f383a1edf2048533d3606ba0414e5f874c409) | [`eb9d7539…74d8c47`](https://stellar.expert/explorer/public/tx/eb9d7539048713d96cc8374c943d991428155f440da9033e139832c1d74d8c47) |
| 2 | `GBR74HWZNYSHJXUPWQPC3QY7LTM6VEGBZJYNUWXJVCOOE67JI2IGXCAT` | [`ea2739ab…9d36c95`](https://stellar.expert/explorer/public/tx/ea2739ab9b009275bcd5ad451d9770c707e90cd717160e7917a0e52659d36c95) | [`ad0e422f…7daf246`](https://stellar.expert/explorer/public/tx/ad0e422fd7a98594646c0ff11ed1ada351510c1e48f05637598e2d7fa7daf246) |
| 3 | `GCY2N4MFNBGM3S3CCDYO4M6LWGTSK6Y47RIEDLWHZTP4DFDQ5DEZHITZ` | [`89562278…e510507`](https://stellar.expert/explorer/public/tx/89562278e1bac8f47168dea06ee7f58823bedeaad45ead4675894ca78e510507) | [`081b1765…f57dac85`](https://stellar.expert/explorer/public/tx/081b17657c394dcd9d7ea1e1d858d8ba2fbd1d762851da05f578bc92f57dac85) |

The name resolves to the address, and the token's metadata is on IPFS:

```bash
SOURCE=GCOPIUMDRN5FW5OPWUOV7YIBHKM3IN3SNRYLXYD2T5EHM3LMA55TVHAE
stellar contract invoke --network mainnet --source-account $SOURCE --send no \
  --id CDGXRABY27IUZ5Q5TCA3ALKMJL3QQYUHSD2K5M3APXPSJLCDPVZBZ6OJ \
  -- fetch_account_id --account_name copium
stellar contract invoke --network mainnet --source-account $SOURCE --send no \
  --id CCI6QVWUAHPMZRKXDZL35MGYYGFWJXTSPK3IZS3FMBYIUVU6SJUW4VMU \
  -- token_uri --token_id 0
```

The contract on both networks is built from this source, byte for byte. With
Rust 1.95 and Stellar CLI 30.0.1, the two hashes below are the same,
`cd2e1fcf77e94234f581ac36c7bb48387d492522f66250b1ec7ee55667d9b026`:

```bash
make contracts
stellar contract fetch --network mainnet --out-file onchain.wasm \
  --id CCI6QVWUAHPMZRKXDZL35MGYYGFWJXTSPK3IZS3FMBYIUVU6SJUW4VMU
shasum -a 256 onchain.wasm contracts/target/wasm32v1-none/release/gaudy_nft.wasm
```

### What to know, and what to trust

- **The gallery** shows every NFT that is out, read from the contract on
  chain and drawn in the page. YOURS shows a wallet's own.
- **The end:** once the 1,000 are gone, the page opens on a closing screen, and
  only the gallery and YOURS stay.
- **A word sells once** during the campaign, with its NFT and its name. When
  either is taken, the page does not hunt the word and its card does not sell.
- **Names can be squatted.** They go to the registry's open `unverified` part,
  where anyone can register a word first and so keep it from selling here.
- **Our keys.** Only our server's operator key mints. The NFT contract's admin
  can pause it, change its operators and upgrade its code, so the art's hash,
  frozen at the first mint, is frozen short of an upgrade.
- **The pictures** are read through one IPFS gateway, and stay as long as
  someone pins them. The contract keeps each token's content id.
- **Not audited.** The automated stories run on testnet. Nothing automated
  pays real XLM.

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
points, and phones never use theirs. On an Apple M1 laptop this gives about
200 million account keys per second, half of them on the CPU. A 5-letter word
then turns up every 0.2 seconds, a 6-letter word every 6 seconds and a
7-letter word every 3 minutes. Every hit is derived again the slow way before
it can be sold. More on the address layout,
the word index, the feed and hunts is in [docs/grinding.md](docs/grinding.md),
and the measurements are in [docs/browser.md](docs/browser.md).

## How to run

Nothing to install: open <https://gaudy.dev/?network=testnet>, connect a wallet
on testnet, press a find or hunt a word, and buy.

From a clone, one command starts the page on <http://localhost:8644/>, on
testnet, with the deployed campaign server:

```bash
make demo
```

It needs Rust 1.95 with the `wasm32-unknown-unknown` target,
[bun](https://bun.sh), `wasm-bindgen` 0.2.130 and `wasm-opt`:

```bash
rustup target add wasm32-unknown-unknown wasm32v1-none
cargo install wasm-bindgen-cli --version 0.2.130
brew install binaryen oven-sh/bun/bun stellar-cli
```

The contracts and the tests also need the
[Stellar CLI](https://developers.stellar.org/docs/tools/cli) and the
`wasm32v1-none` target. No secret is needed, and no environment variable but
the one in the commands below.

**To see it work without a wallet**, these buy on testnet with throwaway
accounts that friendbot funds, and check on the network what came out:

```bash
make wasm
CAMPAIGN_SERVER=https://gaudy-campaign.tansu-964.workers.dev make campaign-smoke
make nft-smoke
make smoke
```

- `campaign-smoke` buys a `G` and a `C` address through the page's own sale
  code and the deployed server: the token, its name, its pinned picture, and
  the payments that buy nothing.
- `nft-smoke` deploys a fresh NFT contract with a supply of 8 against the real
  registry: a taken word, a squatted name, a late consent, no transfers, an
  upgrade to new art between two sales, the supply's end.
- `smoke` buys plain addresses, without the campaign.

`make test` runs the tests of the workspace, the contracts and the sale's
answers, `make lint` the linters. `make e2e` and `make campaign-e2e` buy through
the page in a browser, without and with the campaign; the GPU stories of the
first need a real GPU. `make dev` is `make demo` with a campaign server of your
own, which needs its keys ([RUNBOOK](campaigns/dripped/RUNBOOK.md)).
[AGENTS.md](AGENTS.md#commands) lists the other commands.

## Documentation

- [docs/sale.md](docs/sale.md): the sale transactions, failures, receipts,
  EUR and VAT.
- [docs/design.md](docs/design.md): the screens, the card and the visual
  rules.
- [docs/grinding.md](docs/grinding.md): the address layout, rarity, the word
  index, the kernels, the feed and hunts.
- [docs/browser.md](docs/browser.md): the module in the browser and its
  measured speed.
- [docs/security.md](docs/security.md): what the buyer has to trust, and what
  the design does not stop.
- [docs/bookkeeping.md](docs/bookkeeping.md): the books, from the chain.
- [docs/operating.md](docs/operating.md): the config, the builds, the deploy
  and the command line.
- [AGENTS.md](AGENTS.md): the code layout, the rules the code follows and the
  commands.

## Layout

- `config/` and `words/`: the one configuration and the word lists.
- `crates/vanity`: addresses, words, prices, the kernels, the sales and the
  payment gate. It does no I/O.
- `crates/fast`: the account kernel, on the CPU and the GPU.
- `crates/web`: the WebAssembly module the page runs.
- `crates/cli`: the `gaudy` command line, for grinding, quotes and the books.
- `crates/nft`: the running campaign, compiled from its folder, and the draw
  and picture of a token.
- `contracts/`: the campaign's Soroban contracts: the NFT, the placeholder, and
  the step that upgrades the NFT contract.
- `worker/`: the campaign's server.
- `campaigns/`: a folder per campaign: its settings, art, plan and runbook.
- `web/`: the page, in plain JavaScript and one stylesheet, with the splash in
  front of it.
- `brand/`: the logo and the script that draws it, and the splash art.

## Status

GAUDY sells on mainnet at <https://gaudy.dev>. It has not been audited.

The buyer's wallet must be able to sign for an account whose signer is
another key. Not every wallet does this. Agents can buy through the module from
Node.

## Licence

The code is under the [BSD 3-Clause licence](LICENSE). The GAUDY name, the logo
and the pictures in `brand/`, `campaigns/` and `web/assets/` are
not: they remain the property of their owners. `words/plain.txt` comes from
the EFF's word list, under CC BY 4.0 ([words/README.md](words/README.md)), and
the fonts are under the OFL.

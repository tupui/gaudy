# Running the campaign

The campaign's contracts and server, from a fresh contract to the site that sells through it. The commands are the same on testnet, with `testnet` for `mainnet`. Mainnet's contract is `CCI6QVWUAHPMZRKXDZL35MGYYGFWJXTSPK3IZS3FMBYIUVU6SJUW4VMU`; new art and code reach it by an upgrade in place (below).

## Before anything (the owner)

- **Cloudflare: nothing to buy.** A token is rendered from the layers compiled into the server, in its Durable Object's alarm: 140 to 260 ms of CPU, where a Durable Object has 30 s, with no lower figure given for the Free plan ([limits](https://developers.cloudflare.com/durable-objects/platform/limits/)).
- **Filebase.** The bucket that pins the tokens' files, and its IPFS RPC token in the Keychain: item `gaudy`, account `production`, as base64 of `{"FILEBASE_TOKEN": "…"}`. Only `worker/dev.ts` and the command below read it, and hand it on without printing it. The pins must outlive the campaign: a paid plan, or a second pinning service.
- **The keys**, made and funded as below.
- **The registry.** Names for accounts are live on mainnet, and `campaign.toml` holds its `unverified` contract (`PLAN.md`, Names in the registry).
- **The art is final**, its odds and what a piece needs included: they are in the manifest, which a contract freezes at its first mint. A change after that is an upgrade (below).
- **Legal.** The Terms and the Privacy notice for the campaign (`PLAN.md`, Documents), and the lawyer's answers.

## Keys

Two Stellar CLI identities in its secure store, named as every project's (`~/.config/soroban/KEYS.md` lists them): `gaudy-admin-mainnet` deploys the contract, sets its manifest and its operators, and can pause it; `gaudy-operator-mainnet` is the server's, and pays for every delivery. The treasury, `chimpdao-treasury-mainnet`, funds both.

```bash
stellar keys generate gaudy-admin-mainnet --secure-store
stellar keys generate gaudy-operator-mainnet --secure-store
# the offline backup of each: its seed phrase, in a terminal nobody else reads
security find-generic-password -s secure_store:org.stellar.cli-gaudy-admin-mainnet -a "$USER" -w
security find-generic-password -s secure_store:org.stellar.cli-gaudy-operator-mainnet -a "$USER" -w
# 60 and 100 XLM, in stroops
stellar tx new create-account --source chimpdao-treasury-mainnet --destination gaudy-admin-mainnet --starting-balance 600000000 --network mainnet
stellar tx new create-account --source chimpdao-treasury-mainnet --destination gaudy-operator-mainnet --starting-balance 1000000000 --network mainnet
# the luck key, published when the campaign ends
security add-generic-password -T "" -s gaudy -a luck-mainnet -w "$(openssl rand -hex 32)"
```

In Keychain Access, remove `stellar` from the Access Control of both new items, so that macOS asks before each use.

What they spend, from the uploads simulated on mainnet and testnet's fees at mainnet's rent (2026-12-18): about 28 XLM to deploy, of which 22.7 for the NFT contract's Wasm and 3.9 for the placeholder's, and 0.2 to 0.3 XLM a delivery. So 100 XLM is some 350 deliveries: top the operator up as it sells. Rent rises with the network's state.

## 1. The contract

1. `campaign.toml` needs the network's section: the registry's id, and for `nft` any contract id for now (testnet's): the next step writes the real one.
2. Build the module for mainnet and the contracts, then deploy:

   ```bash
   make contracts
   make wasm
   bun scripts/campaign-deploy.ts mainnet
   ```

   It uploads the placeholder, deploys the NFT contract with the campaign's supply, registry, prefix and gateway, sets the manifest's hash, checks the prefix it keeps, and writes the contract's id into `[network.mainnet]`. If it stops on a simulation's `MissingValue` right after an upload, the RPC node has not seen the upload yet: run it again, and it skips what is there.

## 2. The server

One server, `gaudy-campaign`, serves both networks. Deploying it again with mainnet's contracts in `campaign.toml` leaves testnet as it was; mainnet is served once its keys are set.

1. Put the operator's address in `worker/wrangler.jsonc`, as `MAINNET_OPERATOR_PUBLIC` (`stellar keys address gaudy-operator-mainnet`), then deploy:

   ```bash
   make worker-wasm
   cd worker && bunx wrangler deploy
   ```

2. From `worker/`, hand it its keys. macOS asks before each Keychain read:

   ```bash
   security find-generic-password -s secure_store:org.stellar.cli-gaudy-operator-mainnet -a "$USER" -w | bunx wrangler secret put MAINNET_OPERATOR_SECRET
   security find-generic-password -s gaudy -a luck-mainnet -w | bunx wrangler secret put MAINNET_LUCK_KEY
   # only when it changes: one token serves both networks
   security find-generic-password -s gaudy -a production -w | base64 -d | bunx wrangler secret bulk
   ```

3. Make it an operator of the contract:

   ```bash
   stellar contract invoke --id <nft> --source gaudy-admin-mainnet --network mainnet -- set_operators --operators "[\"$(stellar keys address gaudy-operator-mainnet)\"]"
   ```

Check it: `curl https://gaudy-campaign.tansu-964.workers.dev/about?network=mainnet` names the network, the contract and the manifest, and the luck key's hash. Publish that hash with the launch.

## 3. The site

```bash
make campaign-e2e   # the built site in a browser with ?network=testnet, on the deployed server
make probe      # every RPC, Horizon and Kraken endpoint the pages call
```

Then commit, and `make deploy-pages`, then `make live`. A mainnet campaign also needs a buyer's story on mainnet itself, with a real wallet and a small sale, before it is announced: no automated story pays real XLM.

## An upgrade while the campaign runs

New art, new odds or new code go into the contract that sells, never into a new one: its id, its tokens, their words and names, and the count of the 1,000 stay. The contract freezes its art at the first mint and keeps its placeholder's hash for good, so `campaign-deploy.ts` goes through `contracts/migrate`: `upgrade` to it, then its one function sets both and moves on to the new code. The script reads the contract before and after, and fails if anything else changed. Stopped half way, run it again.

1. Rehearse it: `make nft-smoke` upgrades a fresh contract between two sales, and `bun scripts/campaign-deploy.ts testnet upgrade <contract>` any contract of the testnet admin's, such as one deployed from the code that sells now.
2. `make contracts wasm worker-wasm`, with the ids in `campaign.toml` untouched.
3. Check that every sale is delivered. A token's picture is drawn when it is delivered, so a sale paid before the change and delivered after it can get other traits than its card showed. The owner accepts that for a buyer caught in the switch, and settles it with them. The server knows only the sales its pages told it of; the chain knows them all, so compare `gaudy ledger --network mainnet sync` with `GET /sale/<address>?network=mainnet` for each address it lists since the last check.
4. Both networks, then at once the server, which refuses every claim while its art is not the contract's (some 40 seconds, `NO SIGNAL` on the card):

   ```bash
   bun scripts/campaign-deploy.ts testnet upgrade
   bun scripts/campaign-deploy.ts mainnet upgrade
   cd worker && bunx wrangler deploy
   ```

5. `make campaign-e2e`, then `make deploy-pages` and `make live`. Pages still open sell on: the contract is theirs too, and a card shows the server's draw before it pays.

Tokens minted before keep their pictures, which are pinned and drawn from the art of their day: tokens 0 to 2 from the manifest `b76ac835…`, commit 5fe8277; from token 3 on, `d2e35f7e…`. The contract keeps only the latest hash, so write here and in `PLAN.md` (The art freezes at launch) the first token of each new one: the contract's `next` at the upgrade.

## A word that lost its first letter

Before January 2027, a word typed with the address's own first letter was minted and named without it: `GANDALF`, on `GANDALF…`, became `ANDALF`. `scripts/correct-word.ts` corrects one token in place, through `contracts/correct`: its word, its picture and metadata, and its name. Its traits, level and number stay. The name needs the buyer: an account consents to each of its names.

1. The fixed server and page are out, or the next such sale loses its letter too.
2. `make contracts worker-wasm`, then `bun scripts/correct-word.ts <network> <address>`. It sends nothing: it reads the chain, says what would change, writes the new picture, its metadata and their CARs into `target/correct/<word>/`, and prints the transaction by which the buyer consents.
3. Pin both: run it with `FILEBASE_TOKEN` set.
4. The buyer signs and sends the transaction from the address itself, which their wallet controls. Any change to the account makes the printed one stale: run the script again for a fresh one.
5. `bun scripts/correct-word.ts <network> <address> send`, once every sale is delivered. The admin sends three transactions, and a mint that falls between them is refused and tried again by the server. If it stops between the upgrade and the correction, it prints the call that ends it.

The server's own record of the sale (`GET /sale/<address>`) keeps the old word and picture; the page reads the chain.

## While it runs

- The server logs an operator balance under 50 XLM at every delivery, with its network: `bunx wrangler tail gaudy-campaign`.
- `GET /sale/<address>?network=mainnet` says what a sale got; a delivery that keeps failing shows its `tries` and its `note`, and the server keeps trying, up to every 15 minutes.
- Pausing the contract (`pause`, by the admin) stops every mint and deploy; paid sales wait and are delivered once it resumes.

## The end

- Once the supply is gone, the server answers `over`, the splash shows the end message with GALLERY and YOURS, and nothing grinds or sells.
- Publish the luck key (`security find-generic-password -s gaudy -a luck-mainnet -w`), so that anyone can check every token: the HMAC-SHA256 of its stored `nonce` (a hash of the session's) under the key is the session's seed, and `nft::token_seed` of that and the address is the token's. `make campaign-smoke` does the same locally.
- Remove the campaign from `config/gaudy.toml` (`[campaign] active`) and deploy: the site sells plain addresses. This also takes away GALLERY and the pictures in YOURS, so keep the campaign active for as long as they should stay. Without `[network.mainnet]` in `campaign.toml` alone, mainnet does too, but still opens on the campaign's splash, with its `soon` line.

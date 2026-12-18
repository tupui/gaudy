# Running the campaign

The campaign's contracts and server, from a fresh contract to the site that sells through it. Each step was run on testnet on 2026-12-18 with the commands below, `testnet` for `mainnet`. Mainnet has not been run: no mainnet contract, server or key exists yet.

## Before anything (the owner)

- **Cloudflare: nothing to buy.** A token is rendered from the layers compiled into the server, in its Durable Object's alarm: 140 to 260 ms of CPU, where a Durable Object has 30 s, with no lower figure given for the Free plan ([limits](https://developers.cloudflare.com/durable-objects/platform/limits/)).
- **Filebase.** The bucket that pins the tokens' files, and its IPFS RPC token in the Keychain: item `gaudy`, account `production`, as base64 of `{"FILEBASE_TOKEN": "…"}`. Nothing reads it but `worker/dev.ts` and `scripts/campaign-worker.ts`, which hand it on without printing it. The pins must outlive the campaign: a paid plan, or a second pinning service.
- **The admin.** A Stellar CLI identity `gaudy-admin-mainnet`, funded. Its key never leaves the CLI. It deploys the contract, sets its manifest and its operators, and can pause it.
- **The registry.** Check that names for accounts are live on mainnet (v0.8.0), and the registry's contract id there.
- **The art is final.** A contract freezes the manifest at its first mint: art changed later needs a new contract.
- **Legal.** The Terms and the Privacy notice for the campaign (`PLAN.md`, Documents), and the lawyer's answers.

## 1. The contract

1. In `campaign.toml`, add `[network.mainnet]`: the registry's id, and for `nft` any contract id for now (the testnet one): the next step writes the real one.
2. Build the module for mainnet and the contracts, then deploy:

   ```bash
   make contracts
   make wasm
   bun scripts/campaign-deploy.ts mainnet
   ```

   It uploads the placeholder, deploys the NFT contract with the campaign's supply, registry, prefix and gateway, sets the manifest's hash, checks the prefix it keeps, and writes the contract's id into `[network.mainnet]`.

## 2. The server

One server, `gaudy-campaign`, serves both networks. Deploying it again with mainnet's contracts in `campaign.toml` leaves testnet as it was; mainnet is served once its keys are set.

```bash
make worker-wasm
cd worker && bunx wrangler deploy && cd ..
bun scripts/campaign-worker.ts mainnet
```

The last makes the operator and the luck key and keeps them in the Keychain (accounts `operator-mainnet`, `luck-mainnet`). On mainnet it stops at the operator's address: send it its XLM (100 covers about a thousand deliveries), and run it again. It then has the admin add the operator to the contract and hands them, as `MAINNET_OPERATOR_SECRET` and `MAINNET_LUCK_KEY`, with the Filebase token to `wrangler secret bulk`. macOS asks before each Keychain read.

Check it: `curl https://gaudy-campaign.tansu-964.workers.dev/about?network=mainnet` names the network, the contract and the manifest, and the luck key's hash the script printed. Publish that hash with the launch.

## 3. The site

```bash
make campaign-e2e   # the built site in a browser with ?network=testnet, on the deployed server
make probe      # every RPC, Horizon and Kraken endpoint the pages call
```

Then commit, and `make deploy-pages`, then `make live`. A mainnet campaign also needs a buyer's story on mainnet itself, with a real wallet and a small sale, before it is announced: no automated story pays real XLM.

## While it runs

- The server logs an operator balance under 50 XLM at every delivery, with its network: `bunx wrangler tail gaudy-campaign`.
- `GET /sale/<address>?network=mainnet` says what a sale got; a delivery that keeps failing shows its `tries` and its `note`, and the server keeps trying, up to every 15 minutes.
- Pausing the contract (`pause`, by the admin) stops every mint and deploy; paid sales wait and are delivered once it resumes.

## The end

- Once the supply is gone, the server answers `over` and the cards say the end message.
- Publish the luck key (`security find-generic-password -s gaudy -a luck-mainnet -w`), so that anyone can check every token: the HMAC-SHA256 of its stored `nonce` (a hash of the session's) under the key is the session's seed, and `nft::token_seed` of that and the address is the token's. `make campaign-smoke` does the same locally.
- Remove `[network.mainnet]` from `campaign.toml`, or the campaign from `config/gaudy.toml`, and deploy: the site sells as before the campaign.

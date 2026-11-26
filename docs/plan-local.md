# Plan: grind in the browser

Today the server grinds every key, holds every hit, and builds and submits every sale. This
plan moves all of it to the visitor's browser, so the site becomes static files reading
Stellar RPC. Payment is checked in the browser, which an honest buyer cannot skip and a
technical one can. Making `G` payment-proof with split keys stays available as an upgrade.

## Decisions (2026-11-26)

1. **Everything runs in the browser, on an honour basis.** The owner accepts that a technical
   visitor can bypass payment, because the value of one address is low.
   - The page grinds, prices, builds the sale and checks the payment.
   - **For `C`:** the local worker reveals the salt only after it has seen the payment
     transaction succeed on chain, paying `PAY_TO` with the contract id as hash memo.
     The salt is in the browser's memory from the moment it is found: every candidate must
     be hashed in full, and SHA-256's last block holds the whole salt. So the check stops
     honest buyers, not someone reading memory or patching the WASM.
   - **For `G`:** the page builds the atomic sale (payment, `CreateAccount`, `SetOptions`)
     and signs `SetOptions` with the vanity key it found. A patched page can drop the
     payment.
   - **Optional upgrade for `G` only:** split keys with a tiny signer worker make `G`
     payment-proof for about a hundred lines of server code (see below). `C` cannot be made
     payment-proof without a factory contract, which the owner rejected.
2. **Fixed price rules.** The price is read from a table keyed by the letters a match fixes,
   with the first-character premium. It is the same in every browser, and no server
   computes it dynamically. This table is already in `crates/server/src/pricing.rs` and
   `layout::letters`; it moves to the shared core so the page uses the same rule.
3. **No shared feed.** Each visitor sees their own machine grinding.

## How it works

### Accounts (`G…`): split keys (optional upgrade, not chosen yet)

- The signer holds a master secret `m`. For each visit it picks a random nonce `n` and
  derives `a = H(m ‖ n) mod ℓ`. It sends the page `n` and `A = a·B`, never `a`.
- The page grinds from `A + b₀·B` with a random `b₀` of its own. The fast kernel already
  walks from any point, so a find gives `b` such that `A + b·B` is the vanity address. The
  page knows `b`, not `a`, so it never holds the account's key, and nobody it shows `b` to
  does either.
- To buy, the page builds the sale transaction itself, with the same Rust builder compiled
  to WASM. It reads the wallet's sequence number and the base reserve from Stellar RPC,
  lazily and cached. The wallet signs.
- The page sends the signer `n`, `b` and the signed envelope. The signer recomputes `a`,
  checks that `(a + b)·B` is the address in the transaction, and checks the transaction's
  shape strictly:
  - exactly three operations: payment of at least the price to `PAY_TO`, then
    `CreateAccount` of the vanity address with at least 3 base reserves, then
    `SetOptions` making the wallet its only signer with master weight 0;
  - the source is the wallet, the hash memo is the vanity address, and the time bounds
    are short.

  It prices the address itself from its word index (decision 3), never from a claim. Then it
  signs with `a + b` and returns the signature. The page submits.
- **The Ed25519 nonce prefix** of the combined key is derived, never chosen by the page:
  `prefix = H(m ‖ "nonce" ‖ n ‖ b)`. It is secret and fixed per key. Two different sales of
  one key cannot share `R`, because `r = H(prefix ‖ message)`, and a test checks this.
- Keys need no state. Replaying a request cannot sell an address twice, because
  `CreateAccount` fails on an existing account.

### Contract addresses (`C…`): the GAUDY factory (rejected, kept for reference)

A Soroban contract with one paid entry point:

```text
deploy(buyer, salt, wasm_hash, constructor_args, claim) -> Address
```

This is the one-call form. The two-call form of decision 1 splits it: `buy` does the payment,
the claim and the reservation; `deploy` checks the caller is the buyer of that salt.

- `buyer.require_auth()`.
- **Effective salt:** `sha256(buyer XDR ‖ salt)`. Someone copying a salt from a pending
  transaction lands on another address, so front-running is impossible.
- **The address:** `deployer().with_current_contract(effective).deployed_address()`.
- **Price on chain:** a flat fee (decision 3). The `claim` is optional and only recorded in
  the event, for the receipt.
- **One call:** it transfers the price in XLM from the buyer to the treasury, deploys with
  `deploy_v2(wasm_hash, constructor_args)`, and emits an event `(buyer, address, price)`.
- **Admin:** may set the price table and the treasury, and may pause. The contract is
  upgradable, so its address, and therefore every address ever sold, never changes.
- **In the browser:** two SHA-256 per candidate, the effective salt and then the contract id
  for the factory. The first block of each is fixed, so each candidate costs two
  compressions.

### Records and receipts

- **`G` sales:** the hash memo names the address; payments to `PAY_TO` are the ledger.
- **`C` sales:** the factory's event names the buyer, the address and the price.
- **EUR and VAT, for `G`:** the worker writes the D1 row at `/sign` time, with the XLM/EUR
  rate from its Reflector cache. It marks the row confirmed when the page reports the
  transaction, or when a later sweep finds it on chain.
- **EUR and VAT, for `C`:** no worker sees the sale, so a sweep reads the factory's events.
  It runs at most every few minutes and only from the last cursor. It also reads the
  payments to `PAY_TO`, as a backstop for both kinds.
- So the record never depends on the page reporting back. The worker is therefore not
  stateless: it holds D1, reads Reflector and runs the sweep. The keys are the only part
  without state.

## Phases

Each phase ends with something that runs, and the first one decides whether to continue.

1. **WASM kernel spike (go or no-go).** Build `vanity-fast` and the salt kernel for
   `wasm32-unknown-unknown` (`getrandom` with `--cfg getrandom_backend="wasm_js"`). Run them
   in one Web Worker per core and measure keys per second on the M1 laptop and on a phone.
   - Compare fiat-crypto's `curve25519_64` backend with `curve25519_32`, since WASM has no
     native 128-bit product.
   - Measure the salt kernel too: WASM has no hardware SHA.
   - Go if a laptop reaches at least 10 M keys/s for `G` (a 6-letter word in under two
     minutes).
   - Otherwise stop here and keep the server grinder.
2. **Split keys in the core.** In `crates/vanity`, add a `split` module: derive `a` from
   `m` and `n`, `A`, combine and verify. Add a strict validator for the sale shape, so the
   builder and the validator live in one crate. Add a walker that starts from a point. Tests:
   - property tests that the combined key signs for the address;
   - the validator refusing every mutation of a valid sale (extra operation, lower price,
     other payee, other signer, missing memo, long time bounds, fee bump);
   - `b` alone revealing nothing (it is just a random scalar).
3. **The signer worker.** Hono with the core in WASM.
   - Routes: `GET /point` returns `n` and `A`; `POST /sign` returns the vanity signature or
     a refusal; `POST /record` records a sale.
   - The master secret goes in with `wrangler secret put`.
   - Rate limits come from Cloudflare.
   - Tests use the existing testnet smoke flow, rewritten for it.
4. **The page grinds.**
   - A pool of Web Workers runs the WASM kernels, with the feed and hunts fed by it.
   - Grab builds the transaction locally; RPC reads are lazy and cached.
   - The wallet signs, the signer co-signs, and the page submits and then reports the sale.
   - The receipt reads the record.
   - The FROZEN band, pagination and the word cap carry over.
5. **The factory contract.**
   - The contract, plus tests for every refusal: wrong claim, short payment, no auth,
     paused.
   - A fuzz test of the claim check against the Rust `Pattern`.
   - A testnet deploy, then the page's `C` hunts grinding for the factory and the connected
     buyer.
   - A security review with the `stellar-audit` skill before mainnet.
6. **Retire the shop server.** `crates/server` keeps its dev tools (CLI `grind` and `bench`)
   or goes. The docs and the legal pages are updated:
   - the factory model for `C`;
   - the browser now calling Stellar RPC directly, which the privacy policy must name;
   - the worker and D1 as processors.

## Security review points

- `m` is the only secret. If it leaks, anyone can derive `a` for any nonce and take the
  unsold finds of any visitor. Store it as a worker secret only, and plan its rotation:
  a new `m` voids open sessions, nothing else.
- The validator is the whole defence for `G`: every field of the sale is checked and nothing
  else is accepted. It is fuzzed in phase 2.
- The signer must never sign arbitrary bytes, only the hash of a transaction it has
  validated.
- The factory holds no funds between calls, and its admin can only change prices, treasury
  and pause. Upgrade authority is the one sensitive power, so it needs a multisig.

## Risks and open questions

- **Speed in WASM is unknown.** The field arithmetic uses 128-bit products, which WASM
  emulates. Phase 1 measures it before anything else is built.
- **Phones and battery.** Grinding drains them. The page should grind only while visible,
  with a cap per device class.
- **RPC from the browser.** Each visitor reads through a public RPC. Reads stay lazy and
  cached, and a failover list is kept, as on the server today.
- **Legal.** The terms change for `C` (deployment through our factory), and the processors
  change. The withdrawal consent line under GRAB is still needed.
- **What we lose:**
  - the shared feed, until a pool exists;
  - rarity pricing of custom hunts and of contract addresses (decision 3);
  - the server-side hunt cap: a visitor hunts as long as they like, on their own machine;
  - the incident log for a `G` found already activated, since nobody on our side sees finds
    before the sale. A failed `CreateAccount` reported by the page, or seen by the sweep,
    can feed it instead.

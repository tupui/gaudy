# Trust and security

This document lists what a buyer has to trust when they buy an address,
what the design removes from that list, and what it does not stop.
It has not been audited.

## Guarantees of the design

**The key is of no use after the sale.** After an account sale, the vanity key has a
weight of 0 on the account, every threshold is 1 and the wallet is its only
signer. This happens in the same transaction as the payment. Hence the vanity
key can do nothing with the account once it is sold, even if it leaks, whether we keep it or not,
as long as the account exists. If the buyer merges it away and the address is
created again, the new account starts with its master key at weight 1.

**No payment without delivery.** The payment, the account creation and
the signer change are the operations of one transaction. Either all of them
are applied or none is. A buyer cannot pay for an account they do not get.

**No delivery without payment.** The vanity key signs the hash of the whole
transaction, payment included. A transaction without the payment, or with a
smaller one, carries no valid signature of the vanity key, and the network
refuses it, since its `SetOptions` needs one. Hence nothing checks a payment
before the handover: there is no handover without it.

**The signed transaction is the offered one.** The wallet signs the transaction
first. The module checks that the signed transaction is exactly the one it
built, with one valid signature of the wallet, before anything is sent. A
change of the transaction after the wallet signed it would make the wallet's
signature invalid.

**The address is new.** `CreateAccount` fails on an account that already
exists. Hence nobody, us included, can have used the account before the sale.

**A contract salt needs no secrecy.** A contract address depends on its
deployer. Only the buyer's deployer can deploy at the address, so the salt is
of no use to anyone else.

## Remaining trust

The buyer still has to trust the following.

- That the price in the transaction is the one shown on the page. The wallet
  displays the transaction before signing it, which allows a check.
- For a contract, that the salt shows after the payment. The page keeps the
  pending sale until it does, and the payment with its memo is on chain.
- That their wallet can sign for an account whose signer is another key. Not
  every wallet does this today.

## The browser module

The visitor's machine grinds, prices and builds the sale in a WebAssembly module (`crates/web` over `vanity::engine`). Outside the module a find is a handle, and no key or salt is ever returned, except a salt whose payment succeeded.

- **`G` accounts.** The module signs only a transaction it built itself, from its own data: the find's price, the compiled `PAY_TO` and network, and the three operations. The page can assert the price it showed, but never set it. The signature covers the whole transaction, so it is worth nothing on one without the payment.
- **The GPU.** On a desktop with WebGPU, one worker also grinds `G` on the GPU. Page scripts can read what a GPU is given, so it only gets public data: points (the centers of the walk), multiples of the base point, and the word filters. No scalar leaves the module. The GPU answers with positions, and the module makes each key from its own scalar. The key has to have the `y` the GPU gave, and the find is checked like any other. Hence a wrong or forged answer can lose a find, but it can never sell a wrong key. Each GPU job starts from a random scalar of its own, so the keys of two jobs are unrelated. Its scalar is wiped once the GPU answers, or once the job is given up. Within a job, as within a batch of the CPU's, keys differ by small known amounts. This does not help to forge a signature, since Ed25519 hashes the public key with the message. `C` salts never go to the GPU, since it would need them.
- **`C` salts.** The salt is sealed with the payment transaction into an escrow (XChaCha20-Poly1305, `vanity::gate`). `release` opens it only for that transaction, carrying the wallet's signature, with a success result. The page gets the escrow when the sale is built, before the wallet signs, and the escrow key is in the public config and in every build. Anyone who takes that key can open the escrow without paying. The escrow keeps the salt hidden in normal use and out of plainly readable storage, nothing more.

For an account, this protects against normal use and against scripts that call the module. It does not protect against someone who reads the module's memory or patches the binary. For a contract, it protects against normal use only. A script that opens the escrow with the public key gets the salt without paying, and so does one that passes `release` a forged success result, since the module cannot tell a forged RPC answer from a real one. A sale is worth at most 50 XLM, and this risk is accepted. Only a server could close it, by holding half of each `G` key and each salt until its payment lands, and the owner chose not to: a campaign's server only delivers.

## What the browser holds

- **No secret of ours.** `PAY_TO` is a public address that receives the
  payments. The sale itself needs no server and no key of ours. A campaign's
  server (`worker/`) delivers its NFTs, and deploys the `C` addresses it
  sells; its operator key pays for that alone, and never signs for a buyer.
- **Vanity keys in memory only.** A key lives in its worker's memory from the
  moment it is found to the sale, and is wiped when the page forgets the find
  or the sale lands. It never touches the disk.
- **Randomness from the browser.** Every key, salt and nonce is drawn from
  `crypto.getRandomValues`, 64 bytes for the scalar a walk starts from, and
  nothing else goes into it: no seed, no clock, no other generator. Each
  worker and each GPU job draws its own. A generator that fails, or that is
  plainly broken (few different bytes, or a draw that starts as a recent one
  did), stops the module, and there is no fallback (`vanity::random`). `make
  wasm-check` checks all of this on the built module. No check can spot bad
  randomness that looks good, so this trusts the browser's generator, like
  any wallet that creates keys in it.
- **Constant time.** Only dalek multiplies by a scalar, in constant time. The
  fast kernels, on the CPU and the GPU, compute on public points alone. A
  browser's compiler does not promise to keep constant-time code so.
- **Walked scalars, signed with care.** A vanity key is a scalar, not a seed.
  It signs through `ed25519_dalek::hazmat::raw_sign`, which can leak the
  scalar if it is given a wrong public key. The public key is then computed
  from the scalar before each signature, and the signature is verified before
  it is used.
- **Checked hits.** Every hit is derived again the slow way before it can be
  sold. A kernel bug, the GPU's included, can lose hits but cannot sell a
  wrong key. Before it grinds, a GPU has to answer a test job exactly as the
  module's own kernel does.
- **A contract sale** is sealed in IndexedDB from the wallet's signature on.
  Once the payment lands, the record also holds the network's result, so the
  salt opens again without the network. A fee bump someone else wraps around
  the payment changes nothing: the salt opens with the envelope the wallet
  signed. It is deleted when the buyer closes
  the salt's card, once a campaign's server has delivered, or on a definitive answer that the payment never lands; an
  error never deletes it (`docs/sale.md`).

## Rules for the code

The rules are given in [AGENTS.md](../AGENTS.md#rules). In short, anything
that signs or builds a transaction lives in `crates/vanity`, the module's
exports never return a key, and the test wallets are throwaway testnet keys
made by the tests.

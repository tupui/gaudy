# Trust and security

This document lists what a buyer has to trust when they buy an address, and
what the design removes from that list. The project is a prototype on testnet
and has not been audited.

## Guarantees of the design

**The key is of no use after the sale.** After an account sale, the vanity key has a
weight of 0 on the account and the wallet is its only signer. This happens in
the same transaction as the payment. Hence the vanity key can do nothing with
the account once it is sold, whether we keep it or not.

**No payment without delivery.** The payment, the account creation and
the signer change are the operations of one transaction. Either all of them
are applied or none is. A buyer cannot pay for an account they do not get.

**The signed transaction is the offered one.** The wallet signs the transaction
before we add anything. The server checks that the signed transaction is
exactly the offered one, then adds only the vanity key's signature. A change
of the transaction after the wallet signed it would make the wallet's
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
- For a contract, that the salt is revealed after the payment. The salt is
  part of the receipt, and the payment with its memo is on chain.
- That their wallet can sign for an account whose signer is another key. Not
  every wallet does this today.

## The browser module

The site is moving to the browser: the visitor's machine grinds, prices and builds the sale in a WebAssembly module (`crates/web` over `vanity::engine`). Outside the module a find is a handle, and no key or salt is ever returned.

- **`G` accounts.** The module signs only a transaction it built itself, from its own data: the find's price, the compiled `PAY_TO` and network, and the three operations. The page can assert the price it showed, but never set it. The signature is worth nothing without the payment, since the network applies the operations together.
- **`C` salts.** The salt is sealed with the payment transaction into an escrow (XChaCha20-Poly1305, `vanity::gate`). `release` opens it only for that transaction, carrying the wallet's signature, with a success result. The escrow key ships in every build, so it is not a secret: it only keeps the salt out of plainly readable storage.

This protects against normal use and against scripts that call the module. It does not protect against someone who reads the module's memory or patches the binary. A script that passes `release` a forged success result also gets the salt, since the module cannot tell a forged RPC answer from a real one. A sale is worth at most 50 XLM, and this risk is accepted. Only a server could close it, by holding half of each `G` key, and the owner chose to run none.

## Server state

- **No long-lived secret.** `PAY_TO` is a public address that receives the
  payments. The server holds no account of its own and sends no XLM.
- **Vanity keys in memory only.** A key lives in memory from the moment it is
  found to the sale, and is dropped after. It never touches the disk. A
  restart loses the unsold keys, which is fine since they were unsold.
- **Walked scalars, signed with care.** A vanity key is a scalar, not a seed.
  It signs through `ed25519_dalek::hazmat::raw_sign`, which can leak the
  scalar if it is given a wrong public key. The public key is then computed
  from the scalar before each signature, and the signature is verified before
  it is used.
- **Checked hits.** Every hit is derived again the slow way before it reaches
  the shop. A kernel bug can lose hits but cannot sell a wrong key.

## Rules for the code

The rules are given in [AGENTS.md](../AGENTS.md#rules). In short, anything
that signs or builds a transaction lives in `crates/vanity` with tests, and
the server only wires it up. The test wallets in `scripts/` are throwaway
testnet keys.

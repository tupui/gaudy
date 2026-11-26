# The sale

This document follows one address from the moment a buyer grabs it to the
receipt. The HTTP routes are listed in [AGENTS.md](../AGENTS.md#api), and the
price itself is explained in the [README](../README.md#pricing).

## Grab

A buyer pauses the feed, connects a wallet and grabs an address
(`POST /grab/{address}`). The server first checks that the wallet account
exists on the network. Then it asks the network whether the address is still
free. An account that already exists, or a contract that already has an
instance, is removed from the shop and the grab answers `410 taken`.

The address is then held for this order during `HOLD_SECS`, 120 seconds by
default. While the hold runs, no one else can grab it (`409 sniped`). The same
wallet grabbing again gets the same offer back. The hold time is also the
`max_time` of the transaction. Hence the network refuses the transaction once
the hold has run out, and a late signature can never pay for an address that
went back on sale.

The grab answers with the order id, the unsigned transaction, the price and,
for an account, the starting balance the wallet puts into the new account.

## The transactions

An account is sold with one transaction whose source is the buyer's wallet.
It is made of three operations:

1. `Payment` of the price from the wallet to `PAY_TO`,
2. `CreateAccount` of the vanity address, funded by the wallet with 3 base
   reserves plus `STARTING_BALANCE_MARGIN`,
3. `SetOptions` on the vanity account, which adds the wallet as a signer of
   weight 1 and sets the master weight to 0.

The three operations succeed together or fail together. `CreateAccount` fails
on an account that already exists. This makes it the last check that the
address is free, at the moment the transaction is applied. The third
operation is the only one the vanity key signs. Once it is applied, the
vanity key has no weight on the account and the wallet is its only signer.

A contract address is sold with a plain `Payment` from the wallet to
`PAY_TO`. Once the payment succeeds, the server reveals the salt. The buyer
then deploys with their own deployer and this salt.

Every sale carries a hash memo, which is the 32 raw bytes of the address it
pays for. Each payment to `PAY_TO` then names what it bought, and the list of
payments to `PAY_TO` is a full record of the sales on chain.

## Signing and submitting

The wallet signs the unsigned transaction first and the page sends it back
(`POST /orders/{id}`). The server checks that the signed transaction is
exactly the one it offered and that it carries exactly one valid signature
from the wallet. Any change, or a bad signature, answers `400 bad_signature`.
The address is then released and can be grabbed again.

For an account, the server adds the vanity key's signature right before it
submits. This is the only signature we ever add. The server then follows the
transaction for up to 40 seconds.

| Outcome | Answer | What happens to the address |
|---|---|---|
| The transaction succeeds | `200` with the receipt | Sold. The vanity key is dropped, or the salt is revealed. |
| The account already exists | `410 taken` | Removed from the shop and written to `incidents.jsonl`. |
| Another failure, such as an underfunded wallet | `422 tx_failed` | Released, and can be grabbed again. |
| No answer from the network | `202 pending` | Locked until the reconciler decides. |

## Unknown outcomes

An order whose outcome is unknown stays locked. It is never freed by time
alone, since the transaction might still land. A reconciler runs every 5
seconds. Once the latest ledger has closed after the transaction's `max_time`,
the transaction can no longer be included. The reconciler then asks the
network. If the transaction is found, its result decides. Otherwise, for an
account, the order counts as delivered when the wallet is a signer of the
vanity account, and the address is released when it is not.

## Incidents

An account address found already on the network is not sold. It is written to
`incidents.jsonl` with the time, the network, the reason, and what the account
looks like. The two reasons are `taken_at_grab` and `create_account_exists`.
Such an address should not happen, since the keys are walked from a random
scalar. Hence each line is worth a look by the operator. A contract address
that already has an instance is only dropped from the shop.

## Receipts, EUR and VAT

A delivered order is stored in SQLite (`DB_PATH`) and the page offers a
printable receipt. It holds the address, the wallet, the network, the price,
`PAY_TO`, the memo and the transaction. A contract receipt adds the salt, the
deployer and the commands to deploy at the address. The `SELLER_*` settings are printed on it.

Each sale also records its price in EUR for the books. The rate is XLM in USD
over EUR in USD, read from two Reflector oracles on chain. It is fetched only
when a grab or a sale needs it and the cached rate is older than 5 minutes. A
grab never waits for the oracle. A delivery waits 2 seconds at most, after
which the sale goes on without EUR. `ORACLE=off` leaves EUR out.

Prices contain VAT at `VAT_RATE`, 20% by default. The receipt shows the VAT
inside the price, `price × rate / (100 + rate)`, and never adds it on top.
`VAT_RATE=0` leaves VAT out.

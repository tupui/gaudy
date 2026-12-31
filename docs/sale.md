# The sale

This document follows one address from the moment a buyer opens its card to
the receipt. Everything happens in the buyer's browser, through the module
(`crates/web` over `vanity::engine`) and the page's sale code
(`web/src/sale/`). The price itself is explained in the
[README](../README.md#pricing).

## The card

A find lives in the Web Worker that ground it. The page only holds a handle,
and the key or salt never leaves the worker. Opening a card shows the address
huge, its price in XLM with the euro value beside it, and for an account the
starting balance the wallet will put into it.

The buyer connects a wallet, ticks the consent to immediate delivery, and
presses BUY NOW. Pressed before the consent, BUY NOW only points at it.

A browser lets a page open a wallet's window only while it handles a press,
and one window per press. Hence everything the sale waits for comes before
BUY NOW. Once the consent is ticked, the page reads three things from the
network, at once: the latest ledger for the base reserve (cached a minute),
the wallet's sequence number, and whether the address already exists. An
address on the network shows TAKEN, and nothing is signed. The worker then
builds the transaction, and BUY NOW hands it to the wallet at once. An offer
older than two minutes is made again first, on a press of its own.

While a campaign runs, a word sells once, with its NFT and its name. When
either is taken, a hunt for the word stops before it grinds, and a card of it
shows TAKEN. The consent asks the campaign's server for both again, and
nothing is signed if the word went in between. An account whose word can be a
name gets one more press before BUY NOW, SIGN THE NAME, since the wallet signs
that apart from the payment. A wallet that will not sign it buys the address
and its NFT without the name.

Two buyers may still sign a payment for the same word. So the page sends none
before the server holds the word for it, by its transaction's hash. The chain
says when a hold ends: a payment that landed has sold the word, and one that
failed, or did not land within its time limit, frees it. The other buyer sees
TAKEN, and their signed payment is never sent.

A campaign's `C` address deploys only from the NFT contract it was ground for.
The server therefore refuses a page built for another contract: the card shows
OLD PAGE, and nothing is signed.

## The transactions

An account is sold with one transaction whose source is the buyer's wallet.
It is made of three operations:

1. `Payment` of the price from the wallet to `PAY_TO`,
2. `CreateAccount` of the vanity address, funded by the wallet with its
   starting balance,
3. `SetOptions` on the vanity account, which adds the wallet as a signer of
   weight 1, sets the master weight to 0 and the three thresholds to 1.

Stellar cannot remove a master key: a weight of 0 is what disables it. The
network then refuses its signature whatever the thresholds. Software that
checks signatures itself may not: at a threshold of 0, the SEP-10 check of
stellar-sdk accepts a login signed by a key of weight 0. At 1 it refuses it.

The three operations succeed together or fail together. `CreateAccount` fails
on an account that already exists, which makes it the last check that the
address is free, at the moment the transaction is applied. The worker builds
this transaction from its own data: the find's price, the compiled `PAY_TO`
and network. The page may only assert the price it showed; another price
refuses the sale.

The vanity key signs exactly this transaction. A Stellar signature covers the
hash of the whole transaction: its source, fee, sequence number, time limit,
memo and every operation. A transaction without the payment, or with a
smaller one, has another hash, and the vanity key's signature does not verify
on it. The network then refuses it, since its `SetOptions` has the vanity
account as source and needs that signature. Hence the signature can be handed
to the page before the wallet signs, and no step checks a payment first: the
network applies the payment and the handover together, or neither.

The starting balance is 3 base reserves plus the margin in the config, 2.5 XLM
at today's base reserve of 0.5 XLM. An account must hold 2 base reserves, and
one more for each signer, so the `SetOptions` that adds the wallet needs 3. An
account at exactly that minimum cannot pay a fee, since a fee may not take it
below its minimum. The margin, 1 XLM, lets the new account send its own
transactions from the start. The starting balance stays in the account and
belongs to the buyer.

A contract address is sold with a plain `Payment` from the wallet to
`PAY_TO`. A salt cannot be handed over the way an account is: it is data the
buyer has to learn, and no operation delivers it. The sale is then pay first,
show after. The worker seals the salt, with that payment, into an escrow the
page keeps, and the module opens it once the payment succeeds. The salt is of
use to the buyer only: the address hashes in the deployer, and a deploy needs
the deployer's authorization. What the escrow does not stop is in
[security.md](security.md#the-browser-module).

Every sale carries a hash memo, the 32 raw bytes of the address it pays for.
Each payment to `PAY_TO` then names what it bought, and the payments to
`PAY_TO` are a full record of the sales on chain. Every sale transaction is
valid for 5 minutes (`valid_secs`).

## Signing and submitting

The wallet signs first. For an account, the module then checks that the
signed transaction is exactly the one it built, with one valid signature of
the wallet, adds the vanity key's signature and returns the envelope. For a
contract, the module checks the signed payment the same way before it is
sent, since a payment the wallet changed would leave a paid buyer without a
salt. The pending escrow goes to the browser's IndexedDB before the payment
is sent.

Before the wallet is asked, the page reads what it can spend, past its
reserve and its open offers. Too little shows NO FUNDS with both amounts, and
nothing is signed.

The page sends the transaction and asks for it until the network answers
(`web/src/net/stellar.js`). If the network is down for the send, the page sends
the same transaction again until a node takes it or its time limit passes: the
ledger takes it once. Only a definitive answer settles a sale. A failed
call says nothing about whether money moved, so once a sale is sent, an error
of any kind only makes the page ask again. A refused send is final only if no
other endpoint may have sent the transaction, and once a later ledger does not
have it. A transaction not found is final only once a ledger has closed after
its time limit, on a node that still holds every ledger of its window; past
that node's history, Horizon decides.

Anyone who sees a signed sale can wrap it in a fee bump and send it first.
The sale then lands as it is, and the network still answers for its hash, but
with the fee bump's envelope and with the sale's result inside the fee bump's.
The module reads both kinds of results, and a contract's salt opens with the
envelope the wallet signed.

| Answer | Shown | What happens |
|---|---|---|
| Success | YOURS | An account: the key is wiped. A contract: the escrow opens and the salt shows. |
| The account already exists | TAKEN | Nothing moved. |
| The wallet has no account, or too little XLM, before it signs | NO FUNDS | Nothing moved. TRY AGAIN reads the wallet afresh. |
| Another failure, such as a wallet emptied since | REKT | Nothing moved; the escrow is deleted. |
| Not in any ledger of its window | TOO SLOW | Nothing moved; the escrow is deleted. |
| No answer two minutes past the time limit | NO SIGNAL | The outcome is unknown. A contract's escrow stays: TRY AGAIN waits for its payment, and its salt shows on a later visit once it lands. An account that then shows as taken still reads NO SIGNAL, since that payment may have created it. |
| Success, but the salt does not open | PAID | The escrow stays, and the buyer is asked to write to us. |

A sale that did not happen but can be tried again, one the wallet did not sign
included, keeps its address when the buyer closes the card: it moves under the
word's input, with GRAB. The page then reloads into a new release only once
the buyer dismisses it, since a reload loses the address and its key.

The escrow of a contract sale goes to the browser's IndexedDB before the
payment is sent. Once the payment lands, the record also keeps the network's
result, so the salt opens again from the record alone. The record is deleted
when the buyer closes the card that shows the salt, once it was up for a
second, or on a definitive answer that the payment never lands. During a
campaign the server deploys with the salt, so the record stays until the
server has delivered, and is deleted then. Nothing else removes it. A card opened from YOURS shows no salt it was not given, and
deletes none.

A tab closed during a contract sale is settled on the next visit: the page
asks the network once about every pending escrow, and shows each salt that is
ready, one card after another. The rest wait for the next visit. A second try
on the same address waits for the first payment and never pays again: the
network has no record of a contract address being paid for, only the
browser does.

## Receipts

Receipt prints the sale: the seller, the item, the price with its VAT, and
the consent to immediate delivery. It is on the card of an address the wallet
bought, right after the sale and later from YOURS, which lists the wallet's
sales of the last year, read from Horizon.
The page saves no file of its own. A phone may ignore a print that waited for
the network, and an installed app any print, so a phone shows the receipt
instead. One button there shares its text, or prints it in a browser that
cannot share.

A receipt is priced when it is opened. The rate is XLM in USD over EUR in
USD, read from Reflector's oracles at the time of the sale, through
`simulateTransaction`. Reflector keeps about 18 hours, so an older sale is
priced from Kraken's first XLM/EUR trade at or after the sale, and the
receipt names its source. Our books, kept with `gaudy ledger`, read
Reflector within the window, so an old receipt can differ slightly from them;
invoices come from the books.

Prices contain VAT at the configured rate, 20%. The receipt shows the VAT
inside the price, `price × rate / (100 + rate)`, and never adds it on top.

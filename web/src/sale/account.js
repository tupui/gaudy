// Buying a G account. One transaction from the wallet pays PAY_TO, creates
// the account with the wallet's own XLM, and makes the wallet its only
// signer. The engine builds and co-signs it; the wallet signs first.
//
// It takes two steps, so that a page can do all its waiting before the press
// that opens the wallet: `offerAccount` reads the chain and builds the
// transaction, `payAccount` has the wallet sign it and sends it.
// `buyAccount` is both, for whoever needs no press.
//
// `engine` is the find's engine, in a worker or in process: its methods may
// return promises. `sign` takes the unsigned envelope in base64 and returns
// the signed one, or throws an error named `cancelled`. `hold` gets the offer
// once the wallet has signed it: what it throws stops the sale before anything
// is sent. Network: one ledger
// read (cached), one account read and one existence check, then the send and
// the wait for its answer.

import { fromBase64, toBase64 } from '../net/bytes.js';
import { lost, short } from './answer.js';

/**
 * What the wallet will sign: `{status: 'offer', …}`, or `{status:
 * 'taken'|'noaccount'|'lowfunds'}`. Throws what the engine does, or `offline`.
 */
export async function offerAccount({ chain, engine, find, wallet, now = () => Date.now(), onStep = () => {} }) {
  onStep('check');
  const [baseReserve, account, taken] = await Promise.all([chain.baseReserve(), chain.account(wallet), chain.exists(find.address)]);
  if (taken) return { status: 'taken' };
  if (!account) return { status: 'noaccount' };
  const from = Math.floor(now() / 1000);
  const offer = await engine.sellAccount(find.handle, find.address, wallet, account.seq, baseReserve, from, find.price);
  return short(offer, account.spendable(baseReserve)) ?? { status: 'offer', from, ...offer };
}

/**
 * `{status: 'bought', hash, wallet, price, funding, time}`, or
 * `{status: 'taken'|'expired'|'failed', hash}`. Anything else throws an error
 * whose `name` says what (the module's, `cancelled`, `offline`, `unknown`).
 * Only `unknown` comes after the sale was sent. `sign` is called at once.
 */
export async function payAccount({ gaudy, chain, engine, find, wallet, offer, sign, hold = async () => {}, onStep = () => {} }) {
  onStep('sign');
  const signed = fromBase64(await sign(toBase64(offer.unsigned)));
  const envelope = gaudy.finalizeAccount(offer.tx, wallet, signed, offer.vanity, offer.vanitySignature);
  await hold(offer);
  onStep('submit');
  const answer = await chain.send(envelope, offer.hash, { from: offer.from, until: offer.maxTime });
  if (answer.status !== 'SUCCESS') return { ...lost(gaudy, answer), hash: offer.hash };
  await engine.forget(find.handle);
  return { status: 'bought', hash: offer.hash, wallet, price: offer.price, funding: offer.funding, time: answer.time };
}

/** The offer, paid at once: `payAccount`'s answer, or why there was no offer. */
export async function buyAccount(sale) {
  const offer = await offerAccount(sale);
  return offer.status === 'offer' ? payAccount({ ...sale, offer }) : offer;
}

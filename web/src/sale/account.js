// Buying a G account. One transaction from the wallet pays PAY_TO, creates
// the account with the wallet's own XLM, and makes the wallet its only
// signer. The engine builds and co-signs it; the wallet signs first.
//
// `engine` is the find's engine, in a worker or in process: its methods may
// return promises. `sign` takes the unsigned envelope in base64 and returns
// the signed one, or throws an error named `cancelled`. Network: one ledger
// read (cached), one account read and one existence check, then the send and
// the wait for its answer.

import { fromBase64, toBase64 } from '../net/bytes.js';
import { lost } from './answer.js';

/**
 * `{status: 'bought', hash, wallet, price, funding, time}`, or
 * `{status: 'taken'|'expired'|'failed'|'noaccount', hash?}`. Anything else
 * throws an error whose `name` says what (the module's, `cancelled`,
 * `offline`, `unknown`). Only `unknown` comes after the sale was sent.
 */
export async function buyAccount({ gaudy, chain, engine, find, wallet, sign, now = () => Date.now(), onStep = () => {} }) {
  onStep('check');
  const [baseReserve, seq, taken] = await Promise.all([chain.baseReserve(), chain.account(wallet), chain.exists(find.address)]);
  if (taken) return { status: 'taken' };
  if (seq === null) return { status: 'noaccount' };

  const from = Math.floor(now() / 1000);
  const offer = await engine.sellAccount(find.handle, find.address, wallet, seq, baseReserve, from, find.price);
  onStep('sign');
  const signed = fromBase64(await sign(toBase64(offer.unsigned)));
  onStep('submit');
  const envelope = gaudy.finalizeAccount(offer.tx, wallet, signed, offer.vanity, offer.vanitySignature);
  const answer = await chain.send(envelope, offer.hash, { from, until: offer.maxTime });
  if (answer.status !== 'SUCCESS') return { ...lost(gaudy, answer), hash: offer.hash };
  await engine.forget(find.handle);
  return { status: 'bought', hash: offer.hash, wallet, price: offer.price, funding: offer.funding, time: answer.time };
}

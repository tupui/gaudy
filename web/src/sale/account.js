// Buying a G account. One transaction from the wallet pays PAY_TO, creates
// the account with the wallet's own XLM, and makes the wallet its only
// signer. The engine builds and co-signs it; the wallet signs first.
//
// `engine` is the find's engine, in a worker or in process: its methods may
// return promises. `sign` takes the unsigned envelope in base64 and returns
// the signed one. Network: one ledger read (cached), one account read and one
// existence check, then the submit and its polling.

import { fromBase64, toBase64 } from '../net/bytes.js';

/** `{status: 'bought'|'taken'|'expired'|'failed'|'no-account', hash?, price?, funding?}` */
export async function buyAccount({ gaudy, chain, engine, find, wallet, sign, now = () => Date.now(), onStep = () => {} }) {
  onStep('check');
  const [ledger, seq, taken] = await Promise.all([chain.ledger(), chain.account(wallet), chain.exists(find.address)]);
  if (taken) return { status: 'taken' };
  if (seq === null) return { status: 'no-account' };

  const offer = await engine.sellAccount(find.handle, wallet, seq, ledger.baseReserve, Math.floor(now() / 1000), find.price);
  onStep('sign');
  const signed = fromBase64(await sign(toBase64(offer.unsigned)));
  const envelope = gaudy.finalizeAccount(offer.tx, wallet, signed, offer.vanity, offer.vanitySignature);

  onStep('submit');
  try {
    await chain.submit(envelope);
  } catch (error) {
    if (error.outcome?.taken) return { status: 'taken', hash: offer.hash };
    throw error;
  }
  const landed = await chain.wait(offer.hash, offer.maxTime);
  if (landed.status === 'EXPIRED') return { status: 'expired', hash: offer.hash };
  const outcome = gaudy.outcome(landed.result);
  if (!outcome.ok) return { status: outcome.taken ? 'taken' : 'failed', hash: offer.hash, code: outcome.code };
  await engine.forget(find.handle);
  return { status: 'bought', hash: offer.hash, price: offer.price, funding: offer.funding };
}

// Buying a C address: a payment to PAY_TO naming the contract, and the salt
// for the buyer's own deployer once that payment succeeds. The salt stays
// sealed in an escrow (`escrows`) from the moment the wallet signs, so a tab
// closed mid-sale finds it again on the next visit (`settlePending`).
//
// Network: one account read and one existence check, then the submit and its
// polling; on a later visit, one `getTransaction` per pending escrow.

import { fromBase64, toBase64 } from '../net/bytes.js';

/** `{status: 'bought'|'taken'|'expired'|'failed'|'no-account', hash?, salt?, address?}` */
export async function buyContract({ gaudy, chain, engine, find, wallet, sign, escrows, now = () => Date.now(), onStep = () => {} }) {
  onStep('check');
  const [seq, taken] = await Promise.all([chain.account(wallet), chain.exists(find.address)]);
  if (taken) return { status: 'taken' };
  if (seq === null) return { status: 'no-account' };

  const offer = await engine.sellContract(find.handle, wallet, seq, Math.floor(now() / 1000), find.price);
  onStep('sign');
  const signed = fromBase64(await sign(toBase64(offer.unsigned)));
  // The payment goes out as the wallet signed it; the module refuses it here
  // if the wallet changed anything, before money moves.
  gaudy.checkSigned(offer.tx, wallet, signed);

  const record = { hash: offer.hash, escrow: offer.escrow, maxTime: offer.maxTime, address: find.address };
  await escrows.put(record);
  onStep('submit');
  try {
    await chain.submit(signed);
  } catch (error) {
    await escrows.delete(record.hash);
    throw error;
  }
  const settled = await settle({ gaudy, chain, escrows, record });
  if (settled.status === 'bought') await engine.forget(find.handle);
  return settled;
}

/** Waits for one pending sale and releases its salt. The escrow is deleted once the sale is settled either way. */
export async function settle({ gaudy, chain, escrows, record }) {
  const landed = await chain.wait(record.hash, record.maxTime);
  if (landed.status === 'EXPIRED') {
    await escrows.delete(record.hash);
    return { status: 'expired', hash: record.hash };
  }
  const outcome = gaudy.outcome(landed.result);
  if (!outcome.ok) {
    await escrows.delete(record.hash);
    return { status: 'failed', hash: record.hash, code: outcome.code };
  }
  const salt = gaudy.releaseContract(record.escrow, landed.envelope, landed.result);
  await escrows.delete(record.hash);
  const hex = [...salt].map((b) => b.toString(16).padStart(2, '0')).join('');
  return { status: 'bought', hash: record.hash, address: record.address, salt: hex };
}

/** Settles every escrow a closed tab left behind. */
export async function settlePending({ gaudy, chain, escrows }) {
  const records = await escrows.all();
  return Promise.all(records.map((record) => settle({ gaudy, chain, escrows, record })));
}

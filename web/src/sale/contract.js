// Buying a C address: a payment to PAY_TO naming the contract, and the salt
// for the buyer's own deployer once that payment succeeds.
//
// The salt stays sealed in an escrow (`escrows`) from the moment the wallet
// signs. Once the payment lands, the record keeps what opens it, so the salt
// opens again without the network: the envelope as the wallet signed it, not
// as the network reports it (anyone who sees it can wrap it in a fee bump),
// and the chain's result. The record goes when the buyer closes the salt's
// card, or when the chain says the payment never lands; an error never
// removes it. A tab closed mid-sale finds it on the next visit
// (`settlePending`), and a second try on the same address waits for the
// first payment instead of making another.
//
// It takes two steps, as an account's (account.js, `hold` included):
// `offerContract`, then `payContract` once the wallet may open.
//
// Network: one ledger read (cached), one account read and one existence check, then the send and the
// wait for its answer; on a later visit, one read per pending escrow.

import { fromBase64, toBase64 } from '../net/bytes.js';
import { lost, short } from './answer.js';

const windowOf = (record) => ({ from: record.from, until: record.until });
const hex = (bytes) => [...bytes].map((b) => b.toString(16).padStart(2, '0')).join('');

/**
 * What the wallet will sign: `{status: 'offer', …}`, or `{status:
 * 'taken'|'noaccount'|'lowfunds'}`. An address already paid for is not offered again:
 * its first payment is waited for, and this is that sale's answer.
 */
export async function offerContract({ gaudy, chain, engine, find, wallet, escrows, now = () => Date.now(), onStep = () => {} }) {
  onStep('check');
  const pending = (await escrows.all()).find((r) => r.address === find.address);
  if (pending) {
    onStep('submit');
    const result = pending.landed
      ? open(gaudy, pending)
      : await settle(gaudy, escrows, pending, await chain.wait(pending.hash, windowOf(pending)));
    if (result.status === 'bought') await engine.forget(find.handle);
    return result;
  }
  const [baseReserve, account, taken] = await Promise.all([chain.baseReserve(), chain.account(wallet), chain.exists(find.address)]);
  if (taken) return { status: 'taken' };
  if (!account) return { status: 'noaccount' };
  const from = Math.floor(now() / 1000);
  const offer = await engine.sellContract(find.handle, find.address, wallet, account.seq, from, find.price);
  return short(offer, account.spendable(baseReserve)) ?? { status: 'offer', from, ...offer };
}

/**
 * `{status: 'bought', hash, address, salt, price, wallet, deployer, time}`,
 * or `{status: 'taken'|'expired'|'failed', hash}`. Anything else throws an
 * error whose `name` says what; `sealed` means paid, and the salt did not
 * open. `sign` is called at once.
 */
export async function payContract({ gaudy, chain, engine, find, wallet, deployer, offer, sign, escrows, hold = async () => {}, onStep = () => {} }) {
  onStep('sign');
  const signed = fromBase64(await sign(toBase64(offer.unsigned)));
  // The payment goes out as the wallet signed it: the module refuses it here
  // if the wallet changed anything, before money moves.
  gaudy.checkSigned(offer.tx, wallet, signed);
  await hold(offer);
  onStep('submit');
  const record = { hash: offer.hash, escrow: offer.escrow, signed, from: offer.from, until: offer.maxTime, address: find.address, price: offer.price, wallet, deployer };
  await escrows.put(record);
  const result = await settle(gaudy, escrows, record, await chain.send(signed, offer.hash, windowOf(record)));
  if (result.status === 'bought') await engine.forget(find.handle);
  return result;
}

/** The offer, paid at once: `payContract`'s answer, or that of `offerContract`. */
export async function buyContract(sale) {
  const offer = await offerContract(sale);
  return offer.status === 'offer' ? payContract({ ...sale, offer }) : offer;
}

/** Every sale closed tabs left: one read each, and the salts that are ready. The rest wait for the next visit. */
export async function settlePending({ gaudy, chain, escrows }) {
  const records = await escrows.all();
  const results = await Promise.allSettled(
    records.map(async (record) =>
      record.landed ? open(gaudy, record) : settle(gaudy, escrows, record, await chain.lookup(record.hash, windowOf(record))),
    ),
  );
  return results.filter((r) => r.status === 'fulfilled' && r.value.status === 'bought').map((r) => r.value);
}

/** Keeps the chain's answer to a pending sale, and opens the salt once it landed. */
async function settle(gaudy, escrows, record, answer) {
  if (answer.status === 'PENDING') return { status: 'pending', hash: record.hash };
  if (answer.status !== 'SUCCESS') {
    await escrows.delete(record.hash);
    return { ...lost(gaudy, answer), hash: record.hash };
  }
  // A record of an older release has no `signed`.
  const landed = { ...record, landed: { envelope: record.signed ?? answer.envelope, result: answer.result, time: answer.time } };
  const sold = open(gaudy, landed);
  // Without it the next visit asks the chain again.
  await escrows.put(landed).catch(() => {});
  return sold;
}

/** The salt of a landed sale, from its record alone. */
function open(gaudy, record) {
  const { envelope, result, time } = record.landed;
  let salt;
  try {
    salt = gaudy.releaseContract(record.escrow, envelope, result);
  } catch (error) {
    // Paid: the record stays, since only it can still give the salt.
    throw Object.assign(new Error(record.hash, { cause: error }), { name: 'sealed' });
  }
  const { hash, address, price, wallet, deployer } = record;
  return { status: 'bought', hash, address, salt: hex(salt), price, wallet, deployer, time };
}

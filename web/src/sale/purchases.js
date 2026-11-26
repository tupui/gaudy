// The GAUDY sales of a wallet, read from its Horizon payments. A sale is a
// native payment from the wallet to PAY_TO in a successful transaction whose
// memo is a hash: the 32 bytes of the bought address. With a create_account
// of that G address in the same transaction it is a G sale, else a C sale.
// Network use: only what `horizon.payments` does.

import { fromBase64 } from '../net/bytes.js';
import { VERSION, seal } from '../../strkey.js';

function strkey(kind, bytes) {
  const raw = new Uint8Array(35);
  raw[0] = VERSION[kind];
  raw.set(bytes, 1);
  return seal(raw);
}

/** Stroops of a Horizon amount such as "25.5000000", exactly. */
function stroops(amount) {
  const [whole, frac = ''] = amount.split('.');
  return Number(whole) * 1e7 + Number(frac.padEnd(7, '0').slice(0, 7));
}

function memoBytes(transaction) {
  if (transaction?.memo_type !== 'hash' || !transaction.memo) return null;
  const bytes = fromBase64(transaction.memo);
  return bytes.length === 32 ? bytes : null;
}

function isSale(record, wallet, payTo) {
  return (
    record.type === 'payment' &&
    record.asset_type === 'native' &&
    record.from === wallet &&
    record.to === payTo &&
    record.transaction?.successful !== false
  );
}

function sale(record, creates) {
  const bytes = memoBytes(record.transaction);
  if (!bytes) return null;
  const account = strkey('G', bytes);
  const kind = creates.get(record.transaction_hash)?.has(account) ? 'G' : 'C';
  return {
    hash: record.transaction_hash,
    time: record.created_at,
    wallet: record.from,
    kind,
    address: kind === 'G' ? account : strkey('C', bytes),
    price: stroops(record.amount),
  };
}

/** The wallet's sales of the last year, newest first. */
export async function purchases({ horizon, payTo, wallet }) {
  const records = await horizon.payments(wallet);
  const creates = new Map();
  for (const r of records) {
    if (r.type !== 'create_account') continue;
    const set = creates.get(r.transaction_hash) ?? new Set();
    set.add(r.account);
    creates.set(r.transaction_hash, set);
  }
  return records
    .filter((r) => isSale(r, wallet, payTo))
    .map((r) => sale(r, creates))
    .filter(Boolean)
    .sort((a, b) => Date.parse(b.time) - Date.parse(a.time));
}

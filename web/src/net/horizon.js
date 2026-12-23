// Horizon, which keeps a year of history where RPC keeps days, for three
// questions:
// - `payments(wallet)`: what did this wallet pay in the last year? It walks
//   /accounts/{wallet}/payments (with the transactions joined in) from the
//   newest record back until one is older than a year, the first time a
//   wallet is asked for, once per session. A 404 means no account, so none.
// - `transaction(hash)`: did a sale older than RPC's history land? One read
//   per pending sale, on the visit after a tab closed.
// - `created(account)`: the transaction that created an account, for a
//   campaign sale whose tab closed before it learnt its own hash. One read.

import { createCache } from './cache.js';

const YEAR_MS = 365 * 24 * 3600 * 1000;
const TIMEOUT_MS = 10_000;
const PAGE = 200;

export function createHorizon(baseUrl, cache = createCache()) {
  const base = baseUrl.replace(/\/+$/, '');

  async function page(url) {
    const response = await fetch(url, { headers: { accept: 'application/json' }, signal: AbortSignal.timeout(TIMEOUT_MS) });
    if (response.status === 404) return null;
    if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
    return response.json();
  }

  async function walk(wallet) {
    const oldest = Date.now() - YEAR_MS;
    const records = [];
    let url = `${base}/accounts/${wallet}/payments?join=transactions&order=desc&limit=${PAGE}`;
    while (url) {
      const body = await page(url);
      const batch = body?._embedded?.records ?? [];
      let old = false;
      for (const record of batch) {
        if (Date.parse(record.created_at) < oldest) {
          old = true;
          break;
        }
        records.push(record);
      }
      const next = body?._links?.next?.href;
      url = !old && batch.length && next ? next : null;
    }
    return records;
  }

  return {
    /** The wallet's payment records of the last year, newest first; fetched once per wallet. */
    payments(wallet) {
      return cache.get(`horizon:${wallet}`, () => walk(wallet));
    },
    /** `{successful, envelope, result, time}`: the XDR in base64 and the close time in Unix seconds, or null when Horizon has none. */
    async transaction(hash) {
      const tx = await page(`${base}/transactions/${hash}`);
      if (!tx) return null;
      return { successful: tx.successful, envelope: tx.envelope_xdr, result: tx.result_xdr, time: Math.floor(Date.parse(tx.created_at) / 1000) };
    },
    /** The hash of the transaction that created `account`, or null while it does not exist. */
    async created(account) {
      const body = await page(`${base}/accounts/${account}/operations?order=asc&limit=1`);
      return body?._embedded?.records?.[0]?.transaction_hash ?? null;
    },
    /** Drops a wallet's payments, after a sale, so the next read has it. */
    forget(wallet) {
      cache.forget(`horizon:${wallet}`);
    },
  };
}

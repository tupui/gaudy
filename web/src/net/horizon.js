// Horizon, for one question: what did this wallet pay in the last year?
// `payments(wallet)` walks /accounts/{wallet}/payments (with the transactions
// joined in) from the newest record back until one is older than a year. It
// calls the network the first time a wallet is asked for, once per session;
// a 404 means the account does not exist, so no payments.

import { createCache } from './cache.js';

const YEAR_MS = 365 * 24 * 3600 * 1000;
const TIMEOUT_MS = 10_000;
const PAGE = 200;

export function createHorizon(baseUrl, { fetch = globalThis.fetch, cache = createCache(), now = () => Date.now(), timeout = TIMEOUT_MS } = {}) {
  const base = baseUrl.replace(/\/+$/, '');

  async function page(url) {
    const response = await fetch(url, { headers: { accept: 'application/json' }, signal: AbortSignal.timeout(timeout) });
    if (response.status === 404) return null;
    if (!response.ok) throw new Error(`${url}: HTTP ${response.status}`);
    return response.json();
  }

  async function walk(wallet) {
    const oldest = now() - YEAR_MS;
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
  };
}

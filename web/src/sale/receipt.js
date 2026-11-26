// A receipt for one sale, built only when the buyer asks. The XLM/EUR rate
// is Reflector's at the sale's close time when the sale is under 18 hours
// old (2 RPC simulations), else Kraken's first trade after it (1 request).
// If both fail the receipt has no EUR. Each rate is cached for the session,
// so a second click makes no call.

import { createCache } from '../net/cache.js';
import { fromBase64, toBase64 } from '../net/bytes.js';

const FRESH_SECS = 18 * 3600;
const STEP_SECS = 300;
const KRAKEN = 'https://api.kraken.com/0/public/Trades';
const TIMEOUT_MS = 10_000;

const rates = createCache();

async function simulate(gaudy, rpc, which, t) {
  const transaction = toBase64(gaudy.oracleCall(which, t));
  const { results } = await rpc.call('simulateTransaction', { transaction });
  const xdr = results?.[0]?.xdr;
  return xdr ? gaudy.priceData(fromBase64(xdr)) : null;
}

/** Reflector's prices at `t`, or null when the oracle has no price there. */
async function reflector(gaudy, rpc, t) {
  const [xlm, fx] = await Promise.all([simulate(gaudy, rpc, 'xlm', t), simulate(gaudy, rpc, 'fx', t)]);
  if (!xlm || !fx) return null;
  return { source: 'reflector', xlm: xlm.price, fx: fx.price, timestamp: Math.min(xlm.timestamp, fx.timestamp) };
}

/** Kraken's first XLMEUR trade at or after `t`, or null when there is none. */
async function kraken(fetch, t) {
  const since = (BigInt(t) * 1_000_000_000n).toString();
  const url = `${KRAKEN}?pair=XLMEUR&since=${since}&count=1`;
  const response = await fetch(url, { signal: AbortSignal.timeout(TIMEOUT_MS) });
  if (!response.ok) throw new Error(`Kraken: HTTP ${response.status}`);
  const body = await response.json();
  if (body.error?.length) throw new Error(`Kraken: ${body.error.join(', ')}`);
  const trade = Object.entries(body.result ?? {}).find(([key]) => key !== 'last')?.[1]?.[0];
  if (!trade) return null;
  return { source: 'kraken', price: String(trade[0]), timestamp: Math.floor(Number(trade[2])) };
}

/** A fresh Rate: the module consumes it when it is passed to `receipt`, so only its inputs are cached. */
function build(gaudy, q) {
  return q.source === 'reflector'
    ? gaudy.Rate.reflector(q.xlm, q.fx, q.timestamp)
    : gaudy.Rate.kraken(q.price, q.timestamp);
}

/** The rate for a sale closed at `t` (Unix seconds), or undefined. Cached per source and time step. */
async function rateAt({ gaudy, rpc, fetch, t, now }) {
  let quote = null;
  if (now - t < FRESH_SECS) {
    const key = `reflector:${Math.floor(t / STEP_SECS)}`;
    try {
      quote = await rates.get(key, () => reflector(gaudy, rpc, t));
    } catch {
      // Fall through to Kraken.
    }
    if (!quote) rates.forget(key);
  }
  if (!quote) {
    try {
      quote = await rates.get(`kraken:${t}`, () => kraken(fetch, t));
    } catch {
      return undefined;
    }
  }
  return quote ? build(gaudy, quote) : undefined;
}

/** The receipt of `sale`: the numbers from the module plus the sale's facts. `now` is in Unix seconds. */
export async function receiptFor({ gaudy, rpc, sale, now = Math.floor(Date.now() / 1000), fetch = globalThis.fetch }) {
  const t = Math.floor(Date.parse(sale.time) / 1000);
  const rate = await rateAt({ gaudy, rpc, fetch, t, now });
  const site = gaudy.site();
  return {
    ...gaudy.receipt(sale.price, rate),
    hash: sale.hash,
    time: sale.time,
    kind: sale.kind,
    address: sale.address,
    wallet: sale.wallet,
    network: site.network,
    payTo: site.payTo,
    seller: site.seller,
  };
}

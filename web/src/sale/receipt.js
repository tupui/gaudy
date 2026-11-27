// A receipt for one sale, built only when the buyer asks. The XLM/EUR rate
// is Reflector's at the sale's close time when the sale is under 18 hours
// old (net/reflector.js), else Kraken's first trade after it
// (net/kraken.js). If both fail the receipt has no EUR. Each rate found is
// cached for the session, so a second click makes no call.

import { createCache } from '../net/cache.js';
import { krakenTrade } from '../net/kraken.js';
import { createReflector } from '../net/reflector.js';

const FRESH_SECS = 18 * 3600;
const STEP_SECS = 300;

const rates = createCache();

/** A rate's inputs from `load`, cached under `key` only when there is one. */
async function cached(key, load) {
  try {
    const quote = await rates.get(key, load);
    if (!quote) rates.forget(key);
    return quote;
  } catch {
    return null;
  }
}

/** The rate for a sale closed at `t` (Unix seconds), or undefined. */
async function rateAt({ gaudy, rpc, fetch, t, now }) {
  if (now - t < FRESH_SECS) {
    const prices = createReflector({ gaudy, rpc });
    const quote = await cached(`reflector:${Math.floor(t / STEP_SECS)}`, () => prices(t));
    if (quote) return gaudy.Rate.reflector(quote.xlm, quote.fx, quote.timestamp);
  }
  const trade = await cached(`kraken:${t}`, () => krakenTrade(t, { fetch }));
  return trade ? gaudy.Rate.kraken(trade.price, trade.timestamp) : undefined;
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

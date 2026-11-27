// The live XLM/EUR rate for the prices on screen: Reflector's latest prices.
// Read only when a price is shown, at most once per 5-minute oracle step,
// shared by every caller.

import { createCache } from './cache.js';
import { createReflector } from './reflector.js';

const STEP_MS = 300_000;

export function createLiveRate({ gaudy, rpc, cache = createCache() }) {
  const prices = createReflector({ gaudy, rpc });

  /** `{xlm, fx, timestamp}`: Reflector's latest prices, as decimal strings. */
  return function rate() {
    return cache.get(
      'live',
      async () => {
        const quote = await prices();
        if (!quote) throw new Error('the oracle has no price');
        return quote;
      },
      { ttl: STEP_MS },
    );
  };
}

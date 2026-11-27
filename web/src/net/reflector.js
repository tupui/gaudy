// Reflector's prices of XLM and of EUR, both in USD, read by simulating its
// contracts through RPC: two simulations per reading, nothing on chain.

import { fromBase64, toBase64 } from './bytes.js';

export function createReflector({ gaudy, rpc }) {
  async function read(which, at) {
    const { results } = await rpc.call('simulateTransaction', { transaction: toBase64(gaudy.oracleCall(which, at)) });
    const retval = results?.[0]?.xdr;
    return retval ? gaudy.priceData(fromBase64(retval)) : null;
  }

  /**
   * `{xlm, fx, timestamp}` with the prices as decimal strings: the latest, or
   * the record at `at` (Unix seconds). Null when the oracle has none there.
   */
  return async function prices(at) {
    const [xlm, fx] = await Promise.all([read('xlm', at), read('fx', at)]);
    if (!xlm || !fx) return null;
    return { xlm: xlm.price, fx: fx.price, timestamp: Math.min(xlm.timestamp, fx.timestamp) };
  };
}

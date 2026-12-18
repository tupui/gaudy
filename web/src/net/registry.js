// Who holds a name in the campaign's registry, read by simulating its
// `fetch_account_id` through RPC: one simulation per name, nothing on chain.
// The registry answers with the holder, or refuses a name nobody holds.

import { toBase64 } from './bytes.js';

/** A name's answer is fresh this long: a card opened again reads it again after. */
const TTL_MS = 60_000;

export function createRegistry({ gaudy, rpc, cache }) {
  /** Whether `name` is taken: true or false, or throws when the answer says neither. */
  return function taken(name) {
    return cache.get(
      `registry:${name}`,
      async () => {
        const answer = await rpc.call('simulateTransaction', { transaction: toBase64(gaudy.registryCall(name)) });
        if (answer.results?.[0]?.xdr) return true;
        // Only the registry's own refusal says nobody holds it, as the server
        // reads it; any other failure says nothing, and the card shows no name line.
        if (/Error\(Contract, #\d+\)/.test(answer.error ?? '')) return false;
        throw new Error(answer.error ?? 'the registry gave no answer');
      },
      { ttl: TTL_MS },
    );
  };
}

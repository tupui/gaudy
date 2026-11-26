// What the page reads from and sends to the chain, through RPC. Calls happen
// only for a grab or a sale, never while the feed runs:
// - ledger(): the base reserve, cached 60 s;
// - account(), exists(): once per grab;
// - submit(), wait(): once per sale, `wait` polling with backoff until the
//   transaction lands or its max time has passed.
// All XDR is built and read by the module (`gaudy`).

import { fromBase64, toBase64 } from './bytes.js';
import { createCache } from './cache.js';

const LEDGER_TTL = 60_000;
const POLL_MS = [1000, 1000, 2000, 2000, 3000, 5000];

export function createStellar({ gaudy, rpc, cache = createCache(), now = () => Date.now(), sleep = defaultSleep }) {
  async function entries(keys) {
    const result = await rpc.call('getLedgerEntries', { keys: keys.map((k) => toBase64(k)) });
    return result.entries ?? [];
  }

  return {
    /** `{sequence, baseReserve}` of the latest ledger. */
    ledger() {
      return cache.get(
        'ledger',
        async () => {
          const latest = await rpc.call('getLatestLedger');
          return { sequence: latest.sequence, baseReserve: gaudy.baseReserve(fromBase64(latest.headerXdr)) };
        },
        { ttl: LEDGER_TTL },
      );
    },

    /** The account's sequence number as a BigInt, or `null` if it doesn't exist. */
    async account(address) {
      const [entry] = await entries([gaudy.accountKey(address)]);
      return entry ? gaudy.accountSeq(fromBase64(entry.xdr)) : null;
    },

    /** Whether a `G` account or a `C` contract instance is on chain. */
    async exists(address) {
      const key = address[0] === 'G' ? gaudy.accountKey(address) : gaudy.contractKey(address);
      return (await entries([key])).length > 0;
    },

    /** Sends an envelope; resolves with its hash, rejects with the network's reason. */
    async submit(envelope) {
      const sent = await rpc.call('sendTransaction', { transaction: toBase64(envelope) });
      if (sent.status === 'PENDING' || sent.status === 'DUPLICATE') return sent.hash;
      const reason = sent.errorResultXdr ? gaudy.outcome(fromBase64(sent.errorResultXdr)) : null;
      throw Object.assign(new Error(`not accepted: ${sent.status}`), { outcome: reason, status: sent.status });
    },

    /**
     * Polls until the transaction is applied or `maxTime` (Unix seconds) has
     * passed: `{status: 'SUCCESS'|'FAILED'|'EXPIRED', envelope, result}` with
     * the envelope and result as bytes when known.
     */
    async wait(hash, maxTime) {
      for (let k = 0; ; k++) {
        const tx = await rpc.call('getTransaction', { hash });
        if (tx.status === 'SUCCESS' || tx.status === 'FAILED') {
          return { status: tx.status, envelope: fromBase64(tx.envelopeXdr), result: fromBase64(tx.resultXdr) };
        }
        // Past its max time, a transaction not found can no longer land.
        if (now() / 1000 > maxTime + 10) return { status: 'EXPIRED' };
        await sleep(POLL_MS[Math.min(k, POLL_MS.length - 1)]);
      }
    },
  };
}

function defaultSleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

// What the page reads from and sends to the chain. Calls happen only for a
// grab or a sale, never while the feed runs:
// - ledger(): the base reserve, cached 60 s;
// - account(), exists(): once per grab;
// - send(): once per sale, then `wait` until the chain answers;
// - lookup(): one read of a pending sale, on the visit after a tab closed.
// All XDR is built and read by the module (`gaudy`).
//
// A sale is a transaction valid in a time window (`{from, until}`, Unix
// seconds). Its answer is `{status, envelope?, result?, time?}`:
// - SUCCESS or FAILED: it landed, with its envelope, result and close time;
// - REJECTED: the network refused it, so it never lands (`outcome` says why);
// - EXPIRED: a ledger closed after `until` and the transaction is not in any
//   ledger of its window, so it never lands;
// - PENDING: no answer yet.
// Nothing short of these settles a sale: an error says nothing about
// whether money moved, so `wait` keeps asking, and gives up with an error
// named `unknown`.

import { fromBase64, toBase64 } from './bytes.js';
import { createCache } from './cache.js';

const LEDGER_TTL = 60_000;
const POLL_MS = [1000, 1000, 2000, 2000, 3000, 5000];
/** One ledger and some: the wait before a refused send looks for its transaction, or sends again. */
const SETTLE_MS = 6000;
/** Sends while the node answers TRY_AGAIN_LATER. */
const SENDS = 3;
/** How long past `until` a sale may stay without an answer before `wait` gives up. */
const GIVE_UP_SECS = 120;

const unknown = (hash) => Object.assign(new Error(`no answer from the network for ${hash}`), { name: 'unknown' });

export function createStellar({ gaudy, rpc, horizon, cache = createCache(), now = () => Date.now(), sleep = defaultSleep }) {
  async function entries(keys) {
    const result = await rpc.call('getLedgerEntries', { keys: keys.map((k) => toBase64(k)) });
    return result.entries ?? [];
  }

  const landed = (status, envelope, result, time) => ({ status, envelope: fromBase64(envelope), result: fromBase64(result), time });

  /** One read of the transaction `hash`: an answer, or PENDING. Throws when no source answers. */
  async function lookup(hash, { from, until }) {
    const tx = await rpc.call('getTransaction', { hash });
    if (tx.status === 'SUCCESS' || tx.status === 'FAILED') return landed(tx.status, tx.envelopeXdr, tx.resultXdr, Number(tx.createdAt));
    // Not found. Only a ledger closed after `until` makes that final, and only
    // if this node still holds every ledger of the window.
    if (!(Number(tx.latestLedgerCloseTime) > until)) return { status: 'PENDING' };
    const oldest = Number(tx.oldestLedgerCloseTime);
    if (!Number.isFinite(oldest)) return { status: 'PENDING' };
    if (oldest <= from) return { status: 'EXPIRED' };
    // The window is older than this node's history: Horizon keeps a year.
    const old = await horizon.transaction(hash);
    if (!old) return { status: 'EXPIRED' };
    return landed(old.successful ? 'SUCCESS' : 'FAILED', old.envelope, old.result, old.time);
  }

  /** Asks until the chain answers; gives up `GIVE_UP_SECS` after `until`, named `unknown`. */
  async function wait(hash, window) {
    for (let k = 0; ; k++) {
      try {
        const answer = await lookup(hash, window);
        if (answer.status !== 'PENDING') return answer;
      } catch (error) {
        if (error.retryable === false) throw error;
      }
      if (now() / 1000 > window.until + GIVE_UP_SECS) throw unknown(hash);
      await sleep(POLL_MS[Math.min(k, POLL_MS.length - 1)]);
    }
  }

  return {
    lookup,
    wait,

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

    /**
     * Sends a sale's envelope and waits for the chain's answer. A refusal is
     * final only once the transaction is nowhere to be found: through
     * failover, another endpoint may have sent it already.
     */
    async send(envelope, hash, window) {
      for (let k = 0; k < SENDS; k++) {
        let sent;
        try {
          sent = await rpc.call('sendTransaction', { transaction: toBase64(envelope) });
        } catch (error) {
          if (error.retryable === false) throw error;
          break;
        }
        if (sent.status === 'PENDING' || sent.status === 'DUPLICATE') break;
        if (sent.status === 'ERROR') {
          const outcome = sent.errorResultXdr ? gaudy.outcome(fromBase64(sent.errorResultXdr)) : null;
          await sleep(SETTLE_MS);
          const answer = await lookup(hash, window).catch(() => null);
          if (answer?.status === 'SUCCESS' || answer?.status === 'FAILED') return answer;
          if (answer) return { status: 'REJECTED', outcome };
          break;
        }
        // TRY_AGAIN_LATER: the node's queue is full, and the same envelope again is harmless.
        await sleep(SETTLE_MS);
      }
      return wait(hash, window);
    },
  };
}

function defaultSleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

// What the page reads from and sends to the chain. Calls happen only for a
// grab or a sale, never while the feed runs:
// - baseReserve(): the latest ledger's, cached 60 s;
// - account(), exists(): once per grab;
// - send(): once per sale, again only while no node has taken it, then `wait`
//   until the chain answers;
// - lookup(): one read of a pending sale, on the visit after a tab closed.
// All XDR is built and read by the module (`gaudy`).
//
// A sale is a transaction valid in a time window (`{from, until}`, Unix
// seconds). Its answer is `{status, envelope?, result?, time?}`, in bytes:
// - SUCCESS or FAILED: it landed, with its envelope, result and close time;
// - REJECTED: the only node that got it refused it, and a later ledger does
//   not have it, so it never lands (`result` says why, if the node did);
// - EXPIRED: a ledger closed after `until` and the transaction is not in any
//   ledger of its window, so it never lands;
// - PENDING: no answer yet.
// Nothing short of these settles a sale: an error says nothing about
// whether money moved. So once a sale is sent, an error of any kind only
// makes `wait` ask again, and it gives up with one named `unknown`.

import { fromBase64, toBase64 } from './bytes.js';
import { createCache } from './cache.js';

const LEDGER_TTL = 60_000;
const POLL_MS = [1000, 1000, 2000, 2000, 3000, 5000];
/** A send, and how often it goes again, and when, while the node answers TRY_AGAIN_LATER. */
const SENDS = 3;
const SEND_MS = 6000;
/**
 * `wait` gives up this long past `until`, after this many more tries: a phone
 * that slept through the window has only just started asking.
 */
const GIVE_UP_SECS = 120;
const LAST_TRIES = 5;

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
    const pending = { status: 'PENDING', ledger: tx.latestLedger };
    if (!(Number(tx.latestLedgerCloseTime) > until)) return pending;
    const oldest = Number(tx.oldestLedgerCloseTime);
    if (!Number.isFinite(oldest)) return pending;
    if (oldest <= from) return { status: 'EXPIRED' };
    // The window is older than this node's history: Horizon keeps a year.
    const old = await horizon.transaction(hash);
    if (!old) return { status: 'EXPIRED' };
    return landed(old.successful ? 'SUCCESS' : 'FAILED', old.envelope, old.result, old.time);
  }

  /**
   * Asks until the chain answers. `refused` is the only node's refusal,
   * `{ledger, result}`: final once a later ledger does not have the sale,
   * since the wallet may have sent it as well. `resend` runs between two
   * reads until it says a node has the sale.
   */
  async function wait(hash, window, { refused, resend } = {}) {
    for (let k = 0, late = 0; ; k++) {
      try {
        const answer = await lookup(hash, window);
        if (answer.status !== 'PENDING') return answer;
        if (refused && answer.ledger > refused.ledger) return { status: 'REJECTED', result: refused.result };
      } catch {
        // No answer says nothing: ask again.
      }
      if (resend && now() / 1000 < window.until && (await resend())) resend = null;
      if (now() / 1000 > window.until + GIVE_UP_SECS && ++late > LAST_TRIES) throw unknown(hash);
      await sleep(POLL_MS[Math.min(k, POLL_MS.length - 1)]);
    }
  }

  return {
    lookup,
    wait,

    /** The base reserve, in stroops. */
    baseReserve() {
      return cache.get(
        'baseReserve',
        async () => gaudy.baseReserve(fromBase64((await rpc.call('getLatestLedger')).headerXdr)),
        { ttl: LEDGER_TTL },
      );
    },

    /** The buyer asks again: a read that failed is made anew, not held back for its minute. */
    retry() {
      cache.forget('baseReserve');
    },

    /**
     * The account's sequence number, and the stroops it can pay out at a base
     * reserve, both BigInt; or `null` if it doesn't exist.
     */
    async account(address) {
      const [entry] = await entries([gaudy.accountKey(address)]);
      if (!entry) return null;
      const xdr = fromBase64(entry.xdr);
      return { seq: gaudy.accountSeq(xdr), spendable: (baseReserve) => gaudy.accountSpendable(xdr, baseReserve) };
    },

    /** Whether a `G` account or a `C` contract instance is on chain. */
    async exists(address) {
      const key = address[0] === 'G' ? gaudy.accountKey(address) : gaudy.contractKey(address);
      return (await entries([key])).length > 0;
    },

    /**
     * Sends a sale's envelope and waits for the chain's answer. A refusal
     * counts only if no other endpoint may have sent the sale already. A
     * network that was down gets the same envelope again once it is back:
     * the chain takes it once.
     */
    async send(envelope, hash, window) {
      let only = true;
      const post = () => rpc.call('sendTransaction', { transaction: toBase64(envelope) }, () => (only = false));
      const resend = () => post().then((sent) => sent.status !== 'TRY_AGAIN_LATER', () => false);
      for (let k = 0; k < SENDS; k++) {
        let sent;
        try {
          sent = await post();
        } catch {
          return wait(hash, window, { resend });
        }
        if (sent.status === 'ERROR' && only) {
          return wait(hash, window, { refused: { ledger: sent.latestLedger, result: fromBase64(sent.errorResultXdr ?? '') } });
        }
        if (sent.status !== 'TRY_AGAIN_LATER') break;
        // The node's queue is full, and the same envelope again is harmless.
        await sleep(SEND_MS);
      }
      return wait(hash, window);
    },
  };
}

function defaultSleep(ms) {
  return new Promise((resolve) => setTimeout(resolve, ms));
}

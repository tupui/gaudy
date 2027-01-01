// The campaign's NFTs, read from its contract's own entries on chain: ids run
// from 0 in the order of the sales, so the ones not read yet are asked for by
// number, 200 a request (the most an RPC node takes), until one is missing.
// - all(): every NFT, for the gallery, YOURS and a receipt. A visit's first
//   call reads them all, since one may have changed; then, at most once a
//   minute, what came since and those still without a name, which may get
//   one. The browser keeps what it has read for when no node answers.
// - over(): whether the last one is out: one key, read once per visit, and
//   never again once it is.

import { fromBase64, toBase64 } from './bytes.js';

const PER_REQUEST = 200;
const TTL_MS = 60_000;

function read(key) {
  try {
    return JSON.parse(localStorage.getItem(key) ?? 'null');
  } catch {
    return null;
  }
}

function write(key, value) {
  try {
    localStorage.setItem(key, JSON.stringify(value));
  } catch {
    // A browser that keeps nothing reads them all again.
  }
}

export function createTokens({ gaudy, rpc, cache }) {
  const { nft, supply } = gaudy.campaign();
  const key = `gaudy-tokens-${gaudy.site().network}-${nft}`;
  const kept = read(key);
  /** By id, in order. */
  const known = new Map(Array.isArray(kept) ? kept.map((t) => [t.id, t]) : []);
  /** Whether this visit has read again what an earlier one kept. */
  let reread = false;
  const next = () => Math.max(-1, ...known.keys()) + 1;

  async function fetchTokens(ids) {
    const { entries } = await rpc.call('getLedgerEntries', { keys: ids.map((id) => toBase64(gaudy.tokenKey(id))) });
    // In no given order, and one that does not exist is left out.
    return (entries ?? []).map((e) => gaudy.readToken(fromBase64(e.xdr)));
  }

  async function load() {
    const stale = [...known.values()].filter((t) => !reread || !t.named).map((t) => t.id);
    for (;;) {
      const from = next();
      const again = stale.splice(0, PER_REQUEST);
      const fresh = Array.from({ length: Math.min(PER_REQUEST - again.length, supply - from) }, (_, i) => from + i);
      if (!fresh.length && !again.length) break;
      const tokens = await fetchTokens([...fresh, ...again]);
      for (const t of tokens.sort((a, b) => a.id - b.id)) known.set(t.id, t);
      write(key, [...known.values()]);
      if (fresh.length && next() < from + fresh.length) break;
    }
    reread = true;
    return [...known.values()];
  }

  return {
    /** Every NFT out, by id: `{id, address, word, level, tier, seed, named}`. */
    all: () => cache.get('tokens', load, { ttl: TTL_MS }),
    /** What this browser has read so far. */
    kept: () => [...known.values()],
    /** After a sale, so the next read has it. */
    forget: () => cache.forget('tokens'),
    async over() {
      return known.has(supply - 1) || read(`${key}-over`) === true || cache.get('over', async () => {
        const [last] = await fetchTokens([supply - 1]);
        if (last) write(`${key}-over`, true);
        return !!last;
      });
    },
  };
}

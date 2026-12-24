// Whether a campaign's word is taken, read by simulation through RPC, nothing
// on chain: each word has one token, which the NFT contract knows, and one
// name, in the registry, which names accounts (`G`) and contracts (`C`) apart.
// The page asks before a hunt grinds for a word and when a card opens; the
// server checks again at the claim, which is what a sale goes by.

import { toBase64 } from './bytes.js';

/** An answer is fresh this long: a card opened again reads it again after. */
const TTL_MS = 60_000;
/** A void `ScVal`: no token carries the word. */
const VOID = 'AAAAAQ==';

export function createTaken({ gaudy, rpc, cache }) {
  const ask = (key, call, held) =>
    cache.get(key, async () => held(await rpc.call('simulateTransaction', { transaction: toBase64(call()) })), { ttl: TTL_MS });
  const failed = (answer) => new Error(answer.error ?? 'the network gave no answer');

  const token = (word) =>
    ask(`token:${word}`, () => gaudy.tokenCall(word), (answer) => {
      const value = answer.results?.[0]?.xdr;
      if (!value) throw failed(answer);
      return value !== VOID;
    });

  const name = (kind, name) =>
    ask(`registry:${kind}:${name}`, () => gaudy.registryCall(kind, name), (answer) => {
      if (answer.results?.[0]?.xdr) return true;
      // Only the registry's own refusal says nobody holds it, as the server
      // reads it; any other failure says nothing.
      if (/Error\(Contract, #\d+\)/.test(answer.error ?? '')) return false;
      throw failed(answer);
    });

  /** Whether the word of a claim or a placement, on an address of `kind`, is taken: true or false, or throws when neither can be said. */
  return async function taken(kind, claim) {
    const answers = await Promise.allSettled([token(claim.word), claim.nameable && name(kind, claim.name)]);
    if (answers.some(({ value }) => value === true)) return true;
    const lost = answers.find(({ status }) => status === 'rejected');
    if (lost) throw lost.reason;
    return false;
  };
}

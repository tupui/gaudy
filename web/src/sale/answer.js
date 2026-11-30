// What the chain's answer to a sale (net/stellar.js) means to the buyer when
// it is not SUCCESS: nothing moved, for one of three reasons.

/** `{status: 'expired'|'taken'|'failed'}` */
export function lost(gaudy, { status, result }) {
  if (status === 'EXPIRED') return { status: 'expired' };
  try {
    return { status: gaudy.outcome(result) === 'taken' ? 'taken' : 'failed' };
  } catch {
    // A refusal without a readable reason is a refusal.
    return { status: 'failed' };
  }
}

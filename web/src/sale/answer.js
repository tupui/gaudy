// What the chain's answer to a sale (net/stellar.js) means to the buyer when
// it is not SUCCESS: nothing moved, for one of three reasons.

/**
 * `{status: 'lowfunds', needs, has}`, in stroops, if the wallet cannot pay
 * `price` and `funding`, before it signs anything. The fee, a fraction of a
 * cent, is left to the network.
 */
export function short({ price, funding = 0 }, spendable) {
  const [needs, has] = [Number(price) + Number(funding), Number(spendable)];
  return has < needs ? { status: 'lowfunds', needs, has } : null;
}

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

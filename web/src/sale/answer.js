// What the chain's answer to a sale (net/stellar.js) means to the buyer when
// it is not SUCCESS: nothing moved, for one of three reasons.

/** `{status: 'expired'|'taken'|'failed', code?}` */
export function lost(gaudy, answer) {
  if (answer.status === 'EXPIRED') return { status: 'expired' };
  const outcome = answer.status === 'FAILED' ? gaudy.outcome(answer.result) : answer.outcome;
  return { status: outcome?.taken ? 'taken' : 'failed', code: outcome?.code };
}

// Kraken's public trades, for the rate of a sale older than Reflector's
// history: one request, no key.

const TRADES = 'https://api.kraken.com/0/public/Trades';
const TIMEOUT_MS = 10_000;

/** The first XLMEUR trade at or after `t` (Unix seconds): `{price, timestamp}`, or null when there is none yet. */
export async function krakenTrade(t, { fetch = globalThis.fetch } = {}) {
  const since = (BigInt(t) * 1_000_000_000n).toString();
  const response = await fetch(`${TRADES}?pair=XLMEUR&since=${since}&count=1`, { signal: AbortSignal.timeout(TIMEOUT_MS) });
  if (!response.ok) throw new Error(`Kraken: HTTP ${response.status}`);
  const body = await response.json();
  if (body.error?.length) throw new Error(`Kraken: ${body.error.join(', ')}`);
  const trade = Object.entries(body.result ?? {}).find(([key]) => key !== 'last')?.[1]?.[0];
  return trade ? { price: String(trade[0]), timestamp: Math.floor(Number(trade[2])) } : null;
}

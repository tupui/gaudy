// Stellar RPC with failover. Each call starts at the endpoint that last
// answered. Any failure moves on to the next one, and a failed endpoint is
// skipped for 30 s, doubling up to 5 min. Errors are named `offline`.

const SKIP_MS = 30_000;
const SKIP_MAX_MS = 300_000;
const TIMEOUT_MS = 10_000;

export const offline = (message) => Object.assign(new Error(message), { name: 'offline' });

export function createRpc(endpoints) {
  const state = endpoints.map(() => ({ skipUntil: 0, skip: SKIP_MS }));
  let first = 0;
  let id = 0;

  async function once(url, method, params) {
    let response;
    try {
      response = await fetch(url, {
        method: 'POST',
        headers: { 'content-type': 'application/json' },
        body: JSON.stringify({ jsonrpc: '2.0', id: ++id, method, params }),
        signal: AbortSignal.timeout(TIMEOUT_MS),
      });
    } catch (error) {
      throw offline(`${url}: ${error.message}`);
    }
    const body = await response.json().catch(() => null);
    if (body?.error) throw offline(`${url}: ${method}: ${body.error.message}`);
    if (!response.ok || !body?.result) throw offline(`${url}: HTTP ${response.status}`);
    return body.result;
  }

  return {
    /**
     * Calls `method`; resolves with its result or rejects once every endpoint
     * failed. `onFailover` runs before a next endpoint: the one that failed
     * may still have done what it was asked.
     */
    async call(method, params, onFailover) {
      const t = Date.now();
      const order = endpoints.map((_, k) => (first + k) % endpoints.length);
      const ready = order.filter((i) => state[i].skipUntil <= t);
      let last;
      for (const i of ready.length ? ready : order) {
        try {
          const result = await once(endpoints[i], method, params);
          state[i].skip = SKIP_MS;
          first = i;
          return result;
        } catch (error) {
          state[i].skipUntil = Date.now() + state[i].skip;
          state[i].skip = Math.min(state[i].skip * 2, SKIP_MAX_MS);
          last = error;
          onFailover?.();
        }
      }
      throw last;
    },
  };
}

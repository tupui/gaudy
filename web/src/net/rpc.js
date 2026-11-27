// Stellar RPC with failover. Each call starts at the endpoint that last
// answered. Any failure moves on to the next one, and a failed endpoint is
// skipped for 30 s, doubling up to 5 min. A malformed request (-32600,
// -32602) is our bug, so it fails at once. Errors are named `offline` when
// another try may answer, `rpc` when none will.

const SKIP_MS = 30_000;
const SKIP_MAX_MS = 300_000;
const TIMEOUT_MS = 10_000;

const MALFORMED = new Set([-32600, -32602]);

export class RpcError extends Error {
  constructor(message, { code, retryable }) {
    super(message);
    this.name = retryable ? 'offline' : 'rpc';
    this.code = code;
    this.retryable = retryable;
  }
}

export function createRpc(endpoints, { fetch = globalThis.fetch, now = () => Date.now(), timeout = TIMEOUT_MS } = {}) {
  if (!endpoints.length) throw new Error('no RPC endpoint');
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
        signal: AbortSignal.timeout(timeout),
      });
    } catch (error) {
      throw new RpcError(`${url}: ${error.message}`, { retryable: true });
    }
    if (response.status === 429 || response.status >= 500) {
      throw new RpcError(`${url}: HTTP ${response.status}`, { retryable: true });
    }
    let body;
    try {
      body = await response.json();
    } catch {
      throw new RpcError(`${url}: not JSON`, { retryable: true });
    }
    if (body.error) {
      const { code, message } = body.error;
      throw new RpcError(`${method}: ${message}`, { code, retryable: !MALFORMED.has(code) });
    }
    return body.result;
  }

  return {
    /** Calls `method`; resolves with its result or rejects once every endpoint failed. */
    async call(method, params) {
      const t = now();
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
          if (!error.retryable) throw error;
          state[i].skipUntil = now() + state[i].skip;
          state[i].skip = Math.min(state[i].skip * 2, SKIP_MAX_MS);
          last = error;
        }
      }
      throw last;
    },
  };
}

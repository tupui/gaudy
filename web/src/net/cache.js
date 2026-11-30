// One cached value per key, fetched lazily: concurrent readers share one
// fetch, a value is fresh for its `ttl`, a failure backs off for a minute
// and serves the last good value meanwhile. Nothing is fetched until asked,
// and nothing is refreshed while nobody asks.

/** How long a failure is not tried again. */
const BACKOFF_MS = 60_000;

export function createCache() {
  const entries = new Map();

  return {
    /**
     * The value for `key`, fetched with `load` when missing or older than
     * `ttl` ms. `ttl: Infinity` keeps it for the session.
     */
    async get(key, load, { ttl = Infinity } = {}) {
      const entry = entries.get(key) ?? {};
      entries.set(key, entry);
      const t = Date.now();
      if ('value' in entry && t - entry.at < ttl) return entry.value;
      if (entry.pending) return entry.pending;
      if (entry.failedAt !== undefined && t - entry.failedAt < BACKOFF_MS) {
        if ('value' in entry) return entry.value;
        throw entry.error;
      }
      entry.pending = (async () => {
        try {
          const value = await load();
          Object.assign(entry, { value, at: Date.now(), failedAt: undefined, error: undefined });
          return value;
        } catch (error) {
          Object.assign(entry, { failedAt: Date.now(), error });
          if ('value' in entry) return entry.value;
          throw error;
        } finally {
          entry.pending = undefined;
        }
      })();
      return entry.pending;
    },

    forget(key) {
      entries.delete(key);
    },
  };
}
